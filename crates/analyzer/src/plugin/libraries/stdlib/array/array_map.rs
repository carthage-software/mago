//! `array_map()` return type provider.
//!
//! Preserves array shape (known items/elements) through `array_map` calls
//! by replacing value types with the callback's return type. When the
//! callback's return type contains conditional types (e.g.
//! `($s is non-empty-string ? non-empty-lowercase-string : '')`), they are
//! resolved against the input array's element type so the result is a
//! concrete type rather than the unresolved conditional itself.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::callable::parameter::TCallableParameter;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::callable_comparator::get_own_template_bounds;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_null;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Variable;
use mago_word::Word;

use crate::invocation::analyzer::get_array_values;
use crate::invocation::analyzer::get_maximum_array_size;
use crate::invocation::analyzer::pad_values_of_shorter_arrays;
use crate::invocation::arguments::minimum_unpacked_count;
use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta =
    ProviderMeta::new("php::array::array_map", "array_map", "Preserves array shape through array_map");

#[derive(Default)]
pub struct ArrayMapProvider;

impl Provider for ArrayMapProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArrayMapProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_map")
    }

    fn get_return_type(&self, ctx: &ProviderContext<'_, '_, '_>, call: &InvocationInfo<'_, '_, '_>) -> Option<TUnion> {
        // array_map(?callable $callback, array $array, array ...$arrays)
        let argument_count = call.argument_count();
        if argument_count < 2 {
            return None;
        }

        let callback_arg = call.get_argument(0, &[b"callback"])?;
        let callback_type = ctx.get_expression_type(callback_arg)?;
        let callback_is_null = callback_type.is_null();

        if callback_is_null && argument_count == 2 {
            let array_arg = call.get_argument(1, &[b"array"])?;
            return ctx.get_expression_type(array_arg).cloned();
        }

        if callback_is_null && argument_count > 2 {
            return zip_input_arrays(ctx, call, argument_count);
        }

        let codebase = ctx.codebase();
        let callback_metadata = ctx.get_callable_metadata(callback_arg);
        let declared_return_type =
            callback_metadata.and_then(|metadata| metadata.return_type_metadata.as_ref()).map(|r| &r.type_union);
        let holds_outer_template = |return_type: &TUnion| {
            return_type.get_template_types().into_iter().any(|atomic| {
                matches!(atomic, TAtomic::GenericParameter(parameter)
                    if callback_metadata.is_none_or(|metadata| metadata
                        .template_types
                        .get(&parameter.parameter_name)
                        .is_none_or(|template| template.defining_entity != parameter.defining_entity)))
            })
        };
        let return_type = declared_return_type
            .filter(|declared| depends_on_values(declared) && !holds_outer_template(declared))
            .or_else(|| match callback_type.types.as_ref() {
                [TAtomic::Callable(callable)] => {
                    callable.get_signature().and_then(|signature| signature.get_return_type())
                }
                _ => None,
            })
            .or(declared_return_type)?;
        let return_type = if return_type.is_void() { Cow::Owned(get_null()) } else { Cow::Borrowed(return_type) };

        if argument_count > 2 {
            let arrays: Vec<_> = (1..argument_count)
                .map(|offset| call.get_argument(offset, &[]).and_then(|argument| ctx.get_expression_type(argument)))
                .collect();

            let mut values: Vec<_> = arrays
                .iter()
                .map(|array| array.and_then(|array| get_array_values(array, codebase)).unwrap_or_else(get_mixed))
                .collect();

            pad_values_of_shorter_arrays(&arrays, values.iter_mut().map(Some), false);

            let return_type =
                resolve_callback_return_type(codebase, &return_type, callback_type, callback_metadata, &values)?;
            let mut result = TList::new(Arc::new(return_type));
            result.non_empty = arrays.iter().flatten().any(|array| {
                array.types.iter().all(|atomic| matches!(atomic, TAtomic::Array(array) if array.is_truthy()))
            });

            return Some(wrap_atomic(TAtomic::Array(TArray::List(result))));
        }

        let array_arg = call.get_argument(1, &[b"array"])?;

        let array_type = ctx.get_expression_type(array_arg)?;

        let depends_on_values = depends_on_values(&return_type);
        let resolve_for = |value: &TUnion| {
            resolve_callback_return_type(
                codebase,
                &return_type,
                callback_type,
                callback_metadata,
                std::slice::from_ref(value),
            )
        };

        let map_item = |(optional, value): &(bool, TUnion)| {
            let mut mapped = resolve_for(value)?;
            mapped.set_unproven_item(value.unproven_item());

            Some((*optional, mapped))
        };

        let map_array = |array: &TArray| match array {
            _ if array.is_empty() => Some(TAtomic::Array(array.clone())),
            TArray::Keyed(keyed) if keyed.has_known_items() => {
                let known_items = keyed.get_known_items()?;
                let new_items: BTreeMap<_, _> =
                    known_items.iter().map(|(key, item)| Some((*key, map_item(item)?))).collect::<Option<_>>()?;

                let mut result = TKeyedArray::new().with_known_items(new_items).with_non_empty(keyed.is_non_empty());

                if let Some((key_type, value_type)) = keyed.parameters.as_ref() {
                    result = result.with_parameters(Arc::clone(key_type), Arc::new(resolve_for(value_type)?));
                }

                Some(TAtomic::Array(TArray::Keyed(result)))
            }
            TArray::List(list) if list.known_elements.is_some() => {
                let known_elements = list.known_elements.as_deref()?;
                let new_elements: BTreeMap<_, _> = known_elements
                    .iter()
                    .map(|(idx, element)| Some((*idx, map_item(element)?)))
                    .collect::<Option<_>>()?;

                let result = TList {
                    element_type: if list.element_type.is_never() {
                        Arc::clone(&list.element_type)
                    } else {
                        Arc::new(resolve_for(&list.element_type)?)
                    },
                    known_elements: Some(new_elements.into()),
                    known_count: list.known_count,
                    non_empty: list.non_empty,
                };

                Some(TAtomic::Array(TArray::List(result)))
            }
            TArray::List(list) if depends_on_values => {
                let element_type = resolve_for(&list.element_type)?;
                let mut result = TList::new(Arc::new(element_type));
                result.non_empty = list.non_empty;

                Some(TAtomic::Array(TArray::List(result)))
            }
            TArray::Keyed(keyed) if depends_on_values => {
                let (key_type, value_type) = keyed.parameters.as_ref()?;
                let value_type = resolve_for(value_type)?;
                Some(TAtomic::Array(TArray::Keyed(
                    TKeyedArray::new_with_parameters(Arc::clone(key_type), Arc::new(value_type))
                        .with_non_empty(keyed.is_non_empty()),
                )))
            }
            _ => None,
        };

        let mapped = array_type
            .types
            .iter()
            .map(|atomic| match atomic {
                TAtomic::Array(array) => map_array(array),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;

        Some(TUnion::from_vec(mapped))
    }
}

fn depends_on_values(return_type: &TUnion) -> bool {
    return_type.has_template_types() || holds_conditional(return_type)
}

fn holds_conditional(return_type: &TUnion) -> bool {
    return_type.types.iter().any(|atomic| matches!(atomic, TAtomic::Conditional(_)))
}

fn resolve_callback_return_type(
    codebase: &CodebaseMetadata,
    return_type: &TUnion,
    callback_type: &TUnion,
    metadata: Option<&FunctionLikeMetadata>,
    values: &[TUnion],
) -> Option<TUnion> {
    let Some(metadata) = metadata else {
        return Some(return_type.clone());
    };

    let mut return_type = Cow::Borrowed(return_type);
    if return_type.has_template_types() && !metadata.template_types.is_empty() {
        let parameter_types: Vec<_> = match callback_type.types.as_ref() {
            [TAtomic::Callable(TCallable::Signature(signature))] => {
                signature.get_parameters().iter().map(TCallableParameter::get_type_signature).collect()
            }
            _ => metadata
                .parameters
                .iter()
                .map(|parameter| parameter.type_metadata.as_ref().map(|metadata| &metadata.type_union))
                .collect(),
        };
        let passed_types: Vec<_> = values.iter().map(Some).collect();
        let (bounds, is_exact) = get_own_template_bounds(codebase, metadata, &parameter_types, &passed_types, false);
        if !is_exact {
            return None;
        }

        return_type = Cow::Owned(inferred_type_replacer::replace(&return_type, &bounds, codebase));
    }

    if holds_conditional(&return_type) {
        let arguments: Vec<_> = metadata
            .parameters
            .iter()
            .enumerate()
            .filter(|(_, parameter)| !parameter.flags.is_variadic())
            .filter_map(|(offset, parameter)| {
                let default_type = parameter.default_type.as_ref().map(|default_type| &default_type.type_union);

                Some((parameter.name.0, values.get(offset).or(default_type)?))
            })
            .collect();

        return_type = Cow::Owned(resolve_conditionals_in_return(codebase, &return_type, &arguments));
    }

    Some(return_type.into_owned())
}

fn resolve_conditionals_in_return(
    codebase: &CodebaseMetadata,
    return_type: &TUnion,
    arguments: &[(Word, &TUnion)],
) -> TUnion {
    let mut new_atomics: Vec<TAtomic> = Vec::with_capacity(return_type.types.len());
    for atomic in return_type.types.as_ref() {
        new_atomics.extend(resolve_atomic_with_arguments(codebase, atomic, arguments));
    }

    let mut result = return_type.clone();
    result.types = Cow::Owned(new_atomics);
    result
}

fn resolve_atomic_with_arguments(
    codebase: &CodebaseMetadata,
    atomic: &TAtomic,
    arguments: &[(Word, &TUnion)],
) -> Vec<TAtomic> {
    let TAtomic::Conditional(conditional) = atomic else {
        return vec![atomic.clone()];
    };

    // Substitute the bound parameter inside each branch so a conditional
    // whose then/otherwise references the parameter (e.g. `T is X ? T : null`)
    // also reads as the argument type rather than a bare `TVariable`.
    let then = substitute_parameters_in_union(&conditional.then, arguments);
    let otherwise = substitute_parameters_in_union(&conditional.otherwise, arguments);

    // Recurse to handle conditionals nested inside the branches.
    let then = resolve_conditionals_in_return(codebase, &then, arguments);
    let otherwise = resolve_conditionals_in_return(codebase, &otherwise, arguments);

    let subject = substitute_parameters_in_union(&conditional.subject, arguments);

    if subject.is_never() || subject.types.iter().any(|atomic| matches!(atomic, TAtomic::Variable(_))) {
        return add_union_type(then, &otherwise, codebase, CombinerOptions::default()).types.into_owned();
    }

    let mut comparison_result = ComparisonResult::new();
    let subject_is_contained = union_comparator::is_contained_by(
        codebase,
        &subject,
        &conditional.target,
        false,
        false,
        true,
        &mut comparison_result,
    );

    let are_disjoint = !union_comparator::can_be_identical(codebase, &subject, &conditional.target);

    if are_disjoint {
        return if conditional.negated { then.types.into_owned() } else { otherwise.types.into_owned() };
    }

    if subject_is_contained {
        return if conditional.negated { otherwise.types.into_owned() } else { then.types.into_owned() };
    }

    add_union_type(then, &otherwise, codebase, CombinerOptions::default()).types.into_owned()
}

fn substitute_parameters_in_union(union: &TUnion, arguments: &[(Word, &TUnion)]) -> TUnion {
    let mut new_atomics: Vec<TAtomic> = Vec::with_capacity(union.types.len());
    let mut changed = false;

    for atomic in union.types.as_ref() {
        if let TAtomic::Variable(name) = atomic
            && let Some((_, argument_type)) = arguments.iter().find(|(parameter_name, _)| parameter_name == name)
        {
            new_atomics.extend(argument_type.types.as_ref().iter().cloned());
            changed = true;
        } else {
            new_atomics.push(atomic.clone());
        }
    }

    if !changed {
        return union.clone();
    }

    let mut result = union.clone();
    result.types = Cow::Owned(new_atomics);
    result
}

fn zip_input_arrays(
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
    argument_count: usize,
) -> Option<TUnion> {
    let codebase = context.codebase();
    let mut values: Vec<(TUnion, usize, Option<usize>)> = Vec::with_capacity(argument_count - 1);
    let mut any_input_non_empty = false;
    let (mut first_variable, mut same_variable) = (None, true);

    for offset in 1..argument_count {
        let argument = invocation.get_argument(offset, &[])?;
        let array_type = context.get_expression_type(argument)?;

        let variable = match argument {
            Expression::Variable(Variable::Direct(variable)) => Some(variable.name),
            _ => None,
        };
        if offset == 1 {
            first_variable = variable;
        }
        same_variable &= variable.is_some() && variable == first_variable;

        any_input_non_empty |=
            array_type.types.iter().all(|atomic| matches!(atomic, TAtomic::Array(array) if array.is_truthy()));
        values.push((
            get_array_values(array_type, codebase)?,
            minimum_unpacked_count(array_type),
            get_maximum_array_size(array_type),
        ));
    }

    let elements: BTreeMap<_, _> = values
        .iter()
        .enumerate()
        .map(|(offset, (value, minimum, _))| {
            let is_never_shorter = same_variable
                || values.iter().enumerate().all(|(other, (_, _, maximum))| {
                    other == offset || maximum.is_some_and(|maximum| maximum <= *minimum)
                });

            let value = match value {
                value if is_never_shorter => value.clone(),
                value if value.is_never() => get_null(),
                value => value.clone().as_nullable(),
            };

            (offset, (false, value))
        })
        .collect();

    Some(wrap_atomic(TAtomic::Array(TArray::List(TList {
        element_type: Arc::new(wrap_atomic(TAtomic::Array(TArray::List(TList::from_known_elements(elements))))),
        known_elements: None,
        known_count: None,
        non_empty: any_input_non_empty,
    }))))
}
