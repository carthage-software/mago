use mago_codex::ttype::get_bool;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta =
    ProviderMeta::new("php::variable::is_null", "is_null", "Returns bool for a value that may be missing");

#[derive(Default)]
pub struct IsNullProvider;

impl Provider for IsNullProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for IsNullProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"is_null")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let value_type = context.get_expression_type(invocation.get_argument(0, &[b"value"])?)?;

        (value_type.possibly_undefined() && !value_type.is_null()).then(get_bool)
    }
}
