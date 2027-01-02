use std::borrow::Cow;
use std::sync::Arc;

use mago_word::Word;

use crate::identifier::function_like::FunctionLikeIdentifier;
use crate::metadata::CodebaseMetadata;
use crate::metadata::class_like::TemplateTypes;
use crate::metadata::function_like::FunctionLikeMetadata;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::callable::TCallable;
use crate::ttype::atomic::callable::TCallableSignature;
use crate::ttype::atomic::callable::parameter::TCallableParameter;
use crate::ttype::atomic::conditional::TConditional;
use crate::ttype::atomic::object::TObject;
use crate::ttype::cast::can_atomic_be_callable;
use crate::ttype::cast::cast_atomic_to_callable;
use crate::ttype::cast::split_array_callable;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::union_comparator;
use crate::ttype::expander::TypeExpansionOptions;
use crate::ttype::expander::contains_parameter_variable;
use crate::ttype::expander::expand_union;
use crate::ttype::expander::get_parameter_dependent_signature_of_function_like_identifier;
use crate::ttype::expander::get_signature_of_function_like_identifier;
use crate::ttype::get_array_parameters;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::inferred_type_replacer;
use crate::ttype::union::TUnion;

pub(crate) fn is_contained_by(
    codebase: &CodebaseMetadata,
    input_type_part: &TAtomic,
    container_type_part: &TAtomic,
    atomic_comparison_result: &mut ComparisonResult,
) -> bool {
    let TAtomic::Callable(TCallable::Signature(container_signature)) = container_type_part else {
        return false;
    };

    if let Some(parts) = split_array_callable(input_type_part) {
        return parts.iter().all(|part| {
            if can_atomic_be_callable(part, codebase) {
                return is_contained_by(codebase, part, container_type_part, atomic_comparison_result);
            }

            atomic_comparison_result.type_coerced = Some(true);
            atomic_comparison_result.type_coerced_from_nested_mixed = Some(true);

            false
        });
    }

    let Some(input_callable) = cast_atomic_to_callable(input_type_part, codebase, None) else {
        if can_atomic_be_callable(input_type_part, codebase) {
            atomic_comparison_result.type_coerced = Some(true);
            atomic_comparison_result.type_coerced_from_nested_mixed = Some(true);
        }

        return false;
    };

    let input_signature = match input_callable.as_ref() {
        TCallable::Signature(signature) => Cow::Borrowed(signature),
        TCallable::Alias(function_like_identifier) => {
            let Some(signature) = get_signature_of_function_like_identifier(function_like_identifier, codebase) else {
                return false;
            };

            Cow::Owned(signature)
        }
    };

    if container_signature.is_closure() && !input_signature.is_closure() {
        return false;
    }

    if container_signature.is_pure() && !input_signature.has_no_side_effects() {
        return false;
    }

    if container_signature.is_static
        && !input_signature.is_static
        && !input_signature.source.is_some_and(|source| {
            matches!(source, FunctionLikeIdentifier::Function(_))
                || codebase.get_function_like(&source).is_some_and(|metadata| {
                    metadata.flags.is_static()
                        || metadata.method_metadata.as_ref().is_some_and(|method| method.is_static)
                })
        })
    {
        return false;
    }

    let container_params = container_signature.get_parameters();
    let input_params = input_signature.get_parameters();
    let input_has_variadic = input_params.last().is_some_and(|p| p.is_variadic());
    let container_is_unspecified = matches!(container_params, [parameter]
        if parameter.is_variadic() && parameter.get_type_signature().is_none_or(TUnion::is_mixed));
    if !input_has_variadic
        && !container_is_unspecified
        && (container_params.len() > input_params.len()
            || container_params.last().is_some_and(|p| {
                p.is_variadic() && p.get_type_signature().is_some_and(|parameter_type| !parameter_type.is_mixed())
            }))
    {
        let input_is_strict = match input_callable.as_ref() {
            TCallable::Alias(identifier) => {
                codebase.get_function_like(identifier).is_some_and(|m| m.flags.is_built_in())
            }
            TCallable::Signature(signature) => signature.get_source().is_some_and(|identifier| {
                codebase.get_function_like(&identifier).is_some_and(|m| m.flags.is_built_in())
            }),
        };

        if input_is_strict {
            return false;
        }
    }

    let input_signature = match bind_own_templates(codebase, &input_signature, container_params) {
        Some(bound_signature) => Cow::Owned(bound_signature),
        None => input_signature,
    };

    let input_params = input_signature.get_parameters();
    let mut own_bounds = TemplateResult::default();
    for (i, input_parameter) in input_params.iter().enumerate() {
        let container_parameter;
        if let Some(inner) = container_params.get(i) {
            container_parameter = inner;
        } else if let Some(last_parameter) = container_params.last().filter(|p| p.is_variadic()) {
            container_parameter = last_parameter;
        } else {
            if input_parameter.has_default() || input_parameter.is_variadic() {
                break;
            }

            return false;
        }

        if container_parameter.has_default()
            && !container_parameter.is_variadic()
            && !input_parameter.has_default()
            && !input_parameter.is_variadic()
        {
            return false;
        }

        let Some(container_parameter_type) = container_parameter.get_type_signature() else {
            continue;
        };

        if container_parameter_type.is_mixed() {
            continue;
        }

        let Some(input_parameter_type) = input_parameter.get_type_signature() else {
            continue;
        };

        let mut parameter_comparison_result = ComparisonResult::new();

        if !union_comparator::is_contained_by_with_erased_template_arguments(
            codebase,
            container_parameter_type,
            input_parameter_type,
            &mut parameter_comparison_result,
        ) {
            return false;
        }

        if let [TAtomic::GenericParameter(parameter)] = input_parameter_type.types.as_ref()
            && !container_parameter_type.has_template_types()
        {
            own_bounds.add_lower_bound(
                parameter.parameter_name,
                parameter.defining_entity,
                container_parameter_type.clone(),
            );
        }

        atomic_comparison_result
            .type_variable_lower_bounds
            .extend(parameter_comparison_result.type_variable_upper_bounds);

        atomic_comparison_result
            .type_variable_upper_bounds
            .extend(parameter_comparison_result.type_variable_lower_bounds);
    }

    if let Some(variadic_type) = input_params
        .last()
        .filter(|parameter| parameter.is_variadic())
        .and_then(|parameter| parameter.get_type_signature())
    {
        for container_parameter_type in
            container_params.iter().skip(input_params.len()).filter_map(|parameter| parameter.get_type_signature())
        {
            if !container_parameter_type.is_mixed()
                && !container_parameter_type.has_template_types()
                && !union_comparator::is_contained_by_with_erased_template_arguments(
                    codebase,
                    container_parameter_type,
                    variadic_type,
                    &mut ComparisonResult::new(),
                )
            {
                return false;
            }
        }
    }

    let Some(container_return_type) = container_signature.get_return_type() else {
        return true;
    };

    if container_return_type.is_void()
        || container_return_type.is_vanilla_mixed()
        || container_return_type.is_templated_as_vanilla_mixed()
    {
        return true;
    }

    let Some(input_return_type) = input_signature.get_return_type() else {
        atomic_comparison_result.type_coerced = Some(true);
        atomic_comparison_result.type_coerced_from_nested_mixed = Some(true);

        return false;
    };

    let input_return_type = if own_bounds.lower_bounds.is_empty() {
        Cow::Borrowed(input_return_type)
    } else {
        Cow::Owned(inferred_type_replacer::replace(input_return_type, &own_bounds, codebase))
    };

    let input_return_type =
        get_return_type_when_passed(codebase, &input_signature, container_params).map_or(input_return_type, Cow::Owned);

    (input_return_type.is_void() && container_return_type.accepts_null())
        || union_comparator::is_contained_by(
            codebase,
            &input_return_type,
            container_return_type,
            input_return_type.ignore_nullable_issues(),
            input_return_type.ignore_falsable_issues(),
            false,
            atomic_comparison_result,
        )
}

fn get_return_type_when_passed(
    codebase: &CodebaseMetadata,
    signature: &TCallableSignature,
    container_parameters: &[TCallableParameter],
) -> Option<TUnion> {
    let source = signature.get_source()?;
    let metadata = codebase.get_function_like(&source)?;
    if metadata.parameters.len() != signature.get_parameters().len()
        || !metadata
            .return_type_metadata
            .as_ref()
            .is_some_and(|metadata| contains_parameter_variable(&metadata.type_union))
    {
        return None;
    }

    let declared = get_parameter_dependent_signature_of_function_like_identifier(&source, codebase)?;
    let return_type = declared.get_return_type().filter(|return_type| !return_type.has_template_types())?;
    let mut return_type = bind_parameter_variables(return_type, &|name| {
        let index = metadata
            .parameters
            .iter()
            .position(|parameter| parameter.name.0 == name && !parameter.flags.is_variadic())?;

        match container_parameters.get(index).or(container_parameters.last().filter(|last| last.is_variadic())) {
            Some(passed) => passed.get_type_signature().filter(|_| !passed.is_variadic() && !passed.has_default()),
            None => metadata.parameters[index].default_type.as_ref().map(|default_type| &default_type.type_union),
        }
    });

    expand_union(codebase, &mut return_type, &TypeExpansionOptions::default());

    Some(return_type)
}

fn bind_parameter_variables<'types>(union: &TUnion, get_type: &impl Fn(Word) -> Option<&'types TUnion>) -> TUnion {
    let mut types = Vec::with_capacity(union.types.len());
    for atomic in union.types.iter() {
        match atomic {
            TAtomic::Variable(name) => match get_type(*name) {
                Some(passed) => types.extend(passed.types.iter().cloned()),
                None => types.push(atomic.clone()),
            },
            TAtomic::Conditional(conditional) => {
                let [subject, target, then, otherwise] =
                    [&conditional.subject, &conditional.target, &conditional.then, &conditional.otherwise]
                        .map(|part| Arc::new(bind_parameter_variables(part, get_type)));

                types.push(TAtomic::Conditional(TConditional::new(
                    subject,
                    target,
                    then,
                    otherwise,
                    conditional.negated,
                )));
            }
            atomic => types.push(atomic.clone()),
        }
    }

    union.clone_with_types(types)
}

fn bind_own_templates(
    codebase: &CodebaseMetadata,
    signature: &TCallableSignature,
    container_parameters: &[TCallableParameter],
) -> Option<TCallableSignature> {
    let metadata = codebase.get_function_like(&signature.get_source()?)?;
    if metadata.template_types.is_empty() {
        return None;
    }

    let parameter_types: Vec<_> =
        signature.get_parameters().iter().map(TCallableParameter::get_type_signature).collect();
    let passed_types: Vec<_> = container_parameters
        .iter()
        .map(|parameter| parameter.get_type_signature().filter(|passed| !passed.has_template_types()))
        .collect();
    let may_pass_more = container_parameters.last().is_some_and(TCallableParameter::is_variadic);

    let (mut bounds, _) = get_own_template_bounds(codebase, metadata, &parameter_types, &passed_types, may_pass_more);
    for (name, template) in &metadata.template_types {
        if !bounds.has_lower_bound(*name, &template.defining_entity) {
            bounds.add_lower_bound(*name, template.defining_entity, template.constraint.clone());
        }
    }

    let mut bound_signature = signature.clone();
    for parameter in bound_signature.get_parameters_mut() {
        if let Some(parameter_type) = parameter.get_type_signature_mut() {
            *parameter_type = inferred_type_replacer::replace(parameter_type, &bounds, codebase);
        }
    }

    if let Some(return_type) = bound_signature.get_return_type_mut() {
        *return_type = inferred_type_replacer::replace(return_type, &bounds, codebase);
    }

    Some(bound_signature)
}

#[must_use]
pub fn get_own_template_bounds(
    codebase: &CodebaseMetadata,
    metadata: &FunctionLikeMetadata,
    parameter_types: &[Option<&TUnion>],
    passed_types: &[Option<&TUnion>],
    may_pass_more: bool,
) -> (TemplateResult, bool) {
    let templates = &metadata.template_types;
    let mut bounds = TemplateResult::default();
    let mut is_exact = true;

    let is_variadic = metadata.parameters.last().is_some_and(|parameter| parameter.flags.is_variadic());
    let rest = parameter_types.last().filter(|_| is_variadic).into_iter().cycle();
    for (parameter_type, passed_type) in parameter_types.iter().chain(rest).zip(passed_types) {
        if let (Some(parameter_type), Some(passed_type)) = (parameter_type, passed_type) {
            is_exact &= bind_own_templates_in(codebase, templates, parameter_type, passed_type, &mut bounds);
        }
    }

    if !may_pass_more {
        for (parameter_type, parameter) in parameter_types.iter().zip(&metadata.parameters).skip(passed_types.len()) {
            if let (Some(parameter_type), Some(default_type)) = (parameter_type, parameter.default_type.as_ref()) {
                is_exact &=
                    bind_own_templates_in(codebase, templates, parameter_type, &default_type.type_union, &mut bounds);
            }
        }
    }

    (bounds, is_exact)
}

fn bind_own_templates_in(
    codebase: &CodebaseMetadata,
    templates: &TemplateTypes,
    parameter_type: &TUnion,
    container_type: &TUnion,
    bounds: &mut TemplateResult,
) -> bool {
    if !parameter_type.has_template_types() || container_type.is_never() {
        return true;
    }

    let mut parts = parameter_type.types.iter().filter(|atomic| !atomic.is_null());
    let (Some(part), None) = (parts.next(), parts.next()) else {
        return container_type.types.iter().fold(true, |is_exact, container_atomic| {
            let accepts_kind = |part: &&TAtomic| match (part, container_atomic) {
                (TAtomic::Array(_), TAtomic::Array(_))
                | (TAtomic::Iterable(_), TAtomic::Array(_) | TAtomic::Iterable(_)) => true,
                (TAtomic::Object(TObject::Named(part)), TAtomic::Object(TObject::Named(container))) => {
                    part.name.as_bytes().eq_ignore_ascii_case(container.name.as_bytes())
                }
                _ => container_atomic.is_null() && part.is_null(),
            };

            let parts = || parameter_type.types.iter();
            let part = parts().find(accepts_kind).or_else(|| parts().find(|part| part.is_generic_parameter()));

            part.is_some_and(|part| {
                let (part, atomic) = (TUnion::from_atomic(part.clone()), TUnion::from_atomic(container_atomic.clone()));

                bind_own_templates_in(codebase, templates, &part, &atomic, bounds)
            }) && is_exact
        });
    };

    let mut bind = |parameter_part: &TUnion, container_part: &TUnion| {
        bind_own_templates_in(codebase, templates, parameter_part, container_part, bounds)
    };

    match part {
        TAtomic::GenericParameter(generic) => {
            let Some(template) = templates
                .get(&generic.parameter_name)
                .filter(|template| template.defining_entity == generic.defining_entity)
            else {
                return true;
            };

            let bound =
                if parameter_type.has_null() { container_type.to_non_nullable() } else { container_type.clone() };
            let fits = union_comparator::is_contained(codebase, &bound, &template.constraint);
            if fits {
                bounds.add_lower_bound(generic.parameter_name, generic.defining_entity, bound);
            }

            fits
        }
        TAtomic::Array(array) => container_type.types.iter().fold(true, |is_exact, container_atomic| {
            let (Some(key_type), Some(value_type), TAtomic::Array(container_array)) =
                (array.get_key_type(), array.get_value_type(), container_atomic)
            else {
                return false;
            };

            let (container_key, container_value) = get_array_parameters(container_array, codebase);

            bind(&key_type, &container_key) & bind(&value_type, &container_value) & !array.has_known_items() & is_exact
        }),
        TAtomic::Iterable(iterable) => container_type.types.iter().fold(true, |is_exact, container_atomic| {
            let (container_key, container_value) = match container_atomic {
                TAtomic::Array(container_array) => get_array_parameters(container_array, codebase),
                TAtomic::Iterable(container) => (container.get_key_type().clone(), container.get_value_type().clone()),
                _ => return false,
            };

            bind(iterable.get_key_type(), &container_key) & bind(iterable.get_value_type(), &container_value) & is_exact
        }),
        TAtomic::Object(TObject::Named(named)) => {
            container_type.types.iter().fold(true, |is_exact, container_atomic| match container_atomic {
                TAtomic::Object(TObject::Named(container))
                    if container.name.as_bytes().eq_ignore_ascii_case(named.name.as_bytes())
                        && let (Some(parts), Some(container_parts)) =
                            (named.get_type_parameters(), container.get_type_parameters()) =>
                {
                    parts
                        .iter()
                        .zip(container_parts)
                        .fold(is_exact, |is_exact, (part, container_part)| bind(part, container_part) & is_exact)
                }
                _ => false,
            })
        }
        _ => false,
    }
}
