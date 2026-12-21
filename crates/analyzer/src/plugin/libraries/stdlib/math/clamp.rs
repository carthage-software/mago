use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::libraries::stdlib::math::get_integer_from_type;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

/// Provider for the `clamp()` function.
#[derive(Default)]
pub struct ClampProvider;

impl Provider for ClampProvider {
    fn meta() -> &'static ProviderMeta {
        static META: ProviderMeta =
            ProviderMeta::new("php::math::clamp", "clamp", "Restricts an int to the range its bounds allow.");

        &META
    }
}

impl FunctionReturnTypeProvider for ClampProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"clamp")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let bounds = |index: usize, name: &[u8]| {
            get_integer_from_type(context.get_expression_type(invocation.get_argument(index, &[name])?)?)
                .map(|integer| integer.get_bounds())
        };

        let (value_lowest, value_highest) = bounds(0, b"value")?;
        let (min_lowest, min_highest) = bounds(1, b"min")?;
        let (max_lowest, max_highest) = bounds(2, b"max")?;

        let lowest = match (min_lowest, value_lowest.zip(max_lowest).map(|(value, max)| value.min(max))) {
            (Some(min), Some(capped)) => Some(min.max(capped)),
            (bound, None) | (None, bound) => bound,
        };
        let highest = match (max_highest, value_highest.zip(min_highest).map(|(value, min)| value.max(min))) {
            (Some(max), Some(raised)) => Some(max.min(raised)),
            (bound, None) | (None, bound) => bound,
        };

        Some(TUnion::from_atomic(TAtomic::Scalar(TScalar::Integer(TInteger::from_bounds(lowest, highest)))))
    }
}
