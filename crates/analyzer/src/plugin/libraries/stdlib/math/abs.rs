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

use super::get_integer_from_type;

/// Provider for the `abs()` function.
#[derive(Default)]
pub struct AbsProvider;

impl Provider for AbsProvider {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta =
            ProviderMeta::new("php::math::abs", "abs", "Return the absolute value of a number.");

        &META
    }
}

impl FunctionReturnTypeProvider for AbsProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"abs", b"psl\\math\\abs"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let arg = invocation.get_argument(0, &[b"num"])?;
        let arg_type = context.get_expression_type(arg)?;
        if arg_type.types.iter().any(TAtomic::is_float) {
            return absolute_floats(context, arg_type);
        }

        absolute_integers(context, arg_type)
    }
}

#[allow(clippy::similar_names)]
fn absolute_integers(context: &ProviderContext<'_, '_, '_>, arg_type: &TUnion) -> Option<TUnion> {
    let integer = get_integer_from_type(arg_type)?;

    let (lb, ub) = integer.get_bounds();

    let result = match (lb, ub) {
        (Some(low), _) if low >= 0 => integer,
        (_, Some(high)) if high <= 0 => {
            let new_lb = high.checked_neg().map(Some).unwrap_or(None);
            let new_ub = lb.and_then(|v| v.checked_neg());

            TInteger::from_bounds(new_lb, new_ub)
        }
        (Some(low), Some(high)) => {
            let abs_low = low.checked_neg().unwrap_or(i64::MAX);
            let abs_high = high;

            TInteger::from_bounds(Some(0), Some(std::cmp::max(abs_low, abs_high)))
        }
        _ => TInteger::from_bounds(Some(0), None),
    };

    if lb == Some(i64::MIN) || (lb.is_none() && context.settings().strict_arithmetic) {
        return Some(TUnion::from_vec(vec![
            TAtomic::Scalar(TScalar::Integer(result)),
            TAtomic::Scalar(TScalar::literal_float(-(i64::MIN as f64))),
        ]));
    }

    Some(TUnion::from_atomic(TAtomic::Scalar(TScalar::Integer(result))))
}

/// `abs()` keeps a float finite, folds a literal, turns `-INF` into `INF` and keeps `NAN`; the ints go through the
/// int rules above.
fn absolute_floats(context: &ProviderContext<'_, '_, '_>, number_type: &TUnion) -> Option<TUnion> {
    let (floats, integers): (Vec<&TAtomic>, Vec<&TAtomic>) =
        number_type.types.iter().partition(|atomic| atomic.is_float());

    let mut results = Vec::with_capacity(number_type.types.len() + 2);
    if !integers.is_empty() {
        let integers = TUnion::from_vec(integers.into_iter().cloned().collect());
        results.extend(absolute_integers(context, &integers)?.types.iter().cloned());
    }

    for float in floats {
        let TAtomic::Scalar(TScalar::Float(float)) = float else {
            return None;
        };

        match float {
            TFloat::Float => results.extend(
                [TFloat::Finite, TFloat::PositiveInfinite, TFloat::Nan]
                    .map(|part| TAtomic::Scalar(TScalar::Float(part))),
            ),
            TFloat::NegativeInfinite => results.push(TAtomic::Scalar(TScalar::Float(TFloat::PositiveInfinite))),
            TFloat::Literal(value) => results.push(TAtomic::Scalar(TScalar::literal_float(value.abs()))),
            float => results.push(TAtomic::Scalar(TScalar::Float(*float))),
        }
    }

    Some(TUnion::from_vec(combiner::combine(results, context.codebase(), CombinerOptions::default())))
}
