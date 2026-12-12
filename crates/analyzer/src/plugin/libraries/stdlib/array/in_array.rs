use std::sync::Arc;

use mago_codex::assertion::Assertion;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::bool::TBool;
use mago_codex::ttype::get_never;
use mago_codex::ttype::union::TUnion;
use mago_word::word;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::assertion::FunctionAssertionProvider;
use crate::plugin::provider::assertion::InvocationAssertions;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "php::array::in_array",
    "in_array",
    "Removes a literal needle from the haystack's values when a strict in_array() is false",
);

#[derive(Default)]
pub struct InArrayHaystackProvider;

impl Provider for InArrayHaystackProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionAssertionProvider for InArrayHaystackProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"in_array")
    }

    fn get_assertions(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<InvocationAssertions> {
        if !context.get_expression_type(invocation.get_argument(2, &[b"strict"])?)?.is_true() {
            return None;
        }

        let needle = context.get_expression_type(invocation.get_argument(0, &[b"needle"])?)?;
        if !needle.is_single() {
            return None;
        }

        let needle = needle.get_single();
        if !needle.is_literal() && !matches!(needle, TAtomic::Object(TObject::Enum(r#enum)) if r#enum.case.is_some()) {
            return None;
        }

        let haystack = context.get_expression_type(invocation.get_argument(1, &[b"haystack"])?)?;
        let [TAtomic::Array(array)] = haystack.types.as_ref() else {
            return None;
        };

        let narrowed = without_value(array, needle)?;

        let mut assertions = InvocationAssertions::new();
        assertions.add_if_false(word("$haystack"), vec![Assertion::IsIdentical(TAtomic::Array(narrowed))]);

        Some(assertions)
    }
}

fn without_value(array: &TArray, needle: &TAtomic) -> Option<TArray> {
    let mut changed = false;
    let mut remove = |value: &TUnion| match without_atomic(value, needle) {
        Some(narrowed) => {
            changed = true;
            narrowed
        }
        None => value.clone(),
    };

    let narrowed = match array {
        TArray::List(list) => {
            let mut list = list.clone();
            list.element_type = Arc::new(remove(&list.element_type));
            if let Some(elements) = list.known_elements.as_mut() {
                for (_, value) in Arc::make_mut(elements).values_mut() {
                    *value = remove(value);
                }
            }

            TArray::List(list)
        }
        TArray::Keyed(keyed) => {
            let mut keyed = keyed.clone();
            if let Some((_, value)) = keyed.parameters.as_mut() {
                *value = Arc::new(remove(value));
            }

            if let Some(items) = keyed.known_items.as_mut() {
                for (_, value) in Arc::make_mut(items).values_mut() {
                    *value = remove(value);
                }
            }

            TArray::Keyed(keyed)
        }
    };

    changed.then_some(narrowed)
}

fn without_atomic(value: &TUnion, needle: &TAtomic) -> Option<TUnion> {
    let needle_bool = match needle {
        TAtomic::Scalar(TScalar::Bool(TBool { value: Some(boolean) })) => Some(*boolean),
        _ => None,
    };

    let is_general_bool = |atomic: &TAtomic| matches!(atomic, TAtomic::Scalar(TScalar::Bool(TBool { value: None })));
    if !value.types.iter().any(|atomic| atomic == needle || (needle_bool.is_some() && is_general_bool(atomic))) {
        return None;
    }

    let types: Vec<TAtomic> = value
        .types
        .iter()
        .filter(|atomic| *atomic != needle)
        .map(|atomic| match needle_bool {
            Some(boolean) if is_general_bool(atomic) => TAtomic::Scalar(TScalar::Bool(TBool::new(Some(!boolean)))),
            _ => atomic.clone(),
        })
        .collect();

    Some(if types.is_empty() { get_never() } else { TUnion::from_vec(types) })
}
