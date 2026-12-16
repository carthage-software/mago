//! `array_filter()` return type provider.
//!
//! Narrows the value type(s) of the input array based on the callback; or, with
//! no callback, PHP's default truthy filter. When the input array has a known
//! shape (`array{key: T, ...}`), the shape is preserved in the result but each
//! entry is marked optional (since any entry may be dropped by the filter).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use mago_codex::assertion::Assertion;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::mixed::truthiness::TMixedTruthiness;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::combiner::combine;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::atomic_comparator;
use mago_codex::ttype::get_array_parameters;
use mago_codex::ttype::get_keyed_array;
use mago_codex::ttype::intersect_union_types;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta =
    ProviderMeta::new("php::array::array_filter", "array_filter", "Returns filtered array with narrowed value type");

/// Provider for the `array_filter()` function.
///
/// Narrows the value type based on callback assertions or truthiness filtering.
#[derive(Default)]
pub struct ArrayFilterProvider;

impl Provider for ArrayFilterProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArrayFilterProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_filter")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let array_argument = invocation.get_argument(0, &[b"array"])?;
        let array_type = context.get_expression_type(array_argument)?;

        let callback_argument = invocation.get_argument(1, &[b"callback"]);

        let codebase = context.codebase();

        if let Some(callback_arg) = callback_argument {
            let callback_type = context.get_expression_type(callback_arg)?;
            if callback_type.is_null() {
                return filter_arrays(array_type, codebase, filter_falsy_atomics, None);
            }

            let callback_metadata = context.get_callable_metadata(callback_arg)?;
            if callback_metadata.if_true_assertions.is_empty() {
                return None;
            }

            let mode = match invocation.get_argument(2, &[b"mode"]) {
                Some(mode) => context.get_expression_type(mode)?.get_single_literal_int_value()?,
                None => 0,
            };

            let assertions_for = |position: usize| {
                let name = callback_metadata.parameters.get(position)?.get_name().0;
                callback_metadata.if_true_assertions.get(&name)
            };

            let (value_assertions, key_assertions) = match mode {
                0 => (assertions_for(0), None),
                1 => (assertions_for(0), assertions_for(1)),
                2 => (None, assertions_for(0)),
                _ => return None,
            };

            let key_filter = key_assertions.map(|assertions| {
                Box::new(move |key_type: TUnion| {
                    (!is_rejected(&key_type, assertions, codebase))
                        .then(|| narrow_by_assertions(key_type, assertions, codebase))
                }) as Box<KeyFilter<'_>>
            });

            return filter_arrays(
                array_type,
                codebase,
                |value_type| match value_assertions {
                    Some(assertions) if is_rejected(&value_type, assertions, codebase) => FilterOutcome::Removed,
                    Some(assertions) => {
                        FilterOutcome::KeptAsOptional(narrow_by_assertions(value_type, assertions, codebase))
                    }
                    None => FilterOutcome::KeptAsOptional(value_type),
                },
                key_filter.as_deref(),
            );
        }

        filter_arrays(array_type, codebase, filter_falsy_atomics, None)
    }
}

/// Apply `filter` to the values, and `key_filter` (when given) to the keys, of every array atomic
/// in `array_type`, unioning the results. `key_filter` gives `None` for a key the callback rejects.
fn filter_arrays<F>(
    array_type: &TUnion,
    codebase: &CodebaseMetadata,
    filter: F,
    key_filter: Option<&KeyFilter<'_>>,
) -> Option<TUnion>
where
    F: Fn(TUnion) -> FilterOutcome,
{
    let mut result: Option<TUnion> = None;
    for atomic in array_type.types.as_ref() {
        let TAtomic::Array(array) = atomic else {
            return None;
        };

        let filtered = filter_atomic_array(array, &filter, key_filter, codebase)?;
        result = Some(match result {
            Some(acc) => add_union_type(acc, &filtered, codebase, CombinerOptions::default()),
            None => filtered,
        });
    }

    result
}

/// Whether no value of `value_type` can satisfy `assertions`.
fn is_rejected(value_type: &TUnion, assertions: &[Assertion], codebase: &CodebaseMetadata) -> bool {
    let overlaps = |variant: &TAtomic, asserted: &TAtomic| {
        atomic_comparator::is_contained_by(codebase, variant, asserted, false, &mut ComparisonResult::default())
            || atomic_comparator::is_contained_by(codebase, asserted, variant, false, &mut ComparisonResult::default())
            || intersect_union_types(
                &TUnion::from_atomic(variant.clone()),
                &TUnion::from_atomic(asserted.clone()),
                codebase,
            )
            .is_some_and(|intersection| intersection.types.iter().any(|atomic| !atomic.is_never()))
    };

    let asserted_types: Vec<&TAtomic> = assertions
        .iter()
        .filter_map(|assertion| match assertion {
            Assertion::IsType(atomic) | Assertion::IsIdentical(atomic) => Some(atomic),
            _ => None,
        })
        .collect();

    if !asserted_types.is_empty() && asserted_types.len() == assertions.len() {
        return value_type
            .types
            .iter()
            .all(|variant| asserted_types.iter().all(|asserted| !overlaps(variant, asserted)));
    }

    assertions.iter().any(|assertion| {
        matches!(assertion, Assertion::IsNotType(atomic) if value_type.types.iter().all(|variant| {
            atomic_comparator::is_contained_by(codebase, variant, atomic, false, &mut ComparisonResult::default())
        }))
    })
}

type KeyFilter<'callback> = dyn Fn(TUnion) -> Option<TUnion> + 'callback;

/// The outcome of filtering a single value type.
enum FilterOutcome {
    Removed,
    KeptAsRequired(TUnion),
    KeptAsOptional(TUnion),
}

fn filter_atomic_array<F>(
    array: &TArray,
    filter: &F,
    key_filter: Option<&KeyFilter<'_>>,
    codebase: &CodebaseMetadata,
) -> Option<TUnion>
where
    F: Fn(TUnion) -> FilterOutcome,
{
    if let TArray::Keyed(keyed) = array
        && keyed.known_items.is_some()
    {
        let items = keyed.known_items.as_deref()?;

        let mut new_known_items: BTreeMap<ArrayKey, (bool, TUnion)> = BTreeMap::new();
        for (key, (original_optional, value_type)) in items {
            let optional = match key_filter {
                Some(key_filter) if key_filter(key.to_union()).is_none() => continue,
                Some(_) => true,
                None => *original_optional,
            };

            match filter(value_type.clone()) {
                FilterOutcome::Removed => {}
                FilterOutcome::KeptAsRequired(filtered) => {
                    new_known_items.insert(*key, (optional, filtered));
                }
                FilterOutcome::KeptAsOptional(filtered) => {
                    new_known_items.insert(*key, (true, filtered));
                }
            }
        }

        let mut parameters = None;
        if let Some((key_param, value_param)) = &keyed.parameters {
            let key_param = match key_filter {
                Some(key_filter) => key_filter((**key_param).clone()).map(Arc::new),
                None => Some(Arc::clone(key_param)),
            };

            if let Some(key_param) = key_param {
                match filter((**value_param).clone()) {
                    FilterOutcome::Removed => {}
                    FilterOutcome::KeptAsRequired(filtered_values) | FilterOutcome::KeptAsOptional(filtered_values) => {
                        parameters = Some((key_param, Arc::new(filtered_values)));
                    }
                }
            }
        }

        if new_known_items.is_empty() && parameters.is_none() {
            return Some(wrap_atomic(TAtomic::Array(TArray::Keyed(TKeyedArray::new()))));
        }

        let mut result = TKeyedArray::new();
        if !new_known_items.is_empty() {
            result = result.with_known_items(new_known_items);
        }

        if let Some((k, v)) = parameters {
            result = result.with_parameters(k, v);
        }

        return Some(wrap_atomic(TAtomic::Array(TArray::Keyed(result))));
    }

    let (key_type, value_type) = get_array_parameters(array, codebase);
    let key_type = match key_filter {
        Some(key_filter) => match key_filter(key_type) {
            Some(key_type) => key_type,
            None => return Some(wrap_atomic(TAtomic::Array(TArray::Keyed(TKeyedArray::new())))),
        },
        None => key_type,
    };

    let filtered_values = match filter(value_type) {
        FilterOutcome::Removed => return None,
        FilterOutcome::KeptAsRequired(v) | FilterOutcome::KeptAsOptional(v) => v,
    };

    Some(get_keyed_array(key_type, filtered_values))
}

fn filter_falsy_atomics(value_type: TUnion) -> FilterOutcome {
    if value_type.is_always_truthy() {
        return FilterOutcome::KeptAsRequired(value_type);
    }

    if value_type.is_always_falsy() {
        return FilterOutcome::Removed;
    }

    let mut narrowed = Vec::new();
    for atomic in value_type.types.as_ref() {
        if atomic.is_falsy() {
            continue;
        }

        narrowed.push(if atomic.is_truthy() { atomic.clone() } else { narrow_atomic_to_truthy(atomic.clone()) });
    }

    if narrowed.is_empty() { FilterOutcome::Removed } else { FilterOutcome::KeptAsOptional(TUnion::from_vec(narrowed)) }
}

fn narrow_atomic_to_truthy(atomic: TAtomic) -> TAtomic {
    match atomic {
        TAtomic::Scalar(TScalar::Bool(b)) if b.is_general() => TAtomic::Scalar(TScalar::r#true()),
        TAtomic::Scalar(TScalar::String(mut string)) if !string.is_known_literal() => {
            string.is_truthy = true;
            string.is_non_empty = true;

            TAtomic::Scalar(TScalar::String(string))
        }
        TAtomic::Array(TArray::List(mut list)) => {
            list.non_empty = true;

            TAtomic::Array(TArray::List(list))
        }
        TAtomic::Array(TArray::Keyed(mut keyed)) => {
            keyed.non_empty = true;

            TAtomic::Array(TArray::Keyed(keyed))
        }
        TAtomic::Mixed(mixed) => TAtomic::Mixed(mixed.with_truthiness(TMixedTruthiness::Truthy)),
        other => other,
    }
}

/// Narrows `value_type` by the assertions of one `@assert-if-true` tag: type assertions are
/// alternatives (`int|string`), so their results are joined; others apply in turn.
pub(super) fn narrow_by_assertions(
    value_type: TUnion,
    assertions: &[Assertion],
    codebase: &CodebaseMetadata,
) -> TUnion {
    let assertions: Cow<'_, [Assertion]> =
        if assertions.iter().any(|assertion| matches!(assertion, Assertion::IsIdentical(_))) {
            Cow::Owned(
                assertions
                    .iter()
                    .map(|assertion| match assertion {
                        Assertion::IsIdentical(atomic) => Assertion::IsType(atomic.clone()),
                        assertion => assertion.clone(),
                    })
                    .collect(),
            )
        } else {
            Cow::Borrowed(assertions)
        };

    if assertions.len() > 1 && assertions.iter().all(|assertion| matches!(assertion, Assertion::IsType(_))) {
        let narrowed: Vec<TAtomic> = assertions
            .iter()
            .flat_map(|assertion| {
                let narrowed = apply_assertion_to_narrow_type(value_type.clone(), assertion, codebase);
                if narrowed == value_type { vec![] } else { narrowed.types.into_owned() }
            })
            .collect();

        return if narrowed.is_empty() {
            value_type
        } else {
            TUnion::from_vec(combine(narrowed, codebase, CombinerOptions::default()))
        };
    }

    assertions
        .iter()
        .fold(value_type, |narrowed, assertion| apply_assertion_to_narrow_type(narrowed, assertion, codebase))
}

pub(super) fn apply_assertion_to_narrow_type(
    original_type: TUnion,
    assertion: &Assertion,
    codebase: &CodebaseMetadata,
) -> TUnion {
    match assertion {
        Assertion::IsType(atomic) => {
            // Intersect each variant with the asserted type:
            //   variant ⊆ asserted  -> keep the (narrower) variant
            //   asserted ⊆ variant  -> keep the (narrower) asserted type, e.g. `int ⊆ mixed`
            //   no overlap          -> drop the variant
            let mut retained: Vec<TAtomic> = Vec::new();
            for variant in original_type.types.as_ref().iter() {
                if atomic.is_float() && variant.is_int() {
                    continue;
                }

                let variant_is_subtype = atomic_comparator::is_contained_by(
                    codebase,
                    variant,
                    atomic,
                    false,
                    &mut ComparisonResult::default(),
                );

                if variant_is_subtype {
                    retained.push(variant.clone());
                    continue;
                }

                let asserted_is_subtype = atomic_comparator::is_contained_by(
                    codebase,
                    atomic,
                    variant,
                    false,
                    &mut ComparisonResult::default(),
                );

                if asserted_is_subtype {
                    retained.push(atomic.clone());
                } else if let Some(intersection) = intersect_union_types(
                    &TUnion::from_atomic(variant.clone()),
                    &TUnion::from_atomic(atomic.clone()),
                    codebase,
                ) {
                    retained.extend(intersection.types.iter().filter(|atomic| !atomic.is_never()).cloned());
                }
            }

            if retained.is_empty() { original_type } else { TUnion::from_vec(retained) }
        }
        Assertion::IsNotType(atomic) => {
            let mut result = original_type.clone();
            result.types.to_mut().retain(|t| {
                !atomic_comparator::is_contained_by(codebase, t, atomic, false, &mut ComparisonResult::default())
            });

            if result.types.is_empty() { original_type } else { result }
        }
        _ => original_type,
    }
}
