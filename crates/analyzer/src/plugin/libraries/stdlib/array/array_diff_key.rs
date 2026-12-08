//! `array_diff_key()` return type provider.

use std::collections::BTreeMap;
use std::sync::Arc;

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "php::array::array_diff_key",
    "array_diff_key",
    "Returns the first array without the keys the others hold",
);

#[derive(Default)]
pub struct ArrayDiffKeyProvider;

impl Provider for ArrayDiffKeyProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArrayDiffKeyProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_diff_key")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let arguments = invocation.arguments();
        let (first, others) = arguments.split_first()?;
        let mut other_arrays = Vec::with_capacity(others.len());
        for argument in others {
            let argument_type = context.get_expression_type(argument.value()?)?;
            if argument.is_unpacked() || !argument_type.is_single() {
                return None;
            }

            let TAtomic::Array(array) = argument_type.get_single() else {
                return None;
            };

            other_arrays.push(array);
        }

        let first_type = context.get_expression_type(first.value()?)?;
        if first.is_unpacked() || !first_type.is_single() {
            return None;
        }

        match first_type.get_single() {
            TAtomic::Array(TArray::List(list)) if list.known_elements.is_none() => {
                if other_arrays.iter().all(|other| !may_hold_list_key(other)) {
                    return Some(first_type.clone());
                }

                if !list.non_empty || other_arrays.iter().any(|other| may_hold_key(other, &ArrayKey::Integer(0))) {
                    return None;
                }

                let mut keyed = TKeyedArray::new_with_parameters(
                    Arc::new(TUnion::from_atomic(TAtomic::Scalar(TScalar::Integer(TInteger::From(0))))),
                    Arc::clone(&list.element_type),
                );
                keyed.known_items =
                    Some(BTreeMap::from([(ArrayKey::Integer(0), (false, (*list.element_type).clone()))]).into());
                keyed.non_empty = true;

                Some(TUnion::from_atomic(TAtomic::Array(TArray::Keyed(keyed))))
            }
            TAtomic::Array(TArray::Keyed(keyed)) if keyed.known_items.is_some() => {
                let mut remaining = keyed.clone();
                let items = Arc::make_mut(remaining.known_items.as_mut()?);
                items.retain(|key, (optional, _)| {
                    if other_arrays.iter().any(|other| surely_holds_key(other, key)) {
                        return false;
                    }

                    if other_arrays.iter().any(|other| may_hold_key(other, key)) {
                        *optional = true;
                    }

                    true
                });

                remaining.non_empty = items.values().any(|(optional, _)| !optional);

                Some(TUnion::from_atomic(TAtomic::Array(TArray::Keyed(remaining))))
            }
            _ => None,
        }
    }
}

fn surely_holds_key(array: &TArray, key: &ArrayKey) -> bool {
    match (array, key) {
        (TArray::Keyed(keyed), _) => {
            keyed.known_items.as_ref().is_some_and(|items| items.get(key).is_some_and(|(optional, _)| !optional))
        }
        (TArray::List(list), ArrayKey::Integer(index)) => usize::try_from(*index).is_ok_and(|index| {
            list.known_elements
                .as_ref()
                .is_some_and(|elements| elements.get(&index).is_some_and(|(optional, _)| !optional))
        }),
        _ => false,
    }
}

fn may_hold_key(array: &TArray, key: &ArrayKey) -> bool {
    match array {
        TArray::Keyed(keyed) => {
            keyed.known_items.as_ref().is_some_and(|items| items.contains_key(key))
                || keyed.parameters.as_ref().is_some_and(|(key_type, _)| key_type_may_hold(key_type, key))
        }
        TArray::List(list) => match key {
            ArrayKey::Integer(index) => {
                *index >= 0
                    && (!list.element_type.is_never()
                        || usize::try_from(*index).is_ok_and(|index| {
                            list.known_elements.as_ref().is_some_and(|elements| elements.contains_key(&index))
                        }))
            }
            _ => false,
        },
    }
}

fn may_hold_list_key(array: &TArray) -> bool {
    match array {
        TArray::Keyed(keyed) => {
            keyed.known_items.as_ref().is_some_and(|items| {
                items.keys().any(|key| {
                    matches!(key, ArrayKey::Integer(index) if *index >= 0)
                        || matches!(key, ArrayKey::ClassLikeConstant { .. })
                })
            }) || keyed.parameters.as_ref().is_some_and(|(key_type, _)| {
                key_type.types.iter().any(|atomic| atomic.is_int() || atomic.is_array_key() || atomic.is_mixed())
            })
        }
        TArray::List(list) => {
            !list.element_type.is_never() || list.known_elements.as_ref().is_some_and(|elements| !elements.is_empty())
        }
    }
}

fn key_type_may_hold(key_type: &TUnion, key: &ArrayKey) -> bool {
    key_type.types.iter().any(|atomic| {
        atomic.is_array_key()
            || atomic.is_mixed()
            || match key {
                ArrayKey::Integer(_) => atomic.is_int(),
                ArrayKey::String(_) => atomic.is_string() || atomic.is_any_string(),
                ArrayKey::ClassLikeConstant { .. } => true,
            }
    })
}
