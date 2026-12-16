//! `array_reduce()` return type provider.

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "php::array::array_reduce",
    "array_reduce",
    "Returns the callback's result, without the initial value, for a non-empty array",
);

#[derive(Default)]
pub struct ArrayReduceProvider;

impl Provider for ArrayReduceProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArrayReduceProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_reduce")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let array_type = context.get_expression_type(invocation.get_argument(0, &[b"array"])?)?;
        if array_type.types.is_empty()
            || !array_type.types.iter().all(|atomic| matches!(atomic, TAtomic::Array(array) if array.is_non_empty()))
        {
            return None;
        }

        let callback_type = context.get_expression_type(invocation.get_argument(1, &[b"callback"])?)?;
        let [TAtomic::Callable(TCallable::Signature(signature))] = callback_type.types.as_ref() else {
            return None;
        };

        signature.get_return_type().filter(|return_type| !return_type.has_template_types()).cloned()
    }
}
