use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static SHIFT_META: ProviderMeta = ProviderMeta::new(
    "php::array::array_shift",
    "array_shift",
    "Returns the known first item of a list, for array_shift(), array_first() and reset()",
);

static POP_META: ProviderMeta = ProviderMeta::new(
    "php::array::array_pop",
    "array_pop",
    "Returns the known last item of a sealed list, for array_pop(), array_last() and end()",
);

#[derive(Default)]
pub struct ArrayShiftProvider;

#[derive(Default)]
pub struct ArrayPopProvider;

impl Provider for ArrayShiftProvider {
    fn meta() -> &'static ProviderMeta {
        &SHIFT_META
    }
}

impl Provider for ArrayPopProvider {
    fn meta() -> &'static ProviderMeta {
        &POP_META
    }
}

fn list_argument<'ctx>(
    context: &'ctx ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
) -> Option<&'ctx TList> {
    let TArray::List(list) =
        context.get_expression_type(invocation.get_argument(0, &[b"array"])?)?.get_single_array()?
    else {
        return None;
    };

    Some(list)
}

impl FunctionReturnTypeProvider for ArrayShiftProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"array_shift", b"array_first", b"reset"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let (optional, first) = list_argument(context, invocation)?.known_elements.as_ref()?.get(&0)?;

        (!optional).then(|| first.clone())
    }
}

impl FunctionReturnTypeProvider for ArrayPopProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"array_pop", b"array_last", b"end"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let list = list_argument(context, invocation)?;
        if !list.element_type.is_never() {
            return None;
        }

        let elements = list.known_elements.as_ref()?;
        let (&last_required, _) = elements.iter().rev().find(|(_, (optional, _))| !optional)?;

        elements.range(last_required..).map(|(_, (_, item))| item).fold(None, |result, item| {
            Some(match result {
                Some(result) => combine_union_types(&result, item, context.codebase(), CombinerOptions::default()),
                None => item.clone(),
            })
        })
    }
}
