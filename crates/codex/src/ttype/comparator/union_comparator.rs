use std::collections::BTreeMap;
use std::sync::Arc;

use mago_word::Word;

use crate::consts::MAX_ENUM_CASES_FOR_ANALYSIS;
use crate::metadata::CodebaseMetadata;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::array::keyed::TKeyedArray;
use crate::ttype::atomic::generic::TGenericParameter;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::combine_union_types;
use crate::ttype::combiner::CombinerOptions;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::atomic_comparator;
use crate::ttype::comparator::iterable_comparator;
use crate::ttype::get_false;
use crate::ttype::get_true;
use crate::ttype::template::TemplateBound;
use crate::ttype::union::TUnion;
use crate::ttype::wrap_atomic;

use super::integer_comparator;

/// Whether `input_type` is contained by `container_type`, without ignoring `null` or `false`
/// and outside of an assertion.
#[inline]
#[must_use]
pub fn is_contained(codebase: &CodebaseMetadata, input_type: &TUnion, container_type: &TUnion) -> bool {
    is_contained_by(codebase, input_type, container_type, false, false, false, &mut ComparisonResult::new())
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub fn is_contained_by(
    codebase: &CodebaseMetadata,
    input_type: &TUnion,
    container_type: &TUnion,
    ignore_null: bool,
    ignore_false: bool,
    inside_assertion: bool,
    union_comparison_result: &mut ComparisonResult,
) -> bool {
    if std::ptr::eq(input_type, container_type) || input_type == container_type {
        return true;
    }

    let container_has_template = container_type.has_template_or_static();
    let mut all_matched = true;

    let container_arrays = container_type.types.iter().filter(|atomic| atomic.is_array()).count();
    for input_type_part in input_type.types.as_ref() {
        if let TAtomic::Object(TObject::Enum(r#enum)) = input_type_part
            && r#enum.case.is_none()
            && let Some(cases) = get_enum_cases_named_by(codebase, r#enum.name, container_type)
        {
            all_matched &= is_contained_by(
                codebase,
                &cases,
                container_type,
                ignore_null,
                ignore_false,
                inside_assertion,
                union_comparison_result,
            );

            continue;
        }

        if let TAtomic::Alias(alias) = input_type_part
            && container_type.types.len() > 1
            && let Some(resolved) = alias.instantiate(codebase)
            && resolved.types.len() > 1
            && !atomic_comparator::alias_names_itself(codebase, input_type_part, alias, &mut Vec::new())
        {
            all_matched &= is_contained_by(
                codebase,
                &resolved,
                container_type,
                ignore_null,
                ignore_false,
                inside_assertion,
                union_comparison_result,
            );

            continue;
        }

        if container_arrays > 1
            && let Some(variants) = split_shape_variants(input_type_part)
            && variants.iter().all(|variant| {
                is_contained_by_atomic(
                    codebase,
                    &TUnion::from_atomic(variant.clone()),
                    variant,
                    container_type,
                    container_has_template,
                    ignore_null,
                    ignore_false,
                    inside_assertion,
                    &mut ComparisonResult::new(),
                )
            })
        {
            continue;
        }

        all_matched &= is_contained_by_atomic(
            codebase,
            input_type,
            input_type_part,
            container_type,
            container_has_template,
            ignore_null,
            ignore_false,
            inside_assertion,
            union_comparison_result,
        );
    }

    if all_matched
        && union_comparison_result.replacement_union_type.is_none()
        && input_type.is_literal_of(container_type)
    {
        union_comparison_result.replacement_union_type = Some(container_type.clone());
    }

    all_matched
}

/// Checks containment while treating omitted generic arguments in the
/// container as erased runtime wildcards.
///
/// This is intentionally narrower than normal generic containment. It is used where a
/// native, non-generic PHP type declaration is compared with a PHPDoc specialization.
pub fn is_contained_by_with_erased_template_arguments(
    codebase: &CodebaseMetadata,
    input_type: &TUnion,
    container_type: &TUnion,
    union_comparison_result: &mut ComparisonResult,
) -> bool {
    let mut direct_result = ComparisonResult::new();
    if is_contained_by(codebase, input_type, container_type, false, false, false, &mut direct_result) {
        *union_comparison_result = direct_result;
        return true;
    }

    let Some(relaxed_container) = replace_erased_template_arguments(input_type, container_type) else {
        *union_comparison_result = direct_result;
        return false;
    };

    is_contained_by(codebase, input_type, &relaxed_container, false, false, false, union_comparison_result)
}

fn replace_erased_template_arguments(input_type: &TUnion, container_type: &TUnion) -> Option<TUnion> {
    let mut relaxed = container_type.clone();
    let mut replaced = false;

    for container_atomic in relaxed.types.to_mut() {
        let TAtomic::Object(TObject::Named(container_object)) = container_atomic else {
            continue;
        };
        let Some(container_parameters) = container_object.type_parameters.as_mut() else {
            continue;
        };

        let Some(input_parameters) = input_type.types.iter().flat_map(atomic_with_its_bound).find_map(|input_atomic| {
            let TAtomic::Object(TObject::Named(input_object)) = input_atomic else {
                return None;
            };

            input_object
                .name
                .as_bytes()
                .eq_ignore_ascii_case(container_object.name.as_bytes())
                .then_some(input_object.type_parameters.as_deref())
                .flatten()
        }) else {
            continue;
        };

        for (container_parameter, input_parameter) in container_parameters.iter_mut().zip(input_parameters) {
            if container_parameter.from_template_fallback() {
                *container_parameter = input_parameter.clone();
                replaced = true;
            }
        }
    }

    replaced.then_some(relaxed)
}

fn atomic_with_its_bound(atomic: &TAtomic) -> impl Iterator<Item = &TAtomic> {
    let bound = match atomic {
        TAtomic::GenericParameter(parameter) => parameter.constraint.types.as_ref(),
        _ => &[],
    };

    std::iter::once(atomic).chain(bound)
}

#[inline]
pub fn is_return_type_contained_by(
    codebase: &CodebaseMetadata,
    input_type: &TUnion,
    container_type: &TUnion,
    ignore_false: bool,
    union_comparison_result: &mut ComparisonResult,
) -> bool {
    (input_type.is_void() && container_type.accepts_null())
        || is_contained_by(codebase, input_type, container_type, false, ignore_false, false, union_comparison_result)
}

/// Splits a sealed shape or list into the shapes it may be: each optional key present or absent,
/// and a small union of literals at a key one literal at a time. `None` when there is nothing to
/// split or the split grows past a few variants.
/// The cases of an enum, when the container names some of them one by one.
fn get_enum_cases_named_by(codebase: &CodebaseMetadata, enum_name: Word, container: &TUnion) -> Option<TUnion> {
    if !container.types.iter().any(|atomic| {
        matches!(atomic, TAtomic::Object(TObject::Enum(r#enum)) if r#enum.case.is_some() && r#enum.name.as_bytes().eq_ignore_ascii_case(enum_name.as_bytes()))
    }) {
        return None;
    }

    let metadata = codebase.get_enum(enum_name.as_bytes())?;
    if metadata.enum_cases.is_empty() || metadata.enum_cases.len() > MAX_ENUM_CASES_FOR_ANALYSIS {
        return None;
    }

    Some(TUnion::from_vec(
        metadata
            .enum_cases
            .keys()
            .map(|case| TAtomic::Object(TObject::new_enum_case(metadata.original_name, *case)))
            .collect(),
    ))
}

fn split_shape_variants(atomic: &TAtomic) -> Option<Vec<TAtomic>> {
    const MAXIMUM_VARIANTS: usize = 16;

    let is_literal = |atomic: &TAtomic| {
        atomic.get_literal_string_value().is_some()
            || atomic.get_literal_int_value().is_some()
            || atomic.is_true()
            || atomic.is_false()
            || atomic.is_null()
    };

    let split_values = |value: &TUnion| -> Vec<TUnion> {
        if value.types.len() > 1 && value.types.iter().all(is_literal) {
            value.types.iter().map(|atomic| TUnion::from_atomic(atomic.clone())).collect()
        } else if let [TAtomic::Scalar(TScalar::Bool(bool))] = value.types.as_ref()
            && bool.is_general()
        {
            vec![get_true(), get_false()]
        } else {
            vec![value.clone()]
        }
    };

    match atomic {
        TAtomic::Array(TArray::Keyed(keyed)) if keyed.parameters.is_none() => {
            let items = keyed.known_items.as_deref()?;
            let mut variants = vec![BTreeMap::new()];
            for (key, (optional, value)) in items {
                let values = split_values(value);

                let mut next = Vec::with_capacity(variants.len() * (values.len() + 1));
                for variant in &variants {
                    if *optional {
                        next.push(variant.clone());
                    }

                    for value in &values {
                        let mut variant = variant.clone();
                        variant.insert(*key, (false, value.clone()));
                        next.push(variant);
                    }
                }

                if next.len() > MAXIMUM_VARIANTS {
                    return None;
                }

                variants = next;
            }

            (variants.len() > 1).then(|| {
                variants
                    .into_iter()
                    .map(|items| {
                        TAtomic::Array(TArray::Keyed(TKeyedArray {
                            non_empty: !items.is_empty(),
                            known_items: (!items.is_empty()).then(|| items.into()),
                            parameters: None,
                            known_non_list: keyed.known_non_list,
                        }))
                    })
                    .collect()
            })
        }
        TAtomic::Array(TArray::List(list)) if list.element_type.is_never() => {
            let elements = list.known_elements.as_deref()?;
            let Some(first_optional) = elements.iter().find(|(_, (optional, _))| *optional).map(|(index, _)| *index)
            else {
                let mut variants = vec![BTreeMap::new()];
                for (index, (_, value)) in elements {
                    let values = split_values(value);
                    let mut next = Vec::with_capacity(variants.len() * values.len());
                    for variant in &variants {
                        for value in &values {
                            let mut variant = variant.clone();
                            variant.insert(*index, (false, value.clone()));
                            next.push(variant);
                        }
                    }

                    if next.len() > MAXIMUM_VARIANTS {
                        return None;
                    }

                    variants = next;
                }

                return (variants.len() > 1).then(|| {
                    variants
                        .into_iter()
                        .map(|elements| {
                            let mut variant = list.clone();
                            variant.known_elements = Some(elements.into());
                            TAtomic::Array(TArray::List(variant))
                        })
                        .collect()
                });
            };
            if elements.len() - first_optional + 1 > MAXIMUM_VARIANTS {
                return None;
            }

            Some(
                (first_optional..=elements.len())
                    .map(|length| {
                        let mut variant = list.clone();
                        variant.known_elements = Some(
                            elements
                                .iter()
                                .filter(|(index, _)| **index < length)
                                .map(|(index, (_, value))| (*index, (false, value.clone())))
                                .collect::<BTreeMap<_, _>>()
                                .into(),
                        );
                        variant.non_empty = length > 0;
                        variant.known_count = Some(length);

                        TAtomic::Array(TArray::List(variant))
                    })
                    .collect(),
            )
        }
        _ => None,
    }
}

#[inline]
#[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
fn is_contained_by_atomic(
    codebase: &CodebaseMetadata,
    input_type: &TUnion,
    input_type_part: &TAtomic,
    container_type: &TUnion,
    container_has_template: bool,
    ignore_null: bool,
    ignore_false: bool,
    inside_assertion: bool,
    union_comparison_result: &mut ComparisonResult,
) -> bool {
    match input_type_part {
        TAtomic::Null if ignore_null => return true,
        TAtomic::Scalar(TScalar::Bool(bool)) if bool.is_false() && ignore_false => return true,
        TAtomic::Variable(name) => {
            if container_type.is_single()
                && let TAtomic::Variable(container_name) = container_type.get_single()
                && container_name == name
            {
                return true;
            }

            union_comparison_result
                .type_variable_upper_bounds
                .push((*name, TemplateBound::new(container_type.clone(), 0, None)));

            return true;
        }
        TAtomic::GenericParameter(TGenericParameter { intersection_types: None, constraint, .. })
            if !container_has_template
                || !container_type.types.iter().any(|container_type_part| {
                    atomic_comparator::is_contained_by(
                        codebase,
                        input_type_part,
                        container_type_part,
                        inside_assertion,
                        &mut ComparisonResult::new(),
                    )
                }) =>
        {
            let mut all_matched = true;
            for constraint_type_part in constraint.types.as_ref() {
                all_matched &= is_contained_by_atomic(
                    codebase,
                    input_type,
                    constraint_type_part,
                    container_type,
                    container_has_template,
                    ignore_null,
                    ignore_false,
                    inside_assertion,
                    union_comparison_result,
                ) || (container_has_template
                    && matches!(constraint_type_part, TAtomic::Object(TObject::Enum(_)))
                    && is_contained_by(
                        codebase,
                        &TUnion::from_atomic(constraint_type_part.clone()),
                        container_type,
                        ignore_null,
                        ignore_false,
                        inside_assertion,
                        union_comparison_result,
                    ));
            }

            return all_matched;
        }
        _ => (),
    }

    let container_atomic_types = container_type.types.as_ref();
    let input_from_template_fallback = input_type.from_template_fallback();
    let mut type_match_found = false;
    let mut some_type_coerced = false;
    let mut some_type_coerced_from_nested_mixed = false;

    if let TAtomic::Scalar(TScalar::String(input_string)) = input_type_part
        && input_string.literal.is_none()
        && !input_string.is_non_empty
        && !input_string.is_truthy
        && container_atomic_types.iter().any(|atomic| atomic.get_literal_string_value().is_some_and(<[u8]>::is_empty))
        && container_atomic_types.iter().any(|atomic| {
            matches!(atomic, TAtomic::Scalar(TScalar::String(container_string))
                if container_string.literal.is_none()
                    && container_string.is_non_empty
                    && !container_string.is_truthy
                    && (!container_string.is_numeric || input_string.is_numeric)
                    && (!container_string.is_callable || input_string.is_callable)
                    && (container_string.is_decimal_int.is_none()
                        || container_string.is_decimal_int == input_string.is_decimal_int)
                    && (container_string.casing.is_unspecified() || container_string.casing == input_string.casing))
        })
    {
        return true;
    }

    if matches!(input_type_part, TAtomic::Scalar(TScalar::ArrayKey))
        && [TScalar::int(), TScalar::string()].into_iter().all(|scalar| {
            let part = TAtomic::Scalar(scalar);
            let fits = |container_atomic_type: &TAtomic| {
                atomic_comparator::is_contained_by(
                    codebase,
                    &part,
                    container_atomic_type,
                    inside_assertion,
                    &mut ComparisonResult::new(),
                )
            };

            container_atomic_types.iter().any(|container_atomic_type| match container_atomic_type {
                TAtomic::GenericParameter(TGenericParameter { constraint, .. }) => constraint.types.iter().any(fits),
                _ => fits(container_atomic_type),
            })
        })
    {
        return true;
    }

    if matches!(input_type_part, TAtomic::Scalar(TScalar::Numeric))
        && [TScalar::int(), TScalar::float(), TScalar::numeric_string()].into_iter().all(|scalar| {
            let part = TAtomic::Scalar(scalar);
            container_atomic_types.iter().any(|container_atomic_type| {
                atomic_comparator::is_contained_by(
                    codebase,
                    &part,
                    container_atomic_type,
                    inside_assertion,
                    &mut ComparisonResult::new(),
                )
            })
        })
    {
        return true;
    }

    if matches!(input_type_part, TAtomic::Scalar(TScalar::Generic))
        && !container_type.has_scalar()
        && container_type.has_scalar_combination()
    {
        return true;
    }

    if let TAtomic::Iterable(_) = input_type_part
        && !container_type.has_iterable()
        && container_type.has_array()
        && (container_type.has_traversable(codebase)
            || container_atomic_types.iter().any(|atomic| matches!(atomic, TAtomic::Object(TObject::Any))))
    {
        let mut matched_all = true;
        for container_atomic_type in container_atomic_types {
            if !container_atomic_type.is_array() && !container_atomic_type.is_traversable(codebase) {
                continue;
            }

            matched_all &= iterable_comparator::is_contained_by(
                codebase,
                input_type_part,
                container_atomic_type,
                inside_assertion,
                union_comparison_result,
            );
        }

        if matched_all {
            return true;
        }
    }

    if let TAtomic::Scalar(TScalar::Integer(input_integer)) = input_type_part
        && container_type.has_int()
        && integer_comparator::is_contained_by_union(*input_integer, container_type)
    {
        return true;
    }

    for container_type_part in container_atomic_types {
        if ignore_null && matches!(container_type_part, TAtomic::Null) && !matches!(input_type_part, TAtomic::Null) {
            continue;
        }

        if ignore_false
            && matches!(container_type_part, TAtomic::Scalar(TScalar::Bool(bool)) if bool.is_false())
            && !matches!(input_type_part, TAtomic::Scalar(TScalar::Bool(bool)) if bool.is_false())
        {
            continue;
        }

        if let TAtomic::Variable(name) = &container_type_part {
            union_comparison_result
                .type_variable_lower_bounds
                .push((*name, TemplateBound::new(input_type.clone(), 0, None)));

            type_match_found = true;

            continue;
        }

        let mut atomic_comparison_result = ComparisonResult::new();
        let is_atomic_contained_by = atomic_comparator::is_contained_by(
            codebase,
            input_type_part,
            container_type_part,
            inside_assertion,
            &mut atomic_comparison_result,
        );

        if is_atomic_contained_by {
            if let Some(replacement_atomic_type) = atomic_comparison_result.replacement_atomic_type {
                if let Some(replacement_union_type) = &mut union_comparison_result.replacement_union_type {
                    replacement_union_type.replace_type(input_type_part, replacement_atomic_type);
                } else {
                    union_comparison_result.replacement_union_type = Some(wrap_atomic(replacement_atomic_type));
                }
            }

            union_comparison_result
                .type_variable_lower_bounds
                .extend(atomic_comparison_result.type_variable_lower_bounds);

            union_comparison_result
                .type_variable_upper_bounds
                .extend(atomic_comparison_result.type_variable_upper_bounds);
        }

        if atomic_comparison_result.type_coerced.unwrap_or(false) {
            some_type_coerced = true;
        }

        if atomic_comparison_result.type_coerced_from_nested_mixed.unwrap_or(false) {
            some_type_coerced_from_nested_mixed = true;
        }

        if is_atomic_contained_by {
            type_match_found = true;
        }
    }

    if type_match_found {
        return true;
    }

    if !container_has_template
        && let Some(combined_container_type) =
            get_combined_keyed_array_union_container(codebase, input_type_part, container_atomic_types)
    {
        let mut atomic_comparison_result = ComparisonResult::new();
        if atomic_comparator::is_contained_by(
            codebase,
            input_type_part,
            &combined_container_type,
            inside_assertion,
            &mut atomic_comparison_result,
        ) {
            if let Some(replacement_atomic_type) = atomic_comparison_result.replacement_atomic_type {
                if let Some(replacement_union_type) = &mut union_comparison_result.replacement_union_type {
                    replacement_union_type.replace_type(input_type_part, replacement_atomic_type);
                } else {
                    union_comparison_result.replacement_union_type = Some(wrap_atomic(replacement_atomic_type));
                }
            }

            union_comparison_result
                .type_variable_lower_bounds
                .extend(atomic_comparison_result.type_variable_lower_bounds);
            union_comparison_result
                .type_variable_upper_bounds
                .extend(atomic_comparison_result.type_variable_upper_bounds);

            return true;
        }

        some_type_coerced |= atomic_comparison_result.type_coerced.unwrap_or(false);
        some_type_coerced_from_nested_mixed |= atomic_comparison_result.type_coerced_from_nested_mixed.unwrap_or(false);
    }

    if some_type_coerced {
        union_comparison_result.type_coerced = Some(true);
    }

    if some_type_coerced_from_nested_mixed {
        union_comparison_result.type_coerced_from_nested_mixed = Some(true);

        if input_from_template_fallback {
            union_comparison_result.type_coerced_from_as_mixed = Some(true);
        }
    }

    false
}

#[inline]
fn get_combined_keyed_array_union_container(
    codebase: &CodebaseMetadata,
    input_type_part: &TAtomic,
    container_atomic_types: &[TAtomic],
) -> Option<TAtomic> {
    let TAtomic::Array(TArray::Keyed(input)) = input_type_part else {
        return None;
    };

    if input.known_items.is_some() {
        return None;
    }

    let (input_key, _) = input.parameters.as_ref()?;
    let mut matching = container_atomic_types.iter().filter_map(|atomic| {
        let TAtomic::Array(TArray::Keyed(array)) = atomic else {
            return None;
        };

        let (key, value) = array.parameters.as_ref()?;
        (array.known_items.is_none() && (Arc::ptr_eq(input_key, key) || input_key.as_ref() == key.as_ref()))
            .then_some((array, value.as_ref()))
    });

    let (first, first_value) = matching.next()?;
    let (second, second_value) = matching.next()?;
    let mut value = combine_union_types(first_value, second_value, codebase, CombinerOptions::default());
    let mut non_empty = first.non_empty && second.non_empty;
    let mut known_non_list = first.known_non_list && second.known_non_list;

    for (array, next_value) in matching {
        value = combine_union_types(&value, next_value, codebase, CombinerOptions::default());
        non_empty &= array.non_empty;
        known_non_list &= array.known_non_list;
    }

    Some(TAtomic::Array(TArray::Keyed(TKeyedArray {
        known_items: None,
        parameters: Some((Arc::clone(input_key), Arc::new(value))),
        non_empty,
        known_non_list,
    })))
}

/// Whether two types can hold an identical value, outside of an assertion and without type coercion.
#[inline]
#[must_use]
pub fn can_be_identical(codebase: &CodebaseMetadata, type1: &TUnion, type2: &TUnion) -> bool {
    can_expression_types_be_identical(codebase, type1, type2, false, false)
}

#[must_use]
pub fn can_expression_types_be_identical(
    codebase: &CodebaseMetadata,
    type1: &TUnion,
    type2: &TUnion,
    inside_assertion: bool,
    allow_type_coercion: bool,
) -> bool {
    // If either type is mixed, they can be identical
    if type1.has_mixed() || type1.has_mixed_template() || type2.has_mixed() || type2.has_mixed_template() {
        return true;
    }

    if (type1.is_nullable() && type2.has_nullish()) || (type2.is_nullable() && type1.has_nullish()) {
        return true;
    }

    for type1_part in type1.types.as_ref() {
        for type2_part in type2.types.as_ref() {
            if atomic_comparator::can_be_identical(
                codebase,
                type1_part,
                type2_part,
                inside_assertion,
                allow_type_coercion,
            ) {
                return true;
            }
        }
    }

    false
}

#[must_use]
pub fn strict_equality_overlap(codebase: &CodebaseMetadata, left: &TUnion, right: &TUnion) -> (TUnion, TUnion) {
    let mut left_types = Vec::new();

    for left_part in left.types.iter() {
        if right
            .types
            .iter()
            .any(|right_part| atomic_comparator::can_be_identical(codebase, left_part, right_part, true, false))
        {
            left_types.push(left_part.clone());
        }
    }

    let mut right_types = Vec::new();

    for right_part in right.types.iter() {
        if left
            .types
            .iter()
            .any(|left_part| atomic_comparator::can_be_identical(codebase, left_part, right_part, true, false))
        {
            right_types.push(right_part.clone());
        }
    }

    (
        if left_types.is_empty() { TUnion::from_atomic(TAtomic::Never) } else { TUnion::from_vec(left_types) },
        if right_types.is_empty() { TUnion::from_atomic(TAtomic::Never) } else { TUnion::from_vec(right_types) },
    )
}
