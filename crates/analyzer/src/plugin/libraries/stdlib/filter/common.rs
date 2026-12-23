use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::bool::TBool;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_mixed_keyed_array;
use mago_codex::ttype::union::TUnion;
use mago_word::word;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;

const FILTER_VALIDATE_INT: i64 = 257;
const FILTER_VALIDATE_BOOL: i64 = 258;
const FILTER_VALIDATE_FLOAT: i64 = 259;
const FILTER_VALIDATE_REGEXP: i64 = 272;
const FILTER_VALIDATE_URL: i64 = 273;
const FILTER_VALIDATE_EMAIL: i64 = 274;
const FILTER_VALIDATE_IP: i64 = 275;
const FILTER_VALIDATE_MAC: i64 = 276;
const FILTER_VALIDATE_DOMAIN: i64 = 277;

pub(super) const FILTER_DEFAULT: i64 = 516;
const FILTER_SANITIZE_ENCODED: i64 = 514;
const FILTER_SANITIZE_SPECIAL_CHARS: i64 = 515;
const FILTER_SANITIZE_EMAIL: i64 = 517;
const FILTER_SANITIZE_URL: i64 = 518;
const FILTER_SANITIZE_NUMBER_INT: i64 = 519;
const FILTER_SANITIZE_NUMBER_FLOAT: i64 = 520;
const FILTER_SANITIZE_FULL_SPECIAL_CHARS: i64 = 522;
const FILTER_SANITIZE_ADD_SLASHES: i64 = 523;

const FILTER_FLAG_EMPTY_STRING_NULL: i64 = 0x0100;
pub(super) const FILTER_NULL_ON_FAILURE: i64 = 0x0800_0000;
const FILTER_REQUIRE_ARRAY: i64 = 0x0100_0000;
const FILTER_FORCE_ARRAY: i64 = 0x0400_0000;

/// Resolves the return type for filter functions (`filter_var` and `filter_input`).
///
/// The `filter_index` and `options_index` parameters specify which argument positions
/// hold the filter constant and options flag respectively.
pub fn resolve_filter_return_type(
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
    value_index: Option<usize>,
    filter_index: usize,
    options_index: usize,
) -> Option<TUnion> {
    let filter_value = match invocation.get_argument(filter_index, &[b"filter"]) {
        Some(filter_arg) => context.get_expression_type(filter_arg)?.get_single_literal_int_value()?,
        None => FILTER_DEFAULT,
    };

    let options =
        invocation.get_argument(options_index, &[b"options"]).and_then(|options| context.get_expression_type(options));
    let value_type = value_index
        .and_then(|value_index| invocation.get_argument(value_index, &[b"value"]))
        .and_then(|value| context.get_expression_type(value));

    let result = resolve_filter(context, value_type, filter_value, options)?;
    if value_index.is_some() {
        return Some(result);
    }

    let default = get_default(options);
    let flags = get_flags(options);
    let codebase = context.codebase();

    // `filter_input()` gives the default for a variable that is not set, else `null`, or `false` under
    // `FILTER_NULL_ON_FAILURE`.
    let missing = match (default, flags) {
        (Some(default), _) => default,
        (None, Some(flags)) => TUnion::from_atomic(failure_type(flags & FILTER_NULL_ON_FAILURE == 0)),
        (None, None) => TUnion::from_vec(vec![TAtomic::Null, failure_type(false)]),
    };

    Some(add_union_type(result, &missing, codebase, CombinerOptions::default()))
}

/// Resolves what `filter` gives for a value of `value_type` (any value when unknown) under the
/// `options` argument: a flags integer, or an array with `flags` and `options` entries.
pub(super) fn resolve_filter(
    context: &ProviderContext<'_, '_, '_>,
    value_type: Option<&TUnion>,
    filter_value: i64,
    options: Option<&TUnion>,
) -> Option<TUnion> {
    if !options_are_known(options) {
        return Some(get_mixed());
    }

    let default = get_default(options);
    let default = default.as_ref();
    let integer = get_validated_integer(options);

    let Some(flags) = get_flags(options) else {
        let null_on_failure =
            resolve_filter_flags(context, value_type, filter_value, FILTER_NULL_ON_FAILURE, default, integer)?;
        let plain = resolve_filter_flags(context, value_type, filter_value, 0, default, integer)?;
        let codebase = context.codebase();

        return Some(add_union_type(
            add_union_type(plain, &null_on_failure, codebase, CombinerOptions::default()),
            &get_mixed_keyed_array(),
            codebase,
            CombinerOptions::default(),
        ));
    };

    resolve_filter_flags(context, value_type, filter_value, flags, default, integer)
}

fn resolve_filter_flags(
    context: &ProviderContext<'_, '_, '_>,
    value_type: Option<&TUnion>,
    filter_value: i64,
    flags: i64,
    default: Option<&TUnion>,
    integer: Option<TInteger>,
) -> Option<TUnion> {
    let null_on_failure = flags & FILTER_NULL_ON_FAILURE != 0;
    if flags & FILTER_FORCE_ARRAY != 0 {
        return Some(get_mixed_keyed_array());
    }

    let may_be_array = value_type.is_none_or(|value_type| value_type.types.iter().any(may_be_array));
    let may_be_scalar = value_type.is_none_or(|value_type| value_type.types.iter().any(|atomic| !atomic.is_array()));

    // A value of the wrong shape fails whatever the default is.
    if flags & FILTER_REQUIRE_ARRAY != 0 {
        if !may_be_array {
            return Some(TUnion::from_atomic(failure_type(null_on_failure)));
        }

        let mut result = get_mixed_keyed_array();
        if may_be_scalar {
            result.types.to_mut().push(failure_type(null_on_failure));
        }

        return Some(result);
    }

    if !may_be_scalar {
        return Some(TUnion::from_atomic(failure_type(null_on_failure)));
    }

    let mut result = get_filter_return_type(filter_value, null_on_failure, integer)?;
    if let Some(default) = default
        && !is_sanitize_filter(filter_value)
    {
        let failure = failure_type(null_on_failure);
        result.types.to_mut().retain(|atomic| *atomic != failure);
        result = add_union_type(result, default, context.codebase(), CombinerOptions::default());
        if may_be_array {
            result.types.to_mut().push(failure);
        }
    }

    if is_sanitize_filter(filter_value) {
        if filter_value == FILTER_DEFAULT && flags & FILTER_FLAG_EMPTY_STRING_NULL != 0 {
            result.types.to_mut().push(TAtomic::Null);
        }

        // A sanitize filter fails on an array or on an object that cannot be cast to string; request input may be an array.
        let input_may_fail = value_type
            .is_none_or(|value_type| value_type.types.iter().any(|atomic| !is_string_filterable(context, atomic)));

        if input_may_fail {
            result.types.to_mut().push(failure_type(null_on_failure));
        }
    }

    Some(result)
}

fn is_string_filterable(context: &ProviderContext<'_, '_, '_>, atomic: &TAtomic) -> bool {
    match atomic {
        TAtomic::Scalar(_) | TAtomic::Null | TAtomic::Resource(_) => true,
        TAtomic::Object(TObject::Named(named)) => {
            context.codebase().method_exists(named.name.as_bytes(), b"__toString")
        }
        TAtomic::GenericParameter(parameter) => {
            parameter.constraint.types.iter().all(|atomic| is_string_filterable(context, atomic))
        }
        _ => false,
    }
}

const fn is_sanitize_filter(filter: i64) -> bool {
    matches!(
        filter,
        FILTER_DEFAULT
            | FILTER_SANITIZE_ENCODED
            | FILTER_SANITIZE_SPECIAL_CHARS
            | FILTER_SANITIZE_FULL_SPECIAL_CHARS
            | FILTER_SANITIZE_EMAIL
            | FILTER_SANITIZE_URL
            | FILTER_SANITIZE_NUMBER_INT
            | FILTER_SANITIZE_NUMBER_FLOAT
            | FILTER_SANITIZE_ADD_SLASHES
    )
}

/// Reads the flags from the options parameter, either a literal integer or the `flags`
/// entry of an options array.
fn get_flags(options: Option<&TUnion>) -> Option<i64> {
    let Some(options_type) = options else {
        return Some(0);
    };

    if let Some(flags) = options_type.get_single_literal_int_value() {
        return Some(flags);
    }

    let [TAtomic::Array(TArray::Keyed(options))] = options_type.types.as_ref() else {
        return None;
    };

    let flags = options.get_known_items().and_then(|items| {
        items.iter().find_map(|(key, item)| match key {
            ArrayKey::String(name) if name.as_bytes() == b"flags" => Some(item),
            _ => None,
        })
    });

    match flags {
        Some((false, value)) => value.get_single_literal_int_value(),
        Some((true, _)) => None,
        None => options.parameters.is_none().then_some(0),
    }
}

fn may_be_array(atomic: &TAtomic) -> bool {
    match atomic {
        TAtomic::Array(_) | TAtomic::Mixed(_) | TAtomic::Iterable(_) => true,
        TAtomic::GenericParameter(parameter) => parameter.constraint.types.iter().any(may_be_array),
        _ => false,
    }
}

/// Whether an options array shows every entry that can change the result: a sealed array whose `options`
/// entry, if any, is a sealed array too. Flags given as an int cannot set a default or a bound.
fn options_are_known(options: Option<&TUnion>) -> bool {
    let Some(options) = options else {
        return true;
    };

    fn sealed(union: &TUnion) -> Option<&TKeyedArray> {
        match union.types.as_ref() {
            [TAtomic::Array(TArray::Keyed(keyed))] => keyed.parameters.is_none().then_some(keyed),
            _ => None,
        }
    }

    if options.types.iter().all(|atomic| matches!(atomic, TAtomic::Scalar(scalar) if scalar.is_int())) {
        return true;
    }

    let Some(options) = sealed(options) else {
        return false;
    };

    match options.get_known_items().and_then(|items| items.get(&ArrayKey::String(word("options")))) {
        Some((false, inner)) => sealed(inner).is_some(),
        Some((true, _)) => false,
        None => true,
    }
}

/// Reads `options['default']`, the value a scalar that fails validation gives instead of the failure type.
fn get_default(options: Option<&TUnion>) -> Option<TUnion> {
    get_inner_option(options, "default").cloned()
}

/// The integers `FILTER_VALIDATE_INT` accepts under int `options['min_range']` and `options['max_range']`,
/// or `None` when no integer passes.
fn get_validated_integer(options: Option<&TUnion>) -> Option<TInteger> {
    let bound = |name, minimum: bool| {
        get_inner_option(options, name)
            .filter(|bound| bound.is_int())
            .and_then(|bound| if minimum { bound.get_minimum_int_value() } else { bound.get_maximum_int_value() })
    };

    match (bound("min_range", true), bound("max_range", false)) {
        (Some(minimum), Some(maximum)) if minimum > maximum => None,
        (minimum, maximum) => Some(TInteger::from_bounds(minimum, maximum)),
    }
}

/// Reads an entry of `options['options']` that is always set.
fn get_inner_option<'options>(options: Option<&'options TUnion>, name: &str) -> Option<&'options TUnion> {
    let [TAtomic::Array(TArray::Keyed(options))] = options?.types.as_ref() else {
        return None;
    };

    let (false, inner) = options.get_known_items()?.get(&ArrayKey::String(word("options")))? else {
        return None;
    };

    let [TAtomic::Array(TArray::Keyed(inner))] = inner.types.as_ref() else {
        return None;
    };

    match inner.get_known_items()?.get(&ArrayKey::String(word(name)))? {
        (false, value) => Some(value),
        (true, _) => None,
    }
}

/// The failure type: `false` normally, `null` when `FILTER_NULL_ON_FAILURE` is set.
fn failure_type(null_on_failure: bool) -> TAtomic {
    if null_on_failure { TAtomic::Null } else { TAtomic::Scalar(TScalar::Bool(TBool::r#false())) }
}

fn get_filter_return_type(filter: i64, null_on_failure: bool, integer: Option<TInteger>) -> Option<TUnion> {
    match filter {
        FILTER_VALIDATE_INT => Some(match integer {
            Some(integer) => {
                TUnion::from_vec(vec![TAtomic::Scalar(TScalar::Integer(integer)), failure_type(null_on_failure)])
            }
            None => TUnion::from_atomic(failure_type(null_on_failure)),
        }),
        FILTER_VALIDATE_BOOL => Some(TUnion::from_vec(vec![
            TAtomic::Scalar(TScalar::Bool(TBool::new(None))),
            failure_type(null_on_failure),
        ])),
        // PHP rejects a value that parses to `INF` or `NAN`.
        FILTER_VALIDATE_FLOAT => {
            Some(TUnion::from_vec(vec![TAtomic::Scalar(TScalar::Float(TFloat::Finite)), failure_type(null_on_failure)]))
        }
        FILTER_VALIDATE_URL
        | FILTER_VALIDATE_EMAIL
        | FILTER_VALIDATE_IP
        | FILTER_VALIDATE_MAC
        | FILTER_VALIDATE_DOMAIN
        | FILTER_VALIDATE_REGEXP => Some(TUnion::from_vec(vec![
            TAtomic::Scalar(TScalar::String(TString::general())),
            failure_type(null_on_failure),
        ])),
        _ if is_sanitize_filter(filter) => {
            Some(TUnion::from_vec(vec![TAtomic::Scalar(TScalar::String(TString::general()))]))
        }
        _ => None,
    }
}
