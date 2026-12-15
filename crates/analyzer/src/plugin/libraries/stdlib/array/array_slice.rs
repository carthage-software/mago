use std::collections::BTreeMap;
use std::sync::Arc;

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::get_never;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "php::array::array_slice",
    "array_slice",
    "Keeps the shape of a list of known length sliced with literal bounds",
);

#[derive(Default)]
pub struct ArraySliceProvider;

impl Provider for ArraySliceProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArraySliceProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_slice")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let array = invocation.get_argument(0, &[b"array"])?;
        let offset = invocation.get_argument(1, &[b"offset"])?;

        let TArray::List(list) = context.get_expression_type(array)?.get_single_array()? else {
            return None;
        };

        let elements = list.known_elements.as_ref()?;
        if !list.element_type.is_never() || elements.values().any(|(optional, _)| *optional) {
            return None;
        }

        let count = i64::try_from(elements.len()).ok()?;
        let offset = context.get_expression_type(offset)?.get_single_literal_int_value()?;
        let length = match invocation.get_argument(2, &[b"length"]) {
            Some(length) => {
                let length_type = context.get_expression_type(length)?;
                if length_type.is_null() { None } else { Some(length_type.get_single_literal_int_value()?) }
            }
            None => None,
        };

        let preserve_keys = match invocation.get_argument(3, &[b"preserve_keys"]) {
            Some(preserve_keys) => {
                let preserve_keys_type = context.get_expression_type(preserve_keys)?;
                if preserve_keys_type.is_true() {
                    true
                } else if preserve_keys_type.is_false() {
                    false
                } else {
                    return None;
                }
            }
            None => false,
        };

        let start = if offset < 0 { (count + offset).max(0) } else { offset.min(count) };
        let end = match length {
            Some(length) if length < 0 => (count + length).max(start),
            Some(length) => start.saturating_add(length).min(count),
            None => count,
        };

        let sliced = (start..end)
            .map(|index| Some((index, elements.get(&usize::try_from(index).ok()?)?.1.clone())))
            .collect::<Option<Vec<_>>>()?;

        if sliced.is_empty() {
            return Some(TUnion::from_atomic(TAtomic::Array(TArray::Keyed(TKeyedArray::new()))));
        }

        if preserve_keys && start > 0 {
            let items = sliced.into_iter().map(|(index, item)| (ArrayKey::Integer(index), (false, item))).collect();

            return Some(TUnion::from_atomic(TAtomic::Array(TArray::Keyed(
                TKeyedArray::new().with_known_items(items).with_non_empty(true),
            ))));
        }

        let known_count = sliced.len();
        let known_elements: BTreeMap<usize, (bool, TUnion)> =
            sliced.into_iter().enumerate().map(|(position, (_, item))| (position, (false, item))).collect();

        Some(TUnion::from_atomic(TAtomic::Array(TArray::List(TList {
            element_type: Arc::new(get_never()),
            known_elements: Some(known_elements.into()),
            known_count: Some(known_count),
            non_empty: true,
        }))))
    }
}
