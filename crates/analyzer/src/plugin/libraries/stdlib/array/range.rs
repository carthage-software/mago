//! `range()` return type provider.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_non_empty_list;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;
use mago_php_version::PHPVersion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;
use crate::utils::php_emulation::str_is_numeric_bytes;

static META: ProviderMeta =
    ProviderMeta::new("php::array::range", "range", "Returns non-empty-list with element type based on arguments");

/// Provider for the `range()` function.
///
/// Infers the element type of the returned list based on the types and values
/// of the `$start` and `$end` arguments:
/// - Both ints: `non-empty-list<int>` with appropriate range (positive, negative, etc.)
/// - Either float: `non-empty-list<float>`
/// - Both strings: `non-empty-list<non-empty-string>`
/// - Empty string start: treats as 0 for numeric ranges
#[derive(Default)]
pub struct RangeProvider;

impl Provider for RangeProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for RangeProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"range")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let start_expr = invocation.get_argument(0, &[b"start"])?;
        let end_expr = invocation.get_argument(1, &[b"end"])?;

        let start_type = context.get_expression_type(start_expr)?;
        let end_type = context.get_expression_type(end_expr)?;
        let version = context.settings().version;

        if let Some(step) = invocation.get_argument(2, &[b"step"])
            && let Some(step) = context.get_expression_type(step).and_then(get_literal_number)
            && version >= PHPVersion::PHP80
            && step_is_rejected(step, literal_bound(start_type, version), literal_bound(end_type, version), version)
        {
            return Some(get_never());
        }

        // Every item lies between the lowest and the highest bound either argument can take.
        let element_type = if start_type.types.iter().all(TAtomic::is_int) && end_type.types.iter().all(TAtomic::is_int)
        {
            int_type_between(
                start_type.get_minimum_int_value().zip(end_type.get_minimum_int_value()).map(|(a, b)| a.min(b)),
                start_type.get_maximum_int_value().zip(end_type.get_maximum_int_value()).map(|(a, b)| a.max(b)),
            )
        } else {
            if !start_type.is_single() || !end_type.is_single() {
                return None;
            }

            infer_range_element_type(start_type.get_single(), end_type.get_single(), version)?
        };
        let element_is_number = element_type.is_int() || element_type.is_float();
        let floats = TAtomic::Scalar(TScalar::Float(TFloat::Finite));

        // Since PHP 8.3 a float step without a fraction counts as an int; before, any float step gives floats.
        let integral_step_is_int = version >= PHPVersion::PHP83;
        let element_type = match invocation.get_argument(2, &[b"step"]) {
            None => wrap_atomic(element_type),
            Some(step) => match context.get_expression_type(step)?.types.as_ref() {
                steps if steps.iter().all(TAtomic::is_int) => wrap_atomic(element_type),
                [TAtomic::Scalar(TScalar::Float(TFloat::Literal(step)))]
                    if integral_step_is_int && step.fract() == 0.0 && step.abs() < i64::MAX as f64 =>
                {
                    wrap_atomic(element_type)
                }
                [TAtomic::Scalar(TScalar::Float(TFloat::Literal(_)))] if element_is_number => wrap_atomic(floats),
                steps if element_is_number && steps.iter().all(|step| step.is_int() || step.is_float()) => {
                    if integral_step_is_int {
                        TUnion::from_vec(vec![element_type, floats])
                    } else {
                        wrap_atomic(floats)
                    }
                }
                _ => return None,
            },
        };

        Some(get_non_empty_list(element_type))
    }
}

/// Whether PHP throws a `ValueError` for this step: zero, not finite, negative on an increasing range
/// (since PHP 8.3), or wider than the span between two different bounds.
fn step_is_rejected(step: f64, start: Option<f64>, end: Option<f64>, version: PHPVersion) -> bool {
    if (!step.is_finite() || step == 0.0) && version >= PHPVersion::PHP83 {
        return true;
    }

    let (Some(start), Some(end)) = (start, end) else {
        return false;
    };

    start != end
        && (step == 0.0
            || step.abs() > (end - start).abs()
            || (step < 0.0 && start < end && version >= PHPVersion::PHP83))
}

fn get_literal_number(union: &TUnion) -> Option<f64> {
    match union.types.as_ref() {
        [TAtomic::Scalar(TScalar::Integer(int))] => int.get_literal_value().map(|value| value as f64),
        [TAtomic::Scalar(TScalar::Float(float))] => float.get_literal_value(),
        _ => None,
    }
}

fn literal_bound(union: &TUnion, version: PHPVersion) -> Option<f64> {
    match classify(union.types.first().filter(|_| union.is_single())?, version) {
        ArgKind::Int(value) => value.map(|value| value as f64),
        ArgKind::Float(value) => value,
        ArgKind::EmptyString => Some(0.0),
        _ => None,
    }
}

fn infer_range_element_type(start: &TAtomic, end: &TAtomic, version: PHPVersion) -> Option<TAtomic> {
    let start_kind = classify(start, version);
    let end_kind = classify(end, version);

    match (start_kind, end_kind) {
        (ArgKind::Int(start_val), ArgKind::Int(end_val)) => Some(int_element_type(start_val, end_val)),
        (ArgKind::Float(start_val), ArgKind::Float(end_val)) => Some(float_element_type(start_val, end_val)),
        (ArgKind::Int(start_val), ArgKind::Float(end_val)) => {
            Some(float_element_type(start_val.map(|v| v as f64), end_val))
        }
        (ArgKind::Float(start_val), ArgKind::Int(end_val)) => {
            Some(float_element_type(start_val, end_val.map(|v| v as f64)))
        }
        (ArgKind::NonEmptyString, ArgKind::NonEmptyString) => {
            Some(TAtomic::Scalar(TScalar::String(TString::non_empty())))
        }
        (ArgKind::EmptyString, ArgKind::EmptyString) => Some(TAtomic::Scalar(TScalar::Integer(TInteger::Literal(0)))),
        (ArgKind::EmptyString, ArgKind::Int(end_val)) => Some(int_element_type(Some(0), end_val)),
        (ArgKind::EmptyString, ArgKind::Float(end_val)) => Some(float_element_type(Some(0.0), end_val)),
        (ArgKind::Int(start_val), ArgKind::EmptyString) => Some(int_element_type(start_val, Some(0))),
        (ArgKind::Float(start_val), ArgKind::EmptyString) => Some(float_element_type(start_val, Some(0.0))),
        _ => None,
    }
}

/// Classifies a range argument into its kind.
#[derive(Debug, Clone, Copy)]
enum ArgKind {
    Int(Option<i64>),
    Float(Option<f64>),
    NonEmptyString,
    EmptyString,
    Unknown,
}

fn classify(atomic: &TAtomic, version: PHPVersion) -> ArgKind {
    match atomic {
        TAtomic::Scalar(TScalar::Integer(int)) => ArgKind::Int(int.get_literal_value()),
        TAtomic::Scalar(TScalar::Float(float)) => ArgKind::Float(float.get_literal_value()),
        TAtomic::Scalar(TScalar::String(string)) => {
            if let Some(value) = string.get_known_literal_value() {
                // PHP reads a numeric string as the number it holds: `range('10', '12')` gives ints. Since PHP
                // 8.3 a single byte such as `'1'` is a character instead.
                if str_is_numeric_bytes(value) && (value.len() > 1 || version < PHPVersion::PHP83) {
                    let number = std::str::from_utf8(value).unwrap_or_default().trim();
                    return number.parse::<i64>().map_or_else(
                        |_| ArgKind::Float(number.parse::<f64>().ok()),
                        |value| ArgKind::Int(Some(value)),
                    );
                }

                if value.is_empty() { ArgKind::EmptyString } else { ArgKind::NonEmptyString }
            } else if string.is_non_empty() {
                ArgKind::NonEmptyString
            } else {
                ArgKind::Unknown
            }
        }
        _ => ArgKind::Unknown,
    }
}

/// Returns the most precise int type for a range(start, end).
fn int_element_type(start: Option<i64>, end: Option<i64>) -> TAtomic {
    match (start, end) {
        (Some(a), Some(b)) => int_type_between(Some(a.min(b)), Some(a.max(b))),
        _ => int_type_between(None, None),
    }
}

/// The int type of the values from `min` to `max`, either side open when unknown.
fn int_type_between(min: Option<i64>, max: Option<i64>) -> TAtomic {
    let int = match (min, max) {
        (Some(min), Some(max)) if min == max => TInteger::Literal(min),
        (Some(min), Some(max)) if min >= 1 => TInteger::Range(min, max),
        (Some(min), Some(max)) if min >= 0 => TInteger::Range(min, max),
        (Some(min), Some(max)) if max <= -1 => TInteger::Range(min, max),
        (Some(min), Some(max)) if max <= 0 => TInteger::Range(min, max),
        (Some(min), Some(max)) => TInteger::Range(min, max),
        (Some(min), None) if min >= 1 => TInteger::positive(),
        (Some(min), None) if min >= 0 => TInteger::non_negative(),
        (Some(min), None) => TInteger::From(min),
        (None, Some(max)) if max <= -1 => TInteger::negative(),
        (None, Some(max)) if max <= 0 => TInteger::non_positive(),
        (None, Some(max)) => TInteger::To(max),
        (None, None) => TInteger::Unspecified,
    };

    TAtomic::Scalar(TScalar::Integer(int))
}

/// A range with a float bound holds finite floats: PHP rejects `INF` and `NAN` bounds.
fn float_element_type(_start: Option<f64>, _end: Option<f64>) -> TAtomic {
    TAtomic::Scalar(TScalar::Float(TFloat::Finite))
}
