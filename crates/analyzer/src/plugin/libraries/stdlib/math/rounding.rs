//! `floor()`, `ceil()` and `round()` return type provider.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::combiner;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

/// Rounding keeps a float finite or infinite, makes an int an exact float, and folds `floor()` and `ceil()` of a
/// literal.
#[derive(Default)]
pub struct RoundingProvider;

impl Provider for RoundingProvider {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta = ProviderMeta::new(
            "php::math::rounding",
            "floor/ceil/round",
            "Keeps finite, infinite and literal values through rounding",
        );

        &META
    }
}

impl FunctionReturnTypeProvider for RoundingProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"floor", b"ceil", b"round"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let number_type = context.get_expression_type(invocation.get_argument(0, &[b"num"])?)?;
        let rounding: Option<fn(f64) -> f64> = match invocation.function_name().to_ascii_lowercase().as_str() {
            "floor" => Some(f64::floor),
            "ceil" => Some(f64::ceil),
            _ => None,
        };

        // `round()` of an int to a precision of zero or more is the int itself.
        let keeps_ints = rounding.is_some()
            || invocation.get_argument(1, &[b"precision"]).is_none_or(|precision| {
                context
                    .get_expression_type(precision)
                    .and_then(TUnion::get_single_literal_int_value)
                    .is_some_and(|precision| precision >= 0)
            });

        let mut results = Vec::with_capacity(number_type.types.len());
        for atomic in number_type.types.iter() {
            let float = match atomic {
                TAtomic::Scalar(TScalar::Integer(TInteger::Literal(value))) if keeps_ints => {
                    TFloat::literal(*value as f64)
                }
                TAtomic::Scalar(TScalar::Integer(_)) => TFloat::Finite,
                TAtomic::Scalar(TScalar::Float(TFloat::Literal(value))) => {
                    rounding.map_or(TFloat::Finite, |rounding| TFloat::literal(rounding(value.0)))
                }
                TAtomic::Scalar(TScalar::Float(float)) => *float,
                _ => return None,
            };

            results.push(TAtomic::Scalar(TScalar::Float(float)));
        }

        Some(TUnion::from_vec(combiner::combine(results, context.codebase(), CombinerOptions::default())))
    }
}
