//! `json_encode()` return type provider.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::bool::TBool;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::get_false;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_non_empty_string;
use mago_codex::ttype::union::TUnion;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Expression;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

const JSON_THROW_ON_ERROR: i64 = 0x0040_0000;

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
        let flags = match invocation.get_argument(1, &[b"flags"]) {
            None => Some(0),
            Some(flags_argument) => {
                context.get_expression_type(flags_argument).and_then(TUnion::get_single_literal_int_value)
            }
        };

        let throws = match flags {
            Some(value) => value & JSON_THROW_ON_ERROR > 0,
            None => flags_contain_throw_on_error(context, invocation.get_argument(1, &[b"flags"])?),
        };

        let outcome = invocation
            .get_argument(0, &[b"value"])
            .and_then(|value| context.get_expression_type(value))
            .map_or(Outcome::Unknown, encoding_outcome);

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

const JSON_PARTIAL_OUTPUT_ON_ERROR: i64 = 0x0200;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// Ints, bools, `null` and finite floats always encode.
    Succeeds,
    /// `INF` and `NAN` never encode.
    Fails,
    Unknown,
}

fn encoding_outcome(value_type: &TUnion) -> Outcome {
    let outcomes = value_type.types.iter().map(|atomic| match atomic {
        TAtomic::Scalar(TScalar::Integer(_) | TScalar::Bool(_)) | TAtomic::Null => Outcome::Succeeds,
        TAtomic::Scalar(TScalar::Float(float)) if float.is_finite() => Outcome::Succeeds,
        TAtomic::Scalar(TScalar::Float(TFloat::Nan | TFloat::PositiveInfinite | TFloat::NegativeInfinite)) => {
            Outcome::Fails
        }
        TAtomic::Array(TArray::Keyed(keyed)) => items_outcome(
            keyed.known_items.iter().flat_map(|items| items.values().map(|(optional, item)| (*optional, item))),
            keyed.parameters.is_none(),
        ),
        TAtomic::Array(TArray::List(list)) => items_outcome(
            list.known_elements.iter().flat_map(|elements| elements.values().map(|(optional, item)| (*optional, item))),
            list.element_type.is_never(),
        ),
        _ => Outcome::Unknown,
    });

    outcomes.reduce(|left, right| if left == right { left } else { Outcome::Unknown }).unwrap_or(Outcome::Unknown)
}

/// An array fails when an item it always holds fails, and succeeds when it holds nothing else and every item
/// succeeds.
fn items_outcome<'item>(items: impl Iterator<Item = (bool, &'item TUnion)>, sealed: bool) -> Outcome {
    let mut all_succeed = sealed;
    for (optional, item) in items {
        match encoding_outcome(item) {
            Outcome::Fails if !optional => return Outcome::Fails,
            Outcome::Succeeds => {}
            _ => all_succeed = false,
        }
    }

    if all_succeed { Outcome::Succeeds } else { Outcome::Unknown }
}

fn flags_contain_throw_on_error(context: &ProviderContext<'_, '_, '_>, expr: &Expression<'_>) -> bool {
    match expr {
        Expression::Binary(Binary { lhs, operator: BinaryOperator::BitwiseOr(_), rhs }) => {
            flags_contain_throw_on_error(context, lhs) || flags_contain_throw_on_error(context, rhs)
        }
        Expression::Parenthesized(parenthesized) => flags_contain_throw_on_error(context, parenthesized.expression),
        _ => context
            .get_expression_type(expr)
            .and_then(|ty| ty.get_single_literal_int_value())
            .is_some_and(|value| value & JSON_THROW_ON_ERROR > 0),
    }
}
