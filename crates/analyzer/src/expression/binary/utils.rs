use mago_codex::metadata::CodebaseMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::comparator::union_comparator::can_expression_types_be_identical;
use mago_codex::ttype::union::TUnion;
use mago_php_version::PHPVersion;

use crate::utils::php_emulation::numeric_string_equals_int;
use crate::utils::php_emulation::str_is_numeric_bytes as str_is_numeric;
use crate::utils::php_emulation::strings_loosely_equal;

/// A template's value lies within its constraint, so the bounds of `T of int<0, 3>` are those of `int<0, 3>`.
fn int_bound(union: &TUnion, bound: fn(&TAtomic) -> Option<i64>, pick: fn(i64, i64) -> i64) -> Option<i64> {
    union
        .types
        .iter()
        .map(|atomic| match atomic {
            TAtomic::GenericParameter(parameter) => int_bound(&parameter.constraint, bound, pick),
            _ => bound(atomic),
        })
        .reduce(|first, second| Some(pick(first?, second?)))?
}

fn maximum_int(union: &TUnion) -> Option<i64> {
    int_bound(union, TAtomic::get_maximum_int_value, i64::max)
}

fn minimum_int(union: &TUnion) -> Option<i64> {
    int_bound(union, TAtomic::get_minimum_int_value, i64::min)
}

#[inline]
pub fn is_always_less_than_or_equal(lhs: &TUnion, rhs: &TUnion) -> bool {
    if let (Some(max_lhs), Some(min_rhs)) = (maximum_int(lhs), minimum_int(rhs)) {
        return max_lhs <= min_rhs;
    }

    is_always_less_than(lhs, rhs) || is_always_identical_to(lhs, rhs)
}

#[inline]
pub fn is_always_greater_than_or_equal(lhs: &TUnion, rhs: &TUnion) -> bool {
    if let (Some(min_lhs), Some(max_rhs)) = (minimum_int(lhs), maximum_int(rhs)) {
        return min_lhs >= max_rhs;
    }

    is_always_greater_than(lhs, rhs) || is_always_identical_to(lhs, rhs)
}

/// Whether `lhs < rhs` always holds when either side is `null`, `true` or `false`, which PHP compares as bools,
/// except that `null` comes before any non-empty string. `None` when neither side is one of them.
fn bool_or_null_is_less_than(lhs: &TUnion, rhs: &TUnion) -> Option<bool> {
    let above_null = |union: &TUnion| {
        !union.types.is_empty()
            && union.types.iter().all(|atomic| match atomic {
                TAtomic::Scalar(TScalar::String(string)) => string.is_non_empty(),
                atomic => atomic.is_truthy(),
            })
    };

    if lhs.is_null() {
        Some(above_null(rhs))
    } else if rhs.is_null() || lhs.is_true() || rhs.is_false() {
        Some(false)
    } else if lhs.is_false() {
        Some(rhs.is_always_truthy())
    } else if rhs.is_true() {
        Some(lhs.is_always_falsy())
    } else {
        None
    }
}

/// Before PHP 8.5, a bool and an enum case have no order: `<`, `<=`, `>` and `>=` are `false`, and `<=>` is `1`.
/// `Some(true)` when both sides are always such a pair, `Some(false)` when they may be one.
pub fn compares_unordered_enum_and_bool(php_version: PHPVersion, lhs: &TUnion, rhs: &TUnion) -> Option<bool> {
    fn may_be_enum(union: &TUnion) -> bool {
        union
            .types
            .iter()
            .any(|atomic| atomic.is_enum() || atomic.map_generic_parameter_constraint(may_be_enum).unwrap_or(false))
    }

    if php_version >= PHPVersion::PHP85 {
        return None;
    }

    if (lhs.is_bool() && rhs.is_enum()) || (lhs.is_enum() && rhs.is_bool()) {
        return Some(true);
    }

    ((lhs.has_bool() && may_be_enum(rhs)) || (may_be_enum(lhs) && rhs.has_bool())).then_some(false)
}

pub fn compares_unordered_enum(lhs: &TUnion, rhs: &TUnion, is_strict: bool) -> bool {
    let (enum_type, other_type) = if lhs.is_enum() { (lhs, rhs) } else { (rhs, lhs) };

    enum_type.is_enum()
        && other_type.types.iter().all(|other| match other {
            TAtomic::Scalar(TScalar::Integer(_) | TScalar::Float(_) | TScalar::String(_)) => true,
            TAtomic::Object(TObject::Enum(other)) => {
                is_strict
                    || enum_type.get_enum_cases().iter().all(|(name, case)| {
                        *name != other.name || (case.is_some() && other.case.is_some() && *case != other.case)
                    })
            }
            _ => false,
        })
}

/// Checks if the left-hand side type is always strictly less than the right-hand side type.
/// Returns `false` if uncertain.
pub fn is_always_less_than(lhs: &TUnion, rhs: &TUnion) -> bool {
    if let Some(less) = bool_or_null_is_less_than(lhs, rhs) {
        return less;
    }

    if let (Some(max_lhs), Some(min_rhs)) = (maximum_int(lhs), minimum_int(rhs)) {
        return max_lhs < min_rhs;
    }

    if !lhs.is_single() || !rhs.is_single() {
        return false;
    }

    let lhs_atomic = lhs.get_single();
    let rhs_atomic = rhs.get_single();

    if let Some(order) = non_numeric_string_order(lhs_atomic, rhs_atomic) {
        return order.is_lt();
    }

    if let (Some(l), Some(r)) = (single_literal_float(lhs), single_literal_float(rhs)) {
        return l < r;
    }

    false
}

/// Checks if the left-hand side type is always strictly greater than the right-hand side type.
/// Returns `false` if uncertain.
pub fn is_always_greater_than(lhs: &TUnion, rhs: &TUnion) -> bool {
    if let Some(greater) = bool_or_null_is_less_than(rhs, lhs) {
        return greater;
    }

    if let (Some(min_lhs), Some(max_rhs)) = (minimum_int(lhs), maximum_int(rhs)) {
        return min_lhs > max_rhs;
    }

    if !lhs.is_single() || !rhs.is_single() {
        return false;
    }

    let lhs_atomic = lhs.get_single();
    let rhs_atomic = rhs.get_single();

    if let Some(order) = non_numeric_string_order(lhs_atomic, rhs_atomic) {
        return order.is_gt();
    }

    if let (Some(l), Some(r)) = (single_literal_float(lhs), single_literal_float(rhs)) {
        return l > r;
    }

    false
}

/// The value of a literal float, or of a template bounded by one (`T of 1.5`).
fn single_literal_float(union: &TUnion) -> Option<f64> {
    match union.types.as_ref() {
        [TAtomic::Scalar(TScalar::Float(TFloat::Literal(value)))] => Some(value.into_inner()),
        [TAtomic::GenericParameter(parameter)] => single_literal_float(&parameter.constraint),
        _ => None,
    }
}

fn single_literal_string(union: &TUnion) -> Option<&[u8]> {
    match union.types.as_ref() {
        [TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Literal { value }))] => Some(value.as_bytes()),
        _ => union.get_single_literal_string_value(),
    }
}

/// PHP compares two strings byte by byte unless both are numeric.
fn non_numeric_string_order(lhs: &TAtomic, rhs: &TAtomic) -> Option<std::cmp::Ordering> {
    let (lhs, rhs) = (lhs.get_literal_string_value()?, rhs.get_literal_string_value()?);

    (!(str_is_numeric(lhs) && str_is_numeric(rhs))).then(|| lhs.cmp(rhs))
}

pub fn is_always_identical_to(lhs: &TUnion, rhs: &TUnion) -> bool {
    if lhs.is_null() && rhs.is_null() {
        return true;
    }

    if lhs.is_false() && rhs.is_false() {
        return true;
    }

    if lhs.is_true() && rhs.is_true() {
        return true;
    }

    if lhs.is_enum() && rhs.is_enum() {
        let left_cases = lhs.get_enum_cases();
        let right_cases = rhs.get_enum_cases();

        if left_cases.len() > 1 || right_cases.len() > 1 {
            return false;
        }

        let (left_enum, left_case) = left_cases[0];
        let (right_enum, right_case) = right_cases[0];

        return right_case.is_some() && left_case.is_some() && left_enum == right_enum && left_case == right_case;
    }

    if let (Some(l), Some(r)) = (lhs.get_single_literal_int_value(), rhs.get_single_literal_int_value()) {
        return l == r;
    }

    if let (Some(l), Some(r)) = (single_literal_float(lhs), single_literal_float(rhs)) {
        return l == r;
    }

    if let (Some(l), Some(r)) = (single_literal_string(lhs), single_literal_string(rhs)) {
        return l == r;
    }

    if !lhs.is_single() || !rhs.is_single() {
        return false;
    }

    match (lhs.get_single(), rhs.get_single()) {
        (TAtomic::Array(lhs), TAtomic::Array(rhs)) => are_sealed_arrays_always_identical(lhs, rhs),
        _ => false,
    }
}

fn are_sealed_arrays_always_identical(lhs: &TArray, rhs: &TArray) -> bool {
    match (lhs, rhs) {
        (TArray::List(lhs), TArray::List(rhs)) => {
            if !lhs.element_type.is_never()
                || !rhs.element_type.is_never()
                || lhs.known_count != rhs.known_count
                || lhs.known_count.is_none()
            {
                return false;
            }

            let (Some(lhs_elements), Some(rhs_elements)) = (&lhs.known_elements, &rhs.known_elements) else {
                return false;
            };

            lhs_elements.len() == rhs_elements.len()
                && lhs_elements.iter().zip(rhs_elements.iter()).all(
                    |((lhs_offset, (lhs_optional, lhs_type)), (rhs_offset, (rhs_optional, rhs_type)))| {
                        lhs_offset == rhs_offset
                            && !lhs_optional
                            && !rhs_optional
                            && is_always_identical_to(lhs_type, rhs_type)
                    },
                )
        }
        (TArray::Keyed(lhs), TArray::Keyed(rhs)) => {
            if lhs.parameters.is_some() || rhs.parameters.is_some() {
                return false;
            }

            let lhs_items = lhs.known_items.as_deref().filter(|items| !items.is_empty());
            let rhs_items = rhs.known_items.as_deref().filter(|items| !items.is_empty());

            match (lhs_items, rhs_items) {
                (None, None) => !lhs.non_empty && !rhs.non_empty,
                (Some(lhs_items), Some(rhs_items)) if lhs_items.len() <= 1 && rhs_items.len() <= 1 => {
                    lhs_items.len() == rhs_items.len()
                        && lhs_items.iter().zip(rhs_items).all(
                            |((lhs_key, (lhs_optional, lhs_type)), (rhs_key, (rhs_optional, rhs_type)))| {
                                lhs_key == rhs_key
                                    && !lhs_optional
                                    && !rhs_optional
                                    && is_always_identical_to(lhs_type, rhs_type)
                            },
                        )
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// Checks if two types are guaranteed to be non-equal under PHP's loose equality (`==`).
///
/// Loose equality performs type juggling that can make values of different types compare
/// equal (e.g. `0 == "0"`, `0 == false`, `5 == 5.0`, `"10" == "1e1"`). This function is
/// a safe approximation that handles primitive categories and literal integer-string pairs.
pub fn are_definitely_not_loosely_equal(
    codebase: &CodebaseMetadata,
    php_version: PHPVersion,
    lhs: &TUnion,
    rhs: &TUnion,
) -> bool {
    if let Some(loosely_equal) = compare_literal_int_and_string(php_version, lhs, rhs) {
        return !loosely_equal;
    }

    ((lhs.is_int() && rhs.is_int())
        || (lhs.is_bool() && rhs.is_bool())
        || (lhs.is_float() && rhs.is_float())
        || (lhs.is_null() && rhs.is_null()))
        && are_definitely_not_identical(codebase, lhs, rhs, false)
}

pub fn are_definitely_loosely_equal(php_version: PHPVersion, lhs: &TUnion, rhs: &TUnion) -> bool {
    compare_literal_int_and_string(php_version, lhs, rhs) == Some(true)
}

fn compare_literal_int_and_string(php_version: PHPVersion, lhs: &TUnion, rhs: &TUnion) -> Option<bool> {
    if php_version < PHPVersion::PHP80 {
        return None;
    }

    if let (Some(integer), Some(string)) = (lhs.get_single_literal_int_value(), rhs.get_single_literal_string_value()) {
        return Some(numeric_string_equals_int(string, integer));
    }

    if let (Some(string), Some(integer)) = (lhs.get_single_literal_string_value(), rhs.get_single_literal_int_value()) {
        return Some(numeric_string_equals_int(string, integer));
    }

    if let (Some(left), Some(right)) = (lhs.get_single_literal_string_value(), rhs.get_single_literal_string_value()) {
        return strings_loosely_equal(left, right);
    }

    if let Some(string) = rhs.get_single_literal_string_value()
        && is_int_compared_as_a_string(lhs, string)
    {
        return Some(false);
    }

    if let Some(string) = lhs.get_single_literal_string_value()
        && is_int_compared_as_a_string(rhs, string)
    {
        return Some(false);
    }

    None
}

/// Whether `union` holds only ints (and `null`, unless `string` is empty), which PHP 8 compares with a
/// non-numeric `string` as strings, so they never match.
fn is_int_compared_as_a_string(union: &TUnion, string: &[u8]) -> bool {
    !str_is_numeric(string)
        && union.types.iter().any(|atomic| matches!(atomic, TAtomic::Scalar(TScalar::Integer(_))))
        && union.types.iter().all(|atomic| match atomic {
            TAtomic::Scalar(TScalar::Integer(_)) => true,
            TAtomic::Null => !string.is_empty(),
            _ => false,
        })
}

pub fn are_definitely_not_identical(
    codebase: &CodebaseMetadata,
    lhs: &TUnion,
    rhs: &TUnion,
    allow_type_coercion: bool,
) -> bool {
    if (lhs.is_null() && !rhs.can_be_null()) || (rhs.is_null() && !lhs.can_be_null()) {
        return true;
    }

    // If either type is mixed, we cannot determine non-identity.
    if lhs.has_mixed() || lhs.has_mixed_template() || rhs.has_mixed() || rhs.has_mixed_template() {
        return false;
    }

    if !can_expression_types_be_identical(codebase, lhs, rhs, true, allow_type_coercion) {
        return true;
    }

    if (lhs.is_never() && !rhs.is_never()) || (!lhs.is_never() && rhs.is_never()) {
        return true;
    }

    if lhs.is_enum() && rhs.is_enum() {
        let left_cases = lhs.get_enum_cases();
        let right_cases = rhs.get_enum_cases();

        if left_cases.len() == 1
            && right_cases.len() == 1
            && let (left_enum, Some(left_case)) = left_cases[0]
            && let (right_enum, Some(right_case)) = right_cases[0]
        {
            return !left_enum.as_bytes().eq_ignore_ascii_case(right_enum.as_bytes()) || left_case != right_case;
        }
    }

    if lhs.is_bool() {
        if !rhs.has_bool() {
            return true;
        }

        if rhs.is_true() && lhs.is_false() {
            return true;
        }

        if rhs.is_false() && lhs.is_true() {
            return true;
        }

        return !rhs.has_bool();
    } else if rhs.is_bool() && !lhs.has_bool() {
        return true;
    }
    // neither side is a fixed bool; fall through to literal-value comparisons

    if let Some(l) = lhs.get_single_literal_int_value()
        && let Some(r) = rhs.get_single_literal_int_value()
    {
        l != r
    } else if let Some(l) = lhs.get_single_literal_float_value()
        && let Some(r) = rhs.get_single_literal_float_value()
    {
        l != r
    } else if let Some(l) = lhs.get_single_literal_string_value() {
        if let Some(r) = rhs.get_single_literal_string_value() {
            l != r
        } else if let Some(r) = rhs.get_single_class_string_value() {
            !l.eq_ignore_ascii_case(r.as_bytes())
        } else {
            false
        }
    } else if let Some(r) = rhs.get_single_literal_string_value()
        && let Some(l) = lhs.get_single_class_string_value()
    {
        !r.eq_ignore_ascii_case(l.as_bytes())
    } else {
        false
    }
}
