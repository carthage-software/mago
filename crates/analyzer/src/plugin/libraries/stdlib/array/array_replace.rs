//! `array_replace()` return type provider.

use std::sync::Arc;

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::combiner::combine;
use mago_codex::ttype::union::TUnion;

use crate::expression::array::merge_spread_members;
use crate::expression::binary::arithmetic::compose_keyed_plus;
use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::libraries::stdlib::array::array_merge::join_key_templates;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;
use crate::utils::template::with_template_bounds;

static META: ProviderMeta =
    ProviderMeta::new("php::array::array_replace", "array_replace", "Returns the shape of the replaced array");

#[derive(Default)]
pub struct ArrayReplaceProvider;

impl Provider for ArrayReplaceProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArrayReplaceProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_replace")
    }

    fn get_return_type(&self, ctx: &ProviderContext<'_, '_, '_>, call: &InvocationInfo<'_, '_, '_>) -> Option<TUnion> {
        if let Some(replaced) = replace_lists(ctx, call).or_else(|| join_key_templates(ctx, call, false)) {
            return Some(replaced);
        }

        let mut replaced: Option<TKeyedArray> = None;
        for argument in call.arguments() {
            let bound_type = with_template_bounds(ctx.get_expression_type(argument.value()?)?);
            let argument_type = &*bound_type;
            let merged_members = (!argument_type.is_single())
                .then(|| merge_spread_members(argument_type, ctx.codebase(), CombinerOptions::default()))
                .flatten();
            let argument_type = merged_members.as_ref().unwrap_or(argument_type);
            if argument.is_unpacked() || !argument_type.is_single() {
                return None;
            }

            let TAtomic::Array(TArray::Keyed(keyed)) = argument_type.get_single() else {
                return None;
            };

            let keyed = keyed.specialize(None, ctx.codebase());
            replaced = Some(match replaced {
                Some(replaced) => compose_keyed_plus(&keyed, &replaced, ctx.codebase()),
                None => keyed.into_owned(),
            });
        }

        Some(TUnion::from_atomic(TAtomic::Array(TArray::Keyed(replaced?))))
    }
}

/// Replacing a list with lists keeps the keys `0..n`, so the result is a list of every item type.
fn replace_lists(context: &ProviderContext<'_, '_, '_>, invocation: &InvocationInfo<'_, '_, '_>) -> Option<TUnion> {
    let mut element_types = Vec::new();
    let mut non_empty = false;
    for argument in invocation.arguments() {
        let argument_type = with_template_bounds(context.get_expression_type(argument.value()?)?);
        if argument.is_unpacked() || !argument_type.is_single() {
            return None;
        }

        let TAtomic::Array(TArray::List(list)) = argument_type.get_single() else {
            return None;
        };

        non_empty |= list.non_empty;
        element_types.extend(list.element_type.types.iter().filter(|atomic| !atomic.is_never()).cloned());
        for (_, element_type) in list.known_elements.iter().flat_map(|elements| elements.values()) {
            element_types.extend(element_type.types.iter().cloned());
        }
    }

    if element_types.is_empty() {
        return None;
    }

    let element_type = combine(element_types, context.codebase(), CombinerOptions::default());
    let mut list = TList::new(Arc::new(TUnion::from_vec(element_type)));
    list.non_empty = non_empty;

    Some(TUnion::from_atomic(TAtomic::Array(TArray::List(list))))
}
