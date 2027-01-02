use std::sync::Arc;

use foldhash::HashMap;
use foldhash::HashSet;

use mago_word::Word;

use crate::metadata::CodebaseMetadata;
use crate::misc::GenericParent;
use crate::ttype::TType;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::callable::TCallable;
use crate::ttype::atomic::derived::TDerived;
use crate::ttype::atomic::generic::TGenericParameter;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::named::TNamedObject;
use crate::ttype::atomic::reference::TReference;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeString;
use crate::ttype::combiner;
use crate::ttype::get_mixed;
use crate::ttype::get_never;
use crate::ttype::integer_string_keys_as_int;
use crate::ttype::intersect_union_types;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::bounds::get_most_specific_type_from_bounds;
use crate::ttype::template::bounds::get_root_template_type;
use crate::ttype::template::variance::Variance;
use crate::ttype::union::TUnion;
use crate::ttype::wrap_atomic;

#[must_use]
pub fn replace(union: &TUnion, template_result: &TemplateResult, codebase: &CodebaseMetadata) -> TUnion {
    replace_with_polarity(union, template_result, codebase, Variance::Covariant)
}

fn projected_bound(
    parameter_name: Word,
    constraint: &TUnion,
    template_result: &TemplateResult,
    codebase: &CodebaseMetadata,
    polarity: Variance,
) -> TUnion {
    if constraint.is_mixed() {
        return get_mixed();
    }

    let mut without_projection = template_result.clone();
    without_projection.projections.remove(&parameter_name);

    replace_with_polarity(constraint, &without_projection, codebase, polarity)
}

#[must_use]
pub fn replace_with_polarity(
    union: &TUnion,
    template_result: &TemplateResult,
    codebase: &CodebaseMetadata,
    polarity: Variance,
) -> TUnion {
    if let [
        TAtomic::GenericParameter(TGenericParameter {
            parameter_name,
            defining_entity,
            constraint,
            intersection_types,
        }),
    ] = union.types.as_ref()
    {
        if let Some(projection) = template_result.projections.get(parameter_name).copied() {
            match projection.project(polarity) {
                Some(true) => {}
                Some(false) => {
                    let bound = projected_bound(*parameter_name, constraint, template_result, codebase, polarity);
                    return union.clone_with_types(bound.types.into_owned());
                }
                None => return union.clone_with_types(get_never().types.into_owned()),
            }
        }

        return replace_template_parameter(
            *parameter_name,
            defining_entity,
            codebase,
            constraint,
            intersection_types.as_ref(),
            template_result,
            polarity,
        )
        .map_or_else(
            || union.clone(),
            |replacement| {
                let ignore_nullable_issues = replacement.ignore_nullable_issues();
                let ignore_falsable_issues = replacement.ignore_falsable_issues();
                let mut replaced = union.clone_with_types(replacement.types.into_owned());
                if ignore_nullable_issues {
                    replaced.set_ignore_nullable_issues(true);
                }
                if ignore_falsable_issues {
                    replaced.set_ignore_falsable_issues(true);
                }
                replaced
            },
        );
    }

    let mut new_types = Vec::with_capacity(union.types.len());

    for atomic_type in union.types.as_ref() {
        if let TAtomic::Object(TObject::Named(named)) = atomic_type
            && let Some(distributed) = distribute_intersections(named, template_result, codebase, polarity)
        {
            new_types.extend(distributed);
            continue;
        }

        let mut atomic_type = atomic_type.clone();
        atomic_type = replace_atomic(atomic_type, template_result, codebase, polarity);

        match &atomic_type {
            TAtomic::GenericParameter(TGenericParameter {
                parameter_name,
                defining_entity,
                constraint,
                intersection_types,
            }) => {
                if let Some(projection) = template_result.projections.get(parameter_name).copied() {
                    match projection.project(polarity) {
                        Some(true) => {}
                        Some(false) => {
                            let bound =
                                projected_bound(*parameter_name, constraint, template_result, codebase, polarity);
                            new_types.extend(bound.types.into_owned());
                            continue;
                        }
                        None => {
                            new_types.extend(get_never().types.into_owned());
                            continue;
                        }
                    }
                }

                let template_type = replace_template_parameter(
                    *parameter_name,
                    defining_entity,
                    codebase,
                    constraint,
                    intersection_types.as_ref(),
                    template_result,
                    polarity,
                );

                if let Some(template_type) = template_type {
                    new_types.extend(template_type.types.into_owned());
                } else {
                    new_types.push(atomic_type);
                }
            }
            TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Generic {
                kind,
                parameter_name,
                defining_entity,
                ..
            })) => {
                if let Some(bounds) =
                    template_result.lower_bounds.get(parameter_name).unwrap_or(&HashMap::default()).get(defining_entity)
                {
                    let template_type = get_most_specific_type_from_bounds(bounds, codebase);

                    let mut class_template_types = Vec::new();
                    for template_type_part in template_type.types.as_ref() {
                        if template_type_part.is_mixed() || matches!(template_type_part, TAtomic::Object(TObject::Any))
                        {
                            class_template_types
                                .push(TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Any { kind: *kind })));
                        } else if matches!(
                            template_type_part,
                            TAtomic::Object(TObject::Named(_)) | TAtomic::Reference(TReference::Symbol { .. })
                        ) {
                            class_template_types.push(TAtomic::Scalar(TScalar::ClassLikeString(
                                TClassLikeString::OfType {
                                    kind: *kind,
                                    constraint: Arc::new(template_type_part.clone()),
                                },
                            )));
                        } else if let TAtomic::Object(TObject::Enum(enum_object)) = template_type_part {
                            class_template_types.push(TAtomic::Scalar(TScalar::ClassLikeString(
                                TClassLikeString::OfType {
                                    kind: *kind,
                                    constraint: Arc::new(TAtomic::Object(TObject::new_enum(enum_object.name))),
                                },
                            )));
                        } else if let TAtomic::GenericParameter(TGenericParameter {
                            constraint,
                            parameter_name,
                            defining_entity,
                            ..
                        }) = template_type_part
                        {
                            let first_atomic_type = constraint.get_single();

                            class_template_types.push(TAtomic::Scalar(TScalar::ClassLikeString(
                                TClassLikeString::Generic {
                                    kind: *kind,
                                    parameter_name: *parameter_name,
                                    constraint: Arc::new(first_atomic_type.clone()),
                                    defining_entity: *defining_entity,
                                },
                            )));
                        }
                    }

                    if !class_template_types.is_empty() {
                        new_types.extend(class_template_types);
                    } else {
                        new_types.push(atomic_type);
                    }
                } else {
                    new_types.push(atomic_type);
                }
            }
            _ => {
                new_types.push(atomic_type);
            }
        }
    }

    if new_types.is_empty() {
        return get_never();
    }

    union.clone_with_types(combiner::combine_preserving_array_shapes(
        new_types,
        codebase,
        combiner::CombinerOptions::default(),
    ))
}

fn replace_template_parameter(
    parameter_name: Word,
    defining_entity: &GenericParent,
    codebase: &CodebaseMetadata,
    constraint: &TUnion,
    intersection_types: Option<&Vec<TAtomic>>,
    template_result: &TemplateResult,
    polarity: Variance,
) -> Option<TUnion> {
    let inferred_lower_bounds = &template_result.lower_bounds;
    let mut template_type = None;
    let traversed_type =
        get_root_template_type(inferred_lower_bounds, parameter_name, defining_entity, HashSet::default(), codebase);

    if let Some(traversed_type) = traversed_type {
        let mut template_type_inner = if !constraint.is_mixed()
            && (traversed_type.is_mixed() || (polarity == Variance::Contravariant && traversed_type.is_placeholder()))
        {
            if constraint.is_array_key() {
                wrap_atomic(TAtomic::Scalar(TScalar::ArrayKey))
            } else if constraint.has_template_types() {
                replace(constraint, template_result, codebase)
            } else {
                constraint.clone()
            }
        } else {
            traversed_type
        };

        if let Some(intersection_types) = intersection_types {
            if template_type_inner.types.iter().any(TType::can_be_intersected) {
                for part in intersection_types {
                    let replaced_part = match part {
                        TAtomic::GenericParameter(_) => replace(&wrap_atomic(part.clone()), template_result, codebase),
                        _ => wrap_atomic(replace_atomic(part.clone(), template_result, codebase, Variance::Covariant)),
                    };

                    // Distribute a union part over its members, so `T&(A|B)` becomes `(T&A)|(T&B)`.
                    let mut distributed_types = Vec::with_capacity(template_type_inner.types.len());
                    for atomic_template_type in template_type_inner.types.iter() {
                        if !atomic_template_type.can_be_intersected() {
                            distributed_types.push(atomic_template_type.clone());
                            continue;
                        }

                        for part_member in replaced_part.types.iter() {
                            let mut intersected_type = atomic_template_type.clone();
                            intersected_type.add_intersection_type(part_member.clone());
                            distributed_types.push(intersected_type);
                        }
                    }

                    template_type_inner = template_type_inner.clone_with_types(distributed_types);
                }
            } else {
                for part in intersection_types {
                    let part_type = replace(&wrap_atomic(part.clone()), template_result, codebase);
                    template_type_inner = intersect_union_types(&template_type_inner, &part_type, codebase)
                        .unwrap_or_else(|| if part_type.is_objecty() { part_type } else { get_never() });
                }
            }
        }

        template_type = Some(template_type_inner);
    } else {
        for lower_bounds_by_source in inferred_lower_bounds.values() {
            for defining_entity in lower_bounds_by_source.keys() {
                if let GenericParent::ClassLike(classlike_name) = defining_entity
                    && let Some(metadata) = codebase.get_class_like(classlike_name.as_bytes())
                    && let Some(extended_parameter_map) = metadata.template_extended_parameters.get(&metadata.name)
                    && let Some(param) = extended_parameter_map.get(&parameter_name)
                    && let TAtomic::GenericParameter(TGenericParameter { parameter_name, .. }) = param.get_single()
                    && let Some(bounds_map) = inferred_lower_bounds.get(parameter_name)
                    && let Some(bounds) = bounds_map.get(defining_entity)
                {
                    template_type = Some(get_most_specific_type_from_bounds(bounds, codebase));
                }
            }
        }
    }

    // A template that nothing bound leaves only the types it is intersected with: `T&Countable` is `Countable`.
    if template_type.is_none()
        && constraint.is_mixed()
        && let Some([first, rest @ ..]) = intersection_types.map(Vec::as_slice)
        && !intersection_types.is_some_and(|types| types.iter().any(TAtomic::is_generic_parameter))
    {
        let mut intersected = first.clone();
        for part in rest {
            intersected.add_intersection_type(part.clone());
        }

        template_type = Some(wrap_atomic(intersected));
    }

    template_type
}

/// The most intersections a union in an intersection distributes into: `Foo&T` with `T` as `A|B` is `Foo&A|Foo&B`.
const MAXIMUM_DISTRIBUTED_INTERSECTIONS: usize = 16;

/// Distributes an intersection over a member a template replaces with several types, or `None` when none does.
fn distribute_intersections(
    named: &TNamedObject,
    template_result: &TemplateResult,
    codebase: &CodebaseMetadata,
    polarity: Variance,
) -> Option<Vec<TAtomic>> {
    let intersection_types = named.intersection_types.as_deref()?;
    let replaced_members: Vec<Vec<TAtomic>> = intersection_types
        .iter()
        .map(|member| {
            replace_with_polarity(&TUnion::from_atomic(member.clone()), template_result, codebase, polarity)
                .types
                .into_owned()
        })
        .collect();

    if replaced_members.iter().all(|alternatives| alternatives.len() <= 1)
        || replaced_members.iter().map(Vec::len).product::<usize>() > MAXIMUM_DISTRIBUTED_INTERSECTIONS
    {
        return None;
    }

    let mut base = named.clone();
    base.intersection_types = None;
    let base = replace_atomic(TAtomic::Object(TObject::Named(base)), template_result, codebase, polarity);

    let mut results = vec![base];
    for alternatives in replaced_members {
        results = results
            .iter()
            .flat_map(|partial| {
                alternatives.iter().map(move |alternative| {
                    let mut partial = partial.clone();
                    if let TAtomic::Object(TObject::Named(partial_named)) = &mut partial {
                        partial_named.add_intersection_type(alternative.clone());
                    }

                    partial
                })
            })
            .collect();
    }

    Some(results)
}

fn replace_intersection_members(
    members: &[TAtomic],
    template_result: &TemplateResult,
    codebase: &CodebaseMetadata,
    polarity: Variance,
) -> Vec<TAtomic> {
    members
        .iter()
        .flat_map(|member| {
            replace_with_polarity(&TUnion::from_atomic(member.clone()), template_result, codebase, polarity)
                .types
                .into_owned()
        })
        .filter(|member| !matches!(member, TAtomic::Mixed(_) | TAtomic::Object(TObject::Any)))
        .collect()
}

fn replace_atomic(
    mut atomic: TAtomic,
    template_result: &TemplateResult,
    codebase: &CodebaseMetadata,
    polarity: Variance,
) -> TAtomic {
    match &mut atomic {
        TAtomic::Conditional(conditional) => {
            *Arc::make_mut(&mut conditional.subject) =
                replace_with_polarity(&conditional.subject, template_result, codebase, polarity);
            *Arc::make_mut(&mut conditional.target) =
                replace_with_polarity(&conditional.target, template_result, codebase, polarity);
            *Arc::make_mut(&mut conditional.then) =
                replace_with_polarity(&conditional.then, template_result, codebase, polarity);
            *Arc::make_mut(&mut conditional.otherwise) =
                replace_with_polarity(&conditional.otherwise, template_result, codebase, polarity);
        }
        TAtomic::Array(array_type) => match array_type {
            TArray::List(list_data) => {
                *Arc::make_mut(&mut list_data.element_type) =
                    replace_with_polarity(&list_data.element_type, template_result, codebase, polarity);

                if let Some(known_elements) = list_data.known_elements.as_mut().map(Arc::make_mut) {
                    for (_, element_type) in known_elements.values_mut() {
                        *element_type = replace_with_polarity(element_type, template_result, codebase, polarity);
                    }
                }
            }
            TArray::Keyed(keyed_data) => {
                if !keyed_data.replace_outer_templates(template_result, codebase, polarity)
                    && let Some((key_parameter, value_parameter)) = &mut keyed_data.parameters
                {
                    let key = replace_with_polarity(key_parameter, template_result, codebase, polarity);
                    *Arc::make_mut(key_parameter) = integer_string_keys_as_int(&key).unwrap_or(key);
                    *Arc::make_mut(value_parameter) =
                        replace_with_polarity(value_parameter, template_result, codebase, polarity);
                }

                if let Some(known_items) = keyed_data.known_items.as_mut().map(Arc::make_mut) {
                    for (_, item_type) in known_items.values_mut() {
                        *item_type = replace_with_polarity(item_type, template_result, codebase, polarity);
                    }
                }
            }
        },
        TAtomic::Iterable(iterable) => {
            let key_type = iterable.get_key_type_mut();
            *key_type = replace_with_polarity(key_type, template_result, codebase, polarity);

            let value_type = iterable.get_value_type_mut();
            *value_type = replace_with_polarity(value_type, template_result, codebase, polarity);

            if let Some(intersection_types) = iterable.get_intersection_types_mut() {
                *intersection_types =
                    replace_intersection_members(intersection_types, template_result, codebase, polarity);
            }
        }
        TAtomic::Reference(TReference::Symbol { parameters: Some(parameters), .. }) => {
            for parameter in parameters {
                *parameter = replace_with_polarity(parameter, template_result, codebase, polarity);
            }
        }
        TAtomic::Alias(alias) => {
            for parameter in alias.get_parameters_mut().into_iter().flatten() {
                *parameter = replace_with_polarity(parameter, template_result, codebase, polarity);
            }
        }
        TAtomic::Object(TObject::WithProperties(shape)) => {
            for (_, property_type) in shape.known_properties.values_mut() {
                *property_type = replace_with_polarity(property_type, template_result, codebase, polarity);
            }
        }
        TAtomic::Object(TObject::Named(named_object)) => {
            // An argument that is a projected template (`Box<T>` read through `Collection<*>`)
            // keeps the projection: `*` and `covariant` take no writes, `contravariant` no reads.
            let mut projected = vec![];
            let use_site_variances = named_object.variances.as_deref().cloned();
            if let Some(type_parameters) = named_object.get_type_parameters_mut() {
                for (offset, parameter) in type_parameters.iter_mut().enumerate() {
                    if let [TAtomic::GenericParameter(generic)] = parameter.types.as_ref()
                        && let Some(projection) = template_result.projections.get(&generic.parameter_name).copied()
                        && !projection.is_invariant()
                    {
                        projected
                            .push((offset, if projection.is_bivariant() { Variance::Covariant } else { projection }));
                    }

                    // A `contravariant` argument is written, not read: it turns the position around.
                    let parameter_polarity = if use_site_variances
                        .as_ref()
                        .and_then(|variances| variances.get(offset))
                        .is_some_and(|variance| matches!(variance, Variance::Contravariant))
                    {
                        polarity.flip()
                    } else {
                        polarity
                    };

                    *parameter = replace_with_polarity(parameter, template_result, codebase, parameter_polarity);
                }
            }

            if !projected.is_empty() {
                let length = named_object.get_type_parameters().map_or(0, <[TUnion]>::len);
                let mut variances =
                    named_object.variances.as_deref().cloned().unwrap_or_else(|| vec![Variance::Invariant; length]);
                for (offset, variance) in projected {
                    if let Some(slot) = variances.get_mut(offset)
                        && slot.is_invariant()
                    {
                        *slot = variance;
                    }
                }

                named_object.variances = Some(Box::new(variances));
            }

            if let Some(intersection_types) = named_object.get_intersection_types_mut() {
                *intersection_types =
                    replace_intersection_members(intersection_types, template_result, codebase, polarity);

                if intersection_types.is_empty() {
                    named_object.intersection_types = None;
                }
            }
        }
        TAtomic::Callable(TCallable::Signature(signature)) => {
            for parameter in signature.get_parameters_mut() {
                if let Some(t) = parameter.get_type_signature_mut() {
                    *t = replace_with_polarity(t, template_result, codebase, polarity.flip());
                }
                if let Some(t) = parameter.get_out_type_mut() {
                    *t = replace_with_polarity(t, template_result, codebase, polarity);
                }
                if let Some(t) = parameter.get_closure_this_type_mut() {
                    *t = replace_with_polarity(t, template_result, codebase, polarity.flip());
                }
            }

            if let Some(return_type) = signature.get_return_type_mut() {
                *return_type = replace_with_polarity(return_type, template_result, codebase, polarity);
            }

            for constraint in Arc::make_mut(&mut signature.constraints).iter_mut() {
                constraint.input_type =
                    Arc::new(replace_with_polarity(&constraint.input_type, template_result, codebase, polarity));
                constraint.parameter_type = Arc::new(replace_with_polarity(
                    &constraint.parameter_type,
                    template_result,
                    codebase,
                    polarity.flip(),
                ));
            }
        }
        TAtomic::Derived(derived) => match derived {
            TDerived::KeyOf(key_of) => {
                let replaced_target_type = replace(key_of.get_target_type(), template_result, codebase);

                *key_of.get_target_type_mut() = replaced_target_type;
            }
            TDerived::ValueOf(value_of) => {
                let replaced_target_type = replace(value_of.get_target_type(), template_result, codebase);

                *value_of.get_target_type_mut() = replaced_target_type;
            }
            TDerived::PropertiesOf(properties_of) => {
                let replaced_target_type = replace(properties_of.get_target_type(), template_result, codebase);

                *properties_of.get_target_type_mut() = replaced_target_type;
            }
            TDerived::IndexAccess(index_access) => {
                let replaced_target_type = replace(index_access.get_target_type(), template_result, codebase);
                *index_access.get_target_type_mut() = replaced_target_type;

                let replaced_index_type = replace(index_access.get_index_type(), template_result, codebase);
                *index_access.get_index_type_mut() = replaced_index_type;
            }
            TDerived::IntMask(int_mask) => {
                for value in int_mask.get_values_mut() {
                    *value = replace(value, template_result, codebase);
                }
            }
            TDerived::IntMaskOf(int_mask_of) => {
                let replaced_target_type = replace(int_mask_of.get_target_type(), template_result, codebase);
                *int_mask_of.get_target_type_mut() = replaced_target_type;
            }
            TDerived::New(new_type) => {
                let replaced_target_type = replace(new_type.get_target_type(), template_result, codebase);
                *new_type.get_target_type_mut() = replaced_target_type;
            }
            TDerived::TemplateType(template_type) => {
                let replaced_object = replace(template_type.get_object(), template_result, codebase);
                *template_type.get_object_mut() = replaced_object;

                let replaced_class_name = replace(template_type.get_class_name(), template_result, codebase);
                *template_type.get_class_name_mut() = replaced_class_name;

                let replaced_template_name = replace(template_type.get_template_name(), template_result, codebase);
                *template_type.get_template_name_mut() = replaced_template_name;
            }
            TDerived::Intersection(intersection) => {
                let replaced_base = replace(intersection.get_base_type(), template_result, codebase);
                *intersection.get_base_type_mut() = replaced_base;

                if let Some(intersection_types) = intersection.get_intersection_types_mut() {
                    for intersection_type in intersection_types {
                        *intersection_type =
                            replace_atomic(intersection_type.clone(), template_result, codebase, polarity);
                    }
                }
            }
        },
        TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. })) => {
            *Arc::make_mut(constraint) = replace_atomic((**constraint).clone(), template_result, codebase, polarity);
        }
        _ => (),
    }

    atomic
}
