use std::borrow::Cow;

use mago_word::Word;

use crate::metadata::CodebaseMetadata;
use crate::misc::GenericParent;
use crate::ttype::TType;
use crate::ttype::TypeRef;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::named::TNamedObject;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::union_comparator;
use crate::ttype::get_specialized_template_type;
use crate::ttype::template::variance::Variance;
use crate::ttype::union::TUnion;

pub(crate) fn is_contained_by(
    codebase: &CodebaseMetadata,
    input_type_part: &TAtomic,
    container_type_part: &TAtomic,
    inside_assertion: bool,
    atomic_comparison_result: &mut ComparisonResult,
) -> bool {
    let TAtomic::Object(TObject::Named(container_object)) = container_type_part else {
        return false;
    };

    let (input_name, input_type_parameters): (Word, Option<&[TUnion]>) = match input_type_part {
        TAtomic::Object(TObject::Named(obj)) => (obj.name, obj.get_type_parameters()),
        TAtomic::Object(TObject::Enum(e)) => (e.name, None),
        _ => return false,
    };

    let Some(container_metadata) = codebase.get_class_like_by_name(container_object.name) else {
        return false;
    };

    let Some(input_metadata) = codebase.get_class_like_by_name(input_name) else {
        return false;
    };

    if !codebase.is_instance_of(input_name.as_bytes(), container_object.name.as_bytes()) {
        return false;
    }

    let Some(container_type_parameters) = container_object.get_type_parameters() else {
        return true;
    };

    let input_is_container_class = input_metadata.name == container_metadata.name;

    let mut all_parameters_match = true;
    for (parameter_offset, container_type_parameter) in container_type_parameters.iter().enumerate() {
        let Some((template_name, template)) = container_metadata.template_types.get_index(parameter_offset) else {
            continue;
        };

        let Some(mut specialized_template_type) = get_specialized_template_type(
            codebase,
            *template_name,
            container_metadata.name,
            input_metadata,
            input_type_parameters,
        ) else {
            return false;
        };

        // When the input has no explicit type parameters, the specialized type is only the
        // template's upper bound, not an explicit invariant argument; unless a subclass binds
        // the template itself (`@extends Box<string>`).
        let bound_by_extends = !input_is_container_class
            && input_metadata
                .template_extended_parameters
                .get(&container_metadata.name)
                .and_then(|arguments| arguments.get(template_name))
                .is_some_and(|argument| !argument.has_template_types());

        if input_type_parameters.is_none() && !bound_by_extends {
            specialized_template_type.set_from_unspecified_template(true);
        }

        let bound = &template.constraint;
        let fits_bound = |input: &TUnion, container: &TUnion| {
            union_comparator::is_contained_by(
                codebase,
                input,
                container,
                false,
                false,
                false,
                &mut ComparisonResult::new(),
            )
        };
        let container_type_parameter = if !bound.is_mixed()
            && !bound.has_template_types()
            && !container_type_parameter.from_template_fallback()
            && !fits_bound(container_type_parameter, bound)
            && fits_bound(bound, container_type_parameter)
            && fits_bound(&specialized_template_type, bound)
        {
            bound
        } else {
            container_type_parameter
        };

        let mut parameter_comparison_result = ComparisonResult::new();

        let declared_variance =
            container_metadata.template_variance.get(parameter_offset).copied().unwrap_or(Variance::Invariant);

        let variance = container_object
            .get_variance(parameter_offset)
            .filter(|call_site_variance| !call_site_variance.is_invariant())
            .unwrap_or(declared_variance);

        if variance.is_bivariant() {
            continue;
        }

        if matches!(variance, Variance::Contravariant) {
            let input_is_star = matches!(input_type_part, TAtomic::Object(TObject::Named(input_object))
                if input_object.get_variance(parameter_offset).is_some_and(|variance| variance.is_bivariant()));

            let fits = if container_type_parameter.from_template_fallback() {
                true
            } else if input_is_star {
                // A `*` accepts one unknown type, which only surely takes `never`.
                parameter_comparison_result.type_coerced = Some(true);
                container_type_parameter.is_never()
            } else if input_type_parameters.is_none()
                && !input_is_container_class
                && let Some(fits) = raw_input_fits_contravariant_parameter(
                    codebase,
                    input_metadata.name,
                    &specialized_template_type,
                    container_type_parameter,
                )
            {
                fits
            } else {
                union_comparator::is_contained_by(
                    codebase,
                    container_type_parameter,
                    &specialized_template_type,
                    false,
                    container_type_parameter.ignore_falsable_issues(),
                    inside_assertion,
                    &mut parameter_comparison_result,
                )
            };

            if !fits {
                update_failed_result_from_nested(atomic_comparison_result, &parameter_comparison_result);

                if !parameter_comparison_result.type_coerced_from_as_mixed.unwrap_or(false) {
                    all_parameters_match = false;
                }
            }

            continue;
        }

        if variance.is_covariant()
            && input_is_container_class
            && matches!(input_type_part, TAtomic::Object(TObject::Named(input_object))
                if input_object.get_variance(parameter_offset).is_some_and(|variance| variance.is_bivariant()))
        {
            specialized_template_type = template.constraint.clone();
        }

        let forward_inside_assertion = inside_assertion && !specialized_template_type.has_template_types();
        let forward_ok = union_comparator::is_contained_by(
            codebase,
            &specialized_template_type,
            container_type_parameter,
            false,
            specialized_template_type.ignore_falsable_issues(),
            forward_inside_assertion,
            &mut parameter_comparison_result,
        );

        if !forward_ok {
            update_failed_result_from_nested(atomic_comparison_result, &parameter_comparison_result);

            // The `type_coerced_from_as_mixed` escape hatch lets a `mixed`
            // input slip past a more specific container with a coercion
            // warning. That's appropriate for variance-driven contexts
            // (assignments, parameter passing) but not for invariant
            // generics, where strict equality is the whole point.
            let allow_mixed_coercion = !matches!(variance, Variance::Invariant)
                && parameter_comparison_result.type_coerced_from_as_mixed.unwrap_or(false);

            if !allow_mixed_coercion {
                all_parameters_match = false;
            }

            continue;
        }

        if matches!(variance, Variance::Invariant)
            && (!inside_assertion || !container_type_parameter.has_template_types())
            && !specialized_template_type.from_template_fallback()
            && !container_type_parameter.from_template_fallback()
        {
            let mut reverse_result = ComparisonResult::new();
            let reverse_container =
                if specialized_template_type.types.iter().any(
                    |atomic| matches!(atomic, TAtomic::Object(TObject::Named(named_object)) if named_object.is_this),
                ) {
                    let mut reverse_container = specialized_template_type.clone();
                    for atomic in reverse_container.types.to_mut() {
                        if let TAtomic::Object(TObject::Named(named_object)) = atomic {
                            named_object.is_this = false;
                        }
                    }

                    Cow::Owned(reverse_container)
                } else {
                    Cow::Borrowed(&specialized_template_type)
                };

            let reverse_ok = union_comparator::is_contained_by(
                codebase,
                container_type_parameter,
                &reverse_container,
                false,
                container_type_parameter.ignore_falsable_issues(),
                inside_assertion,
                &mut reverse_result,
            );

            if !reverse_ok {
                update_failed_result_from_nested(atomic_comparison_result, &reverse_result);

                // Same rationale as the forward branch above: invariance
                // means equality both ways, and a `type_coerced_from_as_mixed`
                // signal indicates we needed a non-equal coercion to get
                // here, which is incompatible with an invariant parameter.
                all_parameters_match = false;
            }
        }

        if all_parameters_match
            && input_is_container_class
            && !specialized_template_type.has_template()
            && !container_type_parameter.has_template()
            && (specialized_template_type.is_never()
                || specialized_template_type.is_literal_of(container_type_parameter))
        {
            widen_input_param(atomic_comparison_result, input_type_part, parameter_offset, container_type_parameter);
        }
    }

    all_parameters_match
}

/// Whether a raw input (`Impl`, no type arguments) fits a contravariant parameter when its own
/// argument names the input class's unbound templates (`@implements Sink<T|int>`): it does when
/// the container's argument fits the arms that name none of them (`int`), as those arms are part
/// of the argument whatever the templates are. A bare template whose bound takes the container's
/// argument is the usual leniency for raw types. `None` when the argument names none of them.
fn raw_input_fits_contravariant_parameter(
    codebase: &CodebaseMetadata,
    input_class: Word,
    input_parameter: &TUnion,
    container_parameter: &TUnion,
) -> Option<bool> {
    let own_entity = GenericParent::ClassLike(input_class);
    let is_own_template = |atomic: &TAtomic| matches!(atomic, TAtomic::GenericParameter(parameter) if parameter.defining_entity == own_entity);
    let names_own_template = |atomic: &TAtomic| {
        is_own_template(atomic)
            || atomic
                .get_all_child_nodes()
                .into_iter()
                .any(|node| matches!(node, TypeRef::Atomic(atomic) if is_own_template(atomic)))
    };

    if !input_parameter.types.iter().any(names_own_template) {
        return None;
    }

    let fixed_arms: Vec<TAtomic> =
        input_parameter.types.iter().filter(|atomic| !names_own_template(atomic)).cloned().collect();
    if !fixed_arms.is_empty()
        && union_comparator::is_contained_by(
            codebase,
            container_parameter,
            &TUnion::from_vec(fixed_arms),
            false,
            false,
            false,
            &mut ComparisonResult::new(),
        )
    {
        return Some(true);
    }

    Some(input_parameter.types.iter().any(|atomic| match atomic {
        TAtomic::GenericParameter(parameter) if parameter.defining_entity == own_entity => {
            union_comparator::is_contained_by(
                codebase,
                container_parameter,
                &parameter.constraint,
                false,
                false,
                false,
                &mut ComparisonResult::new(),
            )
        }
        _ => false,
    }))
}

fn widen_input_param(
    atomic_comparison_result: &mut ComparisonResult,
    input_type_part: &TAtomic,
    parameter_offset: usize,
    container_type_parameter: &TUnion,
) {
    if atomic_comparison_result.replacement_atomic_type.is_none() {
        atomic_comparison_result.replacement_atomic_type = Some(input_type_part.clone());
    }

    let Some(TAtomic::Object(TObject::Named(TNamedObject { type_parameters: Some(type_parameters), .. }))) =
        atomic_comparison_result.replacement_atomic_type.as_mut()
    else {
        return;
    };

    if let Some(slot) = type_parameters.get_mut(parameter_offset) {
        *slot = container_type_parameter.clone();
    }
}

pub(crate) fn update_failed_result_from_nested(
    atomic_comparison_result: &mut ComparisonResult,
    param_comparison_result: &ComparisonResult,
) {
    fn merge(destination: &mut Option<bool>, source: Option<bool>) {
        *destination = Some(destination.unwrap_or(source.unwrap_or(false)));
    }

    merge(&mut atomic_comparison_result.type_coerced, param_comparison_result.type_coerced);
    merge(
        &mut atomic_comparison_result.type_coerced_from_nested_mixed,
        param_comparison_result.type_coerced_from_nested_mixed,
    );
    merge(&mut atomic_comparison_result.type_coerced_from_as_mixed, param_comparison_result.type_coerced_from_as_mixed);
}
