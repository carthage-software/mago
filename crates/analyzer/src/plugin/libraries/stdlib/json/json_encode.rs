//! `json_encode()` return type provider.

use foldhash::HashSet;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::bool::TBool;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::get_false;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_non_empty_string;
use mago_codex::ttype::union::TUnion;
use mago_php_version::PHPVersion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Expression;
use mago_word::Word;
use mago_word::word;

use crate::code::IssueCode;
use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::libraries::stdlib::json::arguments::lies_outside;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;
use crate::plugin::provider::throw::FunctionThrowTypeProvider;

pub(super) const JSON_THROW_ON_ERROR: i64 = 0x0040_0000;

static META: ProviderMeta = ProviderMeta::new(
    "php::json::json_encode",
    "json_encode",
    "Returns non-empty-string when JSON_THROW_ON_ERROR is set, otherwise string|false",
);

/// Provider for the `json_encode()` function.
///
/// When `JSON_THROW_ON_ERROR` flag is set, returns `non-empty-string`.
/// Otherwise returns `non-empty-string|false`, without `false` for a value that always encodes and only `false`
/// for one that never does.
#[derive(Default)]
pub struct JsonEncodeProvider;

impl Provider for JsonEncodeProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for JsonEncodeProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"json_encode")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let flags = literal_flags(context, invocation);

        let throws = match flags {
            Some(value) => value & JSON_THROW_ON_ERROR > 0,
            None => flags_contain(context, invocation.get_argument(1, &[b"flags"])?, JSON_THROW_ON_ERROR),
        };

        if context.settings().version >= PHPVersion::PHP86
            && let Some(depth_argument) = invocation.get_argument(2, &[b"depth"])
            && let Some(depth_type) = context.get_expression_type(depth_argument)
        {
            report_depth_outside_int32(context, depth_argument, depth_type);
        }

        let outcome = call_outcome(context, invocation, flags);

        // With `JSON_PARTIAL_OUTPUT_ON_ERROR`, `INF` and `NAN` encode as `0`.
        let partial = flags.is_none_or(|value| value & JSON_PARTIAL_OUTPUT_ON_ERROR > 0);

        Some(match outcome {
            Outcome::Fails if !partial && throws => get_never(),
            Outcome::Fails if !partial => get_false(),
            Outcome::Succeeds => get_non_empty_string(),
            _ if throws => get_non_empty_string(),
            _ => TUnion::from_vec(vec![
                TAtomic::Scalar(TScalar::String(TString::non_empty())),
                TAtomic::Scalar(TScalar::Bool(TBool::r#false())),
            ]),
        })
    }
}

static THROW_META: ProviderMeta = ProviderMeta::new(
    "php::json::json_encode::throws",
    "json_encode",
    "Throws JsonException when JSON_THROW_ON_ERROR is set without JSON_PARTIAL_OUTPUT_ON_ERROR",
);

/// Provider for the `JsonException` that `json_encode()` throws with `JSON_THROW_ON_ERROR`, unless
/// `JSON_PARTIAL_OUTPUT_ON_ERROR` is also set or the value always encodes.
#[derive(Default)]
pub struct JsonEncodeThrowProvider;

impl Provider for JsonEncodeThrowProvider {
    fn meta() -> &'static ProviderMeta {
        &THROW_META
    }
}

impl FunctionThrowTypeProvider for JsonEncodeThrowProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"json_encode")
    }

    fn get_thrown_exceptions(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> HashSet<Word> {
        let mut exceptions = HashSet::default();
        if let Some(flags) = invocation.get_argument(1, &[b"flags"])
            && flags_contain(context, flags, JSON_THROW_ON_ERROR)
            && !flags_contain(context, flags, JSON_PARTIAL_OUTPUT_ON_ERROR)
            && call_outcome(context, invocation, literal_flags(context, invocation)) != Outcome::Succeeds
        {
            exceptions.insert(word("JsonException"));
        }

        exceptions
    }
}

const JSON_PARTIAL_OUTPUT_ON_ERROR: i64 = 0x0200;
pub(super) const JSON_INVALID_UTF8_IGNORE: i64 = 0x0010_0000;
const JSON_INVALID_UTF8_SUBSTITUTE: i64 = 0x0020_0000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// Ints, bools, `null` and finite floats always encode.
    Succeeds,
    /// `INF` and `NAN` never encode.
    Fails,
    Unknown,
}

fn report_depth_outside_int32(
    context: &ProviderContext<'_, '_, '_>,
    depth_argument: &Expression<'_>,
    depth_type: &TUnion,
) {
    if !lies_outside(depth_type, i64::from(i32::MIN), i64::from(i32::MAX)) {
        return;
    }

    context.report(
        IssueCode::InvalidArgument,
        Issue::error("Argument #3 (`$depth`) of `json_encode()` must be between -2147483648 and 2147483647.")
            .with_annotation(
                Annotation::primary(depth_argument.span())
                    .with_message(format!("This depth has type `{}`", depth_type.get_id())),
            )
            .with_note("Since PHP 8.6, `json_encode()` throws a `ValueError` for a depth outside this range.")
            .with_help("Pass a depth between -2147483648 and 2147483647."),
    );
}

fn literal_flags(context: &ProviderContext<'_, '_, '_>, invocation: &InvocationInfo<'_, '_, '_>) -> Option<i64> {
    match invocation.get_argument(1, &[b"flags"]) {
        None => Some(0),
        Some(flags_argument) => {
            context.get_expression_type(flags_argument).and_then(TUnion::get_single_literal_int_value)
        }
    }
}

fn call_outcome(
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
    flags: Option<i64>,
) -> Outcome {
    let depth = match invocation.get_argument(2, &[b"depth"]) {
        None => Some(512),
        Some(depth_argument) => {
            context.get_expression_type(depth_argument).and_then(TUnion::get_single_literal_int_value)
        }
    };

    let flags = flags.unwrap_or(0);
    let depth = if flags & JSON_PARTIAL_OUTPUT_ON_ERROR > 0 {
        i64::MAX
    } else {
        depth.filter(|depth| i32::try_from(*depth).is_ok()).unwrap_or(0)
    };
    let any_key = flags & (JSON_PARTIAL_OUTPUT_ON_ERROR | JSON_INVALID_UTF8_IGNORE | JSON_INVALID_UTF8_SUBSTITUTE) > 0;

    invocation
        .get_argument(0, &[b"value"])
        .and_then(|value| context.get_expression_type(value))
        .map_or(Outcome::Unknown, |value_type| encoding_outcome(value_type, depth, any_key))
}

fn encoding_outcome(value_type: &TUnion, depth: i64, any_key: bool) -> Outcome {
    let outcomes = value_type.types.iter().map(|atomic| match atomic {
        TAtomic::Scalar(TScalar::Integer(_) | TScalar::Bool(_)) | TAtomic::Null => Outcome::Succeeds,
        TAtomic::Scalar(TScalar::Float(float)) if float.is_finite() => Outcome::Succeeds,
        TAtomic::Scalar(TScalar::Float(TFloat::Nan | TFloat::PositiveInfinite | TFloat::NegativeInfinite)) => {
            Outcome::Fails
        }
        TAtomic::Array(TArray::Keyed(keyed)) => items_outcome(
            keyed.known_items.iter().flat_map(|items| items.values().map(|(optional, item)| (*optional, item))),
            keyed.parameters.is_none()
                && (any_key || keyed.known_items.iter().flat_map(|items| items.keys()).all(key_encodes)),
            depth,
            any_key,
        ),
        TAtomic::Array(TArray::List(list)) => items_outcome(
            list.known_elements.iter().flat_map(|elements| elements.values().map(|(optional, item)| (*optional, item))),
            list.element_type.is_never(),
            depth,
            any_key,
        ),
        _ => Outcome::Unknown,
    });

    outcomes.reduce(|left, right| if left == right { left } else { Outcome::Unknown }).unwrap_or(Outcome::Unknown)
}

/// An array fails when an item it always holds fails, and succeeds when it holds nothing else, fits in the depth
/// and every item succeeds.
fn items_outcome<'item>(
    items: impl Iterator<Item = (bool, &'item TUnion)>,
    sealed: bool,
    depth: i64,
    any_key: bool,
) -> Outcome {
    let mut all_succeed = sealed && depth > 0;
    for (optional, item) in items {
        match encoding_outcome(item, depth - 1, any_key) {
            Outcome::Fails if !optional => return Outcome::Fails,
            Outcome::Succeeds => {}
            _ => all_succeed = false,
        }
    }

    if all_succeed { Outcome::Succeeds } else { Outcome::Unknown }
}

fn key_encodes(key: &ArrayKey) -> bool {
    match key {
        ArrayKey::Integer(_) => true,
        ArrayKey::String(key) => std::str::from_utf8(key.as_bytes()).is_ok(),
        ArrayKey::ClassLikeConstant { .. } => false,
    }
}

pub(super) fn flags_contain(context: &ProviderContext<'_, '_, '_>, expr: &Expression<'_>, flag: i64) -> bool {
    match expr {
        Expression::Binary(Binary { lhs, operator: BinaryOperator::BitwiseOr(_), rhs }) => {
            flags_contain(context, lhs, flag) || flags_contain(context, rhs, flag)
        }
        Expression::Parenthesized(parenthesized) => flags_contain(context, parenthesized.expression, flag),
        _ => context
            .get_expression_type(expr)
            .and_then(|ty| ty.get_single_literal_int_value())
            .is_some_and(|value| value & flag > 0),
    }
}
