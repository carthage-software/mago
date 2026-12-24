use std::collections::BTreeMap;
use std::sync::Arc;

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::combine_union_types;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::get_never;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "php::array::array_pad",
    "array_pad",
    "Preserves list shapes and known padding lengths through array_pad",
);

const MAX_TRACKED_ELEMENTS: usize = 128;

#[derive(Default)]
pub struct ArrayPadProvider;

impl Provider for ArrayPadProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArrayPadProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_pad")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let array = invocation.get_argument(0, &[b"array"])?;
        let length = invocation.get_argument(1, &[b"length"])?;
        let value = invocation.get_argument(2, &[b"value"])?;

        // `false` or `null` throws, so a call that returns padded the array part.
        let mut arrays =
            context.get_expression_type(array)?.types.iter().filter(|atomic| !atomic.is_null() && !atomic.is_false());
        let (Some(TAtomic::Array(TArray::List(list))), None) = (arrays.next(), arrays.next()) else {
            return None;
        };

        let length = context.get_expression_type(length)?.get_single_literal_int_value()?;
        let target_count = usize::try_from(length.unsigned_abs()).ok()?;
        let array = TArray::List(list.clone());

        if target_count <= array.get_minimum_size() {
            return Some(TUnion::from_atomic(TAtomic::Array(array)));
        }

        if target_count > MAX_TRACKED_ELEMENTS {
            return None;
        }

        let padding_type = context.get_expression_type(value)?;
        let codebase = context.codebase();
        let input_at = |index: usize| {
            list.known_elements
                .as_ref()
                .and_then(|elements| elements.get(&index))
                .map_or_else(|| (*list.element_type).clone(), |(_, element_type)| element_type.clone())
        };

        let minimum = array.get_minimum_size();
        let maximum = match list.known_count {
            Some(known_count) => Some(known_count),
            None if list.element_type.is_never() => Some(
                list.known_elements
                    .as_ref()
                    .and_then(|elements| elements.keys().next_back())
                    .map_or(0, |last| last + 1),
            ),
            None => None,
        };
        let longer = maximum.is_none_or(|maximum| maximum > target_count);
        let largest_padded = maximum.map_or(target_count, |maximum| maximum.min(target_count));

        let mut result_elements = BTreeMap::new();
        for position in 0..target_count {
            let mut position_type: Option<TUnion> = None;
            let mut add = |item_type: &TUnion| {
                position_type = Some(match position_type.take() {
                    Some(existing) => combine_union_types(&existing, item_type, codebase, CombinerOptions::default()),
                    None => item_type.clone(),
                });
            };

            for size in minimum..=largest_padded {
                let padding = target_count - size;
                let item =
                    if length < 0 { position.checked_sub(padding) } else { (position < size).then_some(position) };

                match item {
                    Some(index) => add(&input_at(index)),
                    None => add(padding_type),
                }
            }

            if longer {
                add(&input_at(position));
            }

            result_elements.insert(position, (false, position_type.unwrap_or_else(get_never)));
        }

        let element_type = if longer {
            list.known_elements.iter().flat_map(|elements| elements.range(target_count..)).fold(
                (*list.element_type).clone(),
                |tail, (_, (_, element_type))| {
                    combine_union_types(&tail, element_type, codebase, CombinerOptions::default())
                },
            )
        } else {
            get_never()
        };
        let known_count = (!longer).then_some(target_count);

        Some(TUnion::from_atomic(TAtomic::Array(TArray::List(TList {
            element_type: Arc::new(element_type),
            known_elements: Some(result_elements.into()),
            known_count,
            non_empty: true,
        }))))
    }
}
