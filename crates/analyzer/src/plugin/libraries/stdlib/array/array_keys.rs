//! `array_keys()` return type provider.
//!
//! PHP filters the keys whenever a `$filter_value` argument is passed, even `null`, so only the one-argument form
//! keeps a non-empty array's keys non-empty; the stub's conditional cannot tell `array_keys($a, null)` from
//! `array_keys($a)`. Without a filter, an array whose keys are all known gives exactly those keys.

use std::collections::BTreeMap;
use std::sync::Arc;

use mago_codex::metadata::CodebaseMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::combiner;
use mago_codex::ttype::get_array_parameters;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "php::array::array_keys",
    "array_keys",
    "Returns a possibly empty list of keys when a filter value is passed",
);

/// Provider for the `array_keys()` function.
#[derive(Default)]
pub struct ArrayKeysProvider;

impl Provider for ArrayKeysProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArrayKeysProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_keys")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let array_type = context.get_expression_type(invocation.get_argument(0, &[b"array"])?)?;
        if invocation.get_argument(1, &[b"filter_value"]).is_none() {
            return get_known_keys(array_type, context.codebase);
        }

        let mut key_types = Vec::new();
        for atomic in array_type.types.iter() {
            let TAtomic::Array(array) = atomic else {
                return None;
            };

            key_types.extend(get_array_parameters(array, context.codebase).0.types.iter().cloned());
        }

        let key_type =
            TUnion::from_vec(combiner::combine(key_types, context.codebase, combiner::CombinerOptions::default()));

        Some(wrap_atomic(TAtomic::Array(TArray::List(TList::new(Arc::new(key_type))))))
    }
}

/// The keys of an array whose keys are all known and present: `array_keys(['a' => 1])` is `list{'a'}`. Shapes do not
/// keep the order of their keys, so with more than one key only the set is known: `non-empty-list<'a'|'b'>`.
fn get_known_keys(array_type: &TUnion, codebase: &CodebaseMetadata) -> Option<TUnion> {
    let [TAtomic::Array(TArray::Keyed(keyed))] = array_type.types.as_ref() else {
        return None;
    };

    if keyed.parameters.is_some() {
        return None;
    }

    let items = keyed.known_items.as_deref()?;
    if items.is_empty() || items.values().any(|(optional, _)| *optional) {
        return None;
    }

    let list = match items.keys().next() {
        Some(key) if items.len() == 1 => TList::from_known_elements(BTreeMap::from([(0, (false, key.to_union()))])),
        _ => {
            let keys = items.keys().map(ArrayKey::to_atomic).collect();
            let keys = combiner::combine(keys, codebase, combiner::CombinerOptions::default());

            TList::new_non_empty(Arc::new(TUnion::from_vec(keys)))
        }
    };

    Some(wrap_atomic(TAtomic::Array(TArray::List(list))))
}
