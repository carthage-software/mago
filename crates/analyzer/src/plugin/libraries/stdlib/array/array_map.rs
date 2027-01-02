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
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_array_parameters;
use mago_codex::ttype::get_null;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Variable;
use mago_word::Word;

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

        let callback_metadata = ctx.get_callable_metadata(callback_arg);
        if argument_count > 2 {
            let return_type = match callback_type.types.as_ref() {
                [TAtomic::Callable(callable)] => {
                    callable.get_signature().and_then(|signature| signature.get_return_type().cloned())
                }
                _ => None,
            }
            .or_else(|| {
                callback_metadata
                    .and_then(|metadata| metadata.return_type_metadata.as_ref())
                    .map(|return_type| return_type.type_union.clone())
            })?;

            if return_type.has_template_types() {
                return None;
            }

            let return_type = if return_type.is_void() { get_null() } else { return_type };

            let is_non_empty = (1..argument_count).any(|offset| {
                call.get_argument(offset, &[]).and_then(|argument| ctx.get_expression_type(argument)).is_some_and(
                    |argument_type| {
                        argument_type
                            .types
                            .iter()
                            .all(|atomic| matches!(atomic, TAtomic::Array(array) if array.is_truthy()))
                    },
                )
            });

            let mut result = TList::new(Arc::new(return_type));
            result.non_empty = is_non_empty;

            return Some(wrap_atomic(TAtomic::Array(TArray::List(result))));
        }

        let array_arg = call.get_argument(1, &[b"array"])?;

        // Fall back to the inferred return type when none is declared, e.g. for
        // an untyped arrow function.
        let declared_return_type =
            callback_metadata.and_then(|metadata| metadata.return_type_metadata.as_ref()).map(|r| &r.type_union);
        let inferred_return_type = if callback_type.is_single()
            && let TAtomic::Callable(callable) = callback_type.get_single()
        {
            callable.get_signature().and_then(|signature| signature.get_return_type())
        } else {
            None
        };
        let mut raw_return_type = declared_return_type.or(inferred_return_type)?.clone();
        if raw_return_type.is_void() {
            raw_return_type = get_null();
        }

        let array_type = ctx.get_expression_type(array_arg)?;

        let codebase = ctx.codebase();

        if raw_return_type.has_template_types()
            && let Some(metadata) = callback_metadata
        {
            let mut default_bounds = TemplateResult::default();
            for parameter in metadata.parameters.iter().skip(1) {
                if let (Some(type_metadata), Some(default_type)) = (&parameter.type_metadata, &parameter.default_type)
                    && let [TAtomic::GenericParameter(generic)] = type_metadata.type_union.types.as_ref()
                {
                    default_bounds.add_lower_bound(
                        generic.parameter_name,
                        generic.defining_entity,
                        default_type.type_union.clone(),
                    );
                }
            }

            if !default_bounds.lower_bounds.is_empty() {
                raw_return_type = inferred_type_replacer::replace(&raw_return_type, &default_bounds, codebase);
            }
        }

        // Only a declared return type can reference the callback's parameter.
        let first_parameter_name = declared_return_type
            .and(callback_metadata)
            .and_then(|metadata| metadata.parameters.first())
            .map(|parameter| parameter.name.0);

        let own_template = callback_type
            .is_single()
            .then(|| callback_type.get_single())
            .and_then(|atomic| if let TAtomic::Callable(callable) = atomic { callable.get_signature() } else { None })
            .and_then(|signature| signature.get_parameters().first())
            .and_then(|parameter| parameter.get_type_signature())
            .or_else(|| {
                callback_metadata
                    .and_then(|metadata| metadata.parameters.first())
                    .and_then(|parameter| parameter.type_metadata.as_ref())
                    .map(|type_metadata| &type_metadata.type_union)
            })
            .and_then(|parameter_type| match parameter_type.types.as_ref() {
                [TAtomic::GenericParameter(parameter)] if raw_return_type.has_template_types() => Some(parameter),
                _ => None,
            });

        let resolve_for = |element: &TUnion| -> TUnion {
            let return_type = match first_parameter_name {
                Some(parameter_name) => {
                    resolve_conditionals_in_return(codebase, &raw_return_type, parameter_name, element)
                }
                None => raw_return_type.clone(),
            };

            let Some(parameter) = own_template else {
                return return_type;
            };

            let mut own_bounds = TemplateResult::default();
            own_bounds.add_lower_bound(parameter.parameter_name, parameter.defining_entity, element.clone());

            inferred_type_replacer::replace(&return_type, &own_bounds, codebase)
        };

        let map_array = |array: &TArray| match array {
            _ if array.is_empty() => Some(TAtomic::Array(array.clone())),
            TArray::Keyed(keyed) if keyed.has_known_items() => {
                let known_items = keyed.get_known_items()?;
                let new_items: BTreeMap<_, _> = known_items
                    .iter()
                    .map(|(key, (optional, value))| (*key, (*optional, resolve_for(value))))
                    .collect();

                let mut result = TKeyedArray::new().with_known_items(new_items).with_non_empty(keyed.is_non_empty());

                if let Some((key_type, value_type)) = keyed.parameters.as_ref() {
                    result = result.with_parameters(Arc::clone(key_type), Arc::new(resolve_for(value_type)));
                }

                Some(TAtomic::Array(TArray::Keyed(result)))
            }
            TArray::List(list) if list.known_elements.is_some() => {
                let known_elements = list.known_elements.as_deref()?;
                let new_elements: BTreeMap<_, _> = known_elements
                    .iter()
                    .map(|(idx, (optional, value))| (*idx, (*optional, resolve_for(value))))
                    .collect();

                let result = TList {
                    element_type: if list.element_type.is_never() {
                        Arc::clone(&list.element_type)
                    } else {
                        Arc::new(resolve_for(&list.element_type))
                    },
                    known_elements: Some(new_elements.into()),
                    known_count: list.known_count,
                    non_empty: list.non_empty,
                };

                Some(TAtomic::Array(TArray::List(result)))
            }
            TArray::List(list) if own_template.is_some() => {
                let element_type = resolve_for(&list.element_type);
                if element_type.has_template_types() {
                    return None;
                }

                let mut result = TList::new(Arc::new(element_type));
                result.non_empty = list.non_empty;

                Some(TAtomic::Array(TArray::List(result)))
            }
            TArray::Keyed(keyed) if own_template.is_some() => {
                let (key_type, value_type) = keyed.parameters.as_ref()?;
                let value_type = resolve_for(value_type);
                if value_type.has_template_types() {
                    return None;
                }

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

fn resolve_conditionals_in_return(
    codebase: &CodebaseMetadata,
    return_type: &TUnion,
    parameter_name: Word,
    argument_type: &TUnion,
) -> TUnion {
    let mut new_atomics: Vec<TAtomic> = Vec::with_capacity(return_type.types.len());
    for atomic in return_type.types.as_ref() {
        new_atomics.extend(resolve_atomic_with_argument(codebase, atomic, parameter_name, argument_type));
    }

    let mut result = return_type.clone();
    result.types = Cow::Owned(new_atomics);
    result
}

fn resolve_atomic_with_argument(
    codebase: &CodebaseMetadata,
    atomic: &TAtomic,
    parameter_name: Word,
    argument_type: &TUnion,
) -> Vec<TAtomic> {
    let TAtomic::Conditional(conditional) = atomic else {
        return vec![atomic.clone()];
    };

    // Substitute the bound parameter inside each branch so a conditional
    // whose then/otherwise references the parameter (e.g. `T is X ? T : null`)
    // also reads as the argument type rather than a bare `TVariable`.
    let then = substitute_parameter_in_union(&conditional.then, parameter_name, argument_type);
    let otherwise = substitute_parameter_in_union(&conditional.otherwise, parameter_name, argument_type);

    // Recurse to handle conditionals nested inside the branches.
    let then = resolve_conditionals_in_return(codebase, &then, parameter_name, argument_type);
    let otherwise = resolve_conditionals_in_return(codebase, &otherwise, parameter_name, argument_type);

    let subject = substitute_parameter_in_union(&conditional.subject, parameter_name, argument_type);

    if subject.is_never() {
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

fn substitute_parameter_in_union(union: &TUnion, parameter_name: Word, argument_type: &TUnion) -> TUnion {
    let mut new_atomics: Vec<TAtomic> = Vec::with_capacity(union.types.len());
    let mut changed = false;

    for atomic in union.types.as_ref() {
        if matches!(atomic, TAtomic::Variable(name) if *name == parameter_name) {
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
    let mut tuple_items: BTreeMap<usize, (bool, TUnion)> = BTreeMap::new();
    let mut any_input_non_empty = false;
    let (mut first_variable, mut same_variable) = (None, true);
    let (mut first_size, mut same_size) = (None, true);

    for offset in 0..argument_count - 1 {
        let argument = invocation.get_argument(offset + 1, &[])?;
        let array_type = context.get_expression_type(argument)?;

        let variable = match argument {
            Expression::Variable(Variable::Direct(variable)) => Some(variable.name),
            _ => None,
        };
        let size = exact_size(array_type);
        if offset == 0 {
            (first_variable, first_size) = (variable, size);
        }
        same_variable &= variable.is_some() && variable == first_variable;
        same_size &= size.is_some() && size == first_size;

        let mut value_type: Option<TUnion> = None;
        let mut input_non_empty = true;
        for atomic in array_type.types.as_ref() {
            let TAtomic::Array(array) = atomic else {
                return None;
            };

            let value = get_array_parameters(array, codebase).1;
            value_type = Some(match value_type {
                Some(existing) => add_union_type(existing, &value, codebase, CombinerOptions::default()),
                None => value,
            });
            input_non_empty &= array.is_truthy();
        }

        any_input_non_empty |= input_non_empty;
        tuple_items.insert(offset, (false, value_type?));
    }

    if !same_variable && !same_size {
        tuple_items = tuple_items
            .into_iter()
            .map(|(offset, (optional, value_type))| (offset, (optional, value_type.as_nullable())))
            .collect();
    }

    Some(wrap_atomic(TAtomic::Array(TArray::List(TList {
        element_type: Arc::new(wrap_atomic(TAtomic::Array(TArray::List(TList::from_known_elements(tuple_items))))),
        known_elements: None,
        known_count: None,
        non_empty: any_input_non_empty,
    }))))
}

fn exact_size(array_type: &TUnion) -> Option<usize> {
    let [TAtomic::Array(array)] = array_type.types.as_ref() else {
        return None;
    };

    match array {
        _ if array.is_empty() => Some(0),
        TArray::List(list) if list.element_type.is_never() => list
            .known_elements
            .as_ref()
            .filter(|elements| elements.values().all(|(optional, _)| !optional))
            .map(|elements| elements.len()),
        TArray::Keyed(keyed) if keyed.parameters.is_none() => keyed
            .known_items
            .as_ref()
            .filter(|items| items.values().all(|(optional, _)| !optional))
            .map(|items| items.len()),
        _ => None,
    }
}
