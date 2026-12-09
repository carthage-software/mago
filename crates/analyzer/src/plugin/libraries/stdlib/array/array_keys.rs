//! `array_keys()` return type provider.
//!
//! PHP filters the keys whenever a `$filter_value` argument is passed, even `null`, so only the one-argument form
//! keeps a non-empty array's keys non-empty; the stub's conditional cannot tell `array_keys($a, null)` from
//! `array_keys($a)`.

use std::sync::Arc;

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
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
        invocation.get_argument(1, &[b"filter_value"])?;

        let array_type = context.get_expression_type(invocation.get_argument(0, &[b"array"])?)?;
        let mut key_types = Vec::new();
        for atomic in array_type.types.iter() {
            let TAtomic::Array(array) = atomic else {
                return None;
            };

            key_types.extend(get_array_parameters(array, context.codebase).0.types.iter().cloned());
        }

        let key_type = TUnion::from_vec(combiner::combine(key_types, context.codebase, Default::default()));

        Some(wrap_atomic(TAtomic::Array(TArray::List(TList::new(Arc::new(key_type))))))
    }
}
