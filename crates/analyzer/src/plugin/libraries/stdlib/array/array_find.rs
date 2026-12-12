use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::get_array_parameters;
use mago_codex::ttype::get_null;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::libraries::stdlib::array::array_filter::narrow_by_assertions;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "php::array::array_find",
    "array_find",
    "Narrows the found value by the callback's assertions on it",
);

#[derive(Default)]
pub struct ArrayFindProvider;

impl Provider for ArrayFindProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArrayFindProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_find")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let array_type = context.get_expression_type(invocation.get_argument(0, &[b"array"])?)?;
        let callback_metadata = context.get_callable_metadata(invocation.get_argument(1, &[b"callback"])?)?;
        let value_parameter = callback_metadata.parameters.first()?.get_name().0;
        let assertions = callback_metadata.if_true_assertions.get(&value_parameter)?;

        let codebase = context.codebase();
        let mut value_type: Option<TUnion> = None;
        for atomic in array_type.types.as_ref() {
            let TAtomic::Array(array) = atomic else {
                return None;
            };

            let value = get_array_parameters(array, codebase).1;
            value_type = Some(match value_type {
                Some(existing) => add_union_type(existing, &value, codebase, CombinerOptions::default()),
                None => value,
            });
        }

        let found = narrow_by_assertions(value_type?, assertions, codebase);

        Some(add_union_type(found, &get_null(), codebase, CombinerOptions::default()))
    }
}
