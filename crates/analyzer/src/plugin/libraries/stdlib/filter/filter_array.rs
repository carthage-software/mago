//! `filter_var_array()` and `filter_input_array()` return type provider.

use std::collections::BTreeMap;

use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::bool::TBool;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_null;
use mago_codex::ttype::union::TUnion;
use mago_word::word;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

use super::common::FILTER_DEFAULT;
use super::common::FILTER_NULL_ON_FAILURE;
use super::common::resolve_filter;

static META: ProviderMeta = ProviderMeta::new(
    "php::filter::filter_array",
    "filter_var_array",
    "Returns the shape a known definition array gives, filtering each entry as filter_var() does",
);

#[derive(Default)]
pub struct FilterArrayProvider;

impl Provider for FilterArrayProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for FilterArrayProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"filter_var_array", b"filter_input_array"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let from_request = invocation.function_name().eq_ignore_ascii_case("filter_input_array");
        let input = if from_request {
            None
        } else {
            match context.get_expression_type(invocation.get_argument(0, &[b"array"])?)?.types.as_ref() {
                [TAtomic::Array(input)] => Some(input),
                _ => return None,
            }
        };

        let [TAtomic::Array(TArray::Keyed(definition))] =
            context.get_expression_type(invocation.get_argument(1, &[b"options"])?)?.types.as_ref()
        else {
            return None;
        };

        if definition.parameters.is_some() {
            return None;
        }

        let definition = definition.get_known_items()?;
        let add_empty = match invocation.get_argument(2, &[b"add_empty"]) {
            None => Some(true),
            Some(add_empty) => {
                let add_empty = context.get_expression_type(add_empty)?;
                if add_empty.is_true() {
                    Some(true)
                } else if add_empty.is_false() {
                    Some(false)
                } else {
                    None
                }
            }
        };

        let codebase = context.codebase();
        let mut items = BTreeMap::new();
        for (key, (entry_optional, entry)) in definition {
            let ArrayKey::String(name) = key else {
                return None;
            };

            if name.is_empty() {
                return None;
            }

            // Whether the input has the key (`None` when it may), and the type of its value.
            let (present, value_type) = match input {
                None => (None, None),
                Some(TArray::Keyed(input)) => match input.get_known_items().and_then(|known| known.get(key)) {
                    Some((false, value_type)) => (Some(true), Some(value_type)),
                    Some((true, value_type)) => (None, Some(value_type)),
                    None => match input.get_generic_parameters() {
                        Some((_, value_type)) => (None, Some(value_type)),
                        None => (Some(false), None),
                    },
                },
                Some(TArray::List(_)) => (Some(false), None),
            };

            let filtered =
                (present != Some(false)).then(|| resolve_entry(context, value_type, entry).unwrap_or_else(get_mixed));

            let item = match (filtered, present, add_empty) {
                (Some(filtered), Some(true), _) => (*entry_optional, filtered),
                (Some(filtered), None, Some(false)) => (true, filtered),
                (Some(filtered), None, add_empty) => (
                    *entry_optional || add_empty.is_none(),
                    add_union_type(filtered, &get_null(), codebase, CombinerOptions::default()),
                ),
                (_, _, Some(false)) => continue,
                (_, _, add_empty) => (*entry_optional || add_empty.is_none(), get_null()),
            };

            items.insert(*key, item);
        }

        let non_empty = items.values().any(|(optional, _)| !optional);
        let mut result = TUnion::from_atomic(TAtomic::Array(TArray::Keyed(
            TKeyedArray::new().with_known_items(items).with_non_empty(non_empty),
        )));

        // `filter_input_array()` gives `null` when the input is not populated, or `false` under a top-level
        // `flags` entry with `FILTER_NULL_ON_FAILURE`.
        if from_request {
            result.types.to_mut().push(TAtomic::Null);
            let flags_may_null_on_failure =
                definition.get(&ArrayKey::String(word("flags"))).is_some_and(|(_, flags)| {
                    flags.types.iter().any(|atomic| {
                        !atomic.is_array()
                            && atomic.get_literal_int_value().is_none_or(|flags| flags & FILTER_NULL_ON_FAILURE != 0)
                    })
                });

            if flags_may_null_on_failure {
                result.types.to_mut().push(TAtomic::Scalar(TScalar::Bool(TBool::r#false())));
            }
        }

        Some(result)
    }
}

/// A definition entry is a filter id, or an array with `filter`, `flags` and `options` entries.
fn resolve_entry(context: &ProviderContext<'_, '_, '_>, value_type: Option<&TUnion>, entry: &TUnion) -> Option<TUnion> {
    if let Some(filter) = entry.get_single_literal_int_value() {
        return resolve_filter(context, value_type, filter, None);
    }

    let [TAtomic::Array(TArray::Keyed(entry_array))] = entry.types.as_ref() else {
        return None;
    };

    let filter = match entry_array.get_known_items()?.get(&ArrayKey::String(word("filter"))) {
        Some((false, filter)) => filter.get_single_literal_int_value()?,
        Some((true, _)) => return None,
        None => FILTER_DEFAULT,
    };

    resolve_filter(context, value_type, filter, Some(entry))
}
