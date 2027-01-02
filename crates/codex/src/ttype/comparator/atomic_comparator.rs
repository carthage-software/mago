use std::borrow::Cow;
use std::cell::RefCell;
use std::str::from_utf8;
use std::sync::Arc;

use mago_word::Word;
use mago_word::ascii_lowercase_word;
use mago_word::concat_word;
use mago_word::word;

use crate::metadata::CodebaseMetadata;
use crate::metadata::class_like::ClassLikeMetadata;
use crate::misc::GenericParent;
use crate::ttype::TType;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::alias::TAlias;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::array::is_certain_item;
use crate::ttype::atomic::array::keyed::TKeyedArray;
use crate::ttype::atomic::array::list::TList;
use crate::ttype::atomic::callable::TCallable;
use crate::ttype::atomic::generic::TGenericParameter;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::r#enum::TEnum;
use crate::ttype::atomic::object::named::TNamedObject;
use crate::ttype::atomic::object::with_properties::TObjectWithProperties;
use crate::ttype::atomic::reference::TReference;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::atomic::scalar::class_like_string::TClassLikeString;
use crate::ttype::atomic::scalar::class_like_string::is_valid_class_name;
use crate::ttype::atomic::scalar::float::TFloat;
use crate::ttype::atomic::scalar::int::TInteger;
use crate::ttype::atomic::scalar::string::TString;
use crate::ttype::atomic::scalar::string::TStringCasing;
use crate::ttype::atomic::scalar::string::TStringLiteral;
use crate::ttype::cast::can_atomic_be_callable;
use crate::ttype::comparator::ComparisonResult;
use crate::ttype::comparator::array_comparator;
use crate::ttype::comparator::callable_comparator;
use crate::ttype::comparator::derived_comparator;
use crate::ttype::comparator::generic_comparator;
use crate::ttype::comparator::object_comparator;
use crate::ttype::comparator::resource_comparator;
use crate::ttype::comparator::scalar_comparator;
use crate::ttype::comparator::union_comparator;
use crate::ttype::expander;
use crate::ttype::expander::StaticClassType;
use crate::ttype::expander::TypeExpansionOptions;
use crate::ttype::get_specialized_template_type;
use crate::ttype::get_string;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::inferred_type_replacer;
use crate::ttype::template::variance::Variance;
use crate::ttype::union::TUnion;

use super::iterable_comparator;

const MAX_COMPARED_GENERIC_ALIASES: usize = 32;

struct ComparedAliases {
    input: *const TAtomic,
    container: *const TAtomic,
    generic: Option<Box<(TAtomic, TAtomic)>>,
}

thread_local! {
    static COMPARED_ALIASES: RefCell<Vec<ComparedAliases>> = const { RefCell::new(Vec::new()) };
}

struct AliasComparisonGuard;

impl AliasComparisonGuard {
    fn try_new(input_type_part: &TAtomic, container_type_part: &TAtomic) -> Option<Self> {
        COMPARED_ALIASES.with(|compared| {
            let mut compared = compared.borrow_mut();
            if compared.iter().any(|compared| {
                std::ptr::eq(compared.input, input_type_part) && std::ptr::eq(compared.container, container_type_part)
                    || compared
                        .generic
                        .as_ref()
                        .is_some_and(|pair| pair.0 == *input_type_part && pair.1 == *container_type_part)
            }) {
                return None;
            }

            let is_generic =
                |atomic: &TAtomic| matches!(atomic, TAtomic::Alias(alias) if alias.get_parameters().is_some());
            let generic = (is_generic(input_type_part) || is_generic(container_type_part))
                .then(|| Box::new((input_type_part.clone(), container_type_part.clone())));

            if generic.is_some()
                && compared.iter().filter(|compared| compared.generic.is_some()).count() >= MAX_COMPARED_GENERIC_ALIASES
            {
                return None;
            }

            compared.push(ComparedAliases {
                input: std::ptr::from_ref(input_type_part),
                container: std::ptr::from_ref(container_type_part),
                generic,
            });

            Some(Self)
        })
    }
}

impl Drop for AliasComparisonGuard {
    fn drop(&mut self) {
        COMPARED_ALIASES.with(|compared| compared.borrow_mut().pop());
    }
}

/// Whether `input_type_part` is contained by `container_type_part`, outside of an assertion.
#[inline]
#[must_use]
pub fn is_contained(codebase: &CodebaseMetadata, input_type_part: &TAtomic, container_type_part: &TAtomic) -> bool {
    is_contained_by(codebase, input_type_part, container_type_part, false, &mut ComparisonResult::new())
}

pub fn is_contained_by(
    codebase: &CodebaseMetadata,
    input_type_part: &TAtomic,
    container_type_part: &TAtomic,
    inside_assertion: bool,
    atomic_comparison_result: &mut ComparisonResult,
) -> bool {
    if std::ptr::eq(input_type_part, container_type_part) {
        return true;
    }

    if input_type_part == container_type_part {
        return true;
    }

    if let (TAtomic::GenericParameter(input_generic), TAtomic::GenericParameter(container_generic)) =
        (input_type_part, container_type_part)
        && input_generic.parameter_name == container_generic.parameter_name
        && input_generic.defining_entity == container_generic.defining_entity
        && input_generic.intersection_types.is_none()
        && container_generic.intersection_types.is_none()
    {
        return true;
    }

    // Handle TAtomic::Alias - expand both input and container
    if let TAtomic::Alias(alias) = container_type_part {
        let Some(container_union) = alias.instantiate(codebase) else {
            return false;
        };

        let Some(_guard) = AliasComparisonGuard::try_new(input_type_part, container_type_part) else {
            return !alias_names_itself(codebase, container_type_part, alias, &mut Vec::new());
        };

        for container_atomic in container_union.types.iter() {
            if container_atomic == container_type_part {
                continue;
            }

            if is_contained_by(codebase, input_type_part, container_atomic, inside_assertion, atomic_comparison_result)
            {
                return true;
            }
        }

        return false;
    }

    if let TAtomic::Alias(alias) = input_type_part {
        let Some(input_union) = alias.instantiate(codebase) else {
            return false;
        };

        let Some(_guard) = AliasComparisonGuard::try_new(input_type_part, container_type_part) else {
            return true;
        };

        for input_atomic in input_union.types.iter() {
            if input_atomic == input_type_part {
                continue;
            }

            if !is_contained_by(codebase, input_atomic, container_type_part, inside_assertion, atomic_comparison_result)
            {
                return false;
            }
        }

        return true;
    }

    // `T <= A & B`
    if let Some(container_intersection_types) = container_type_part.get_intersection_types()
        && !container_intersection_types.is_empty()
    {
        for container_intersection_type in container_intersection_types {
            if !is_contained_by(
                codebase,
                input_type_part,
                container_intersection_type,
                inside_assertion,
                atomic_comparison_result,
            ) {
                return false;
            }
        }

        // intersection <= intersection (e.g., A&B <= C&D)
        if input_type_part.has_intersection_types() {
            let mut container_head = container_type_part.clone();
            if let Some(types) = container_head.get_intersection_types_mut() {
                types.clear();
            }

            return is_contained_by(
                codebase,
                input_type_part,
                &container_head,
                inside_assertion,
                atomic_comparison_result,
            );
        }
    }

    // `A & B <= T`
    if let Some(input_intersection_types) = input_type_part.get_intersection_types()
        && !input_intersection_types.is_empty()
    {
        for input_intersection_type in input_intersection_types {
            if is_contained_by(
                codebase,
                input_intersection_type,
                container_type_part,
                inside_assertion,
                atomic_comparison_result,
            ) {
                return true;
            }
        }
    }

    if inside_assertion
        && let TAtomic::GenericParameter(container_generic) = container_type_part
        && let TAtomic::GenericParameter(input_generic) = input_type_part
    {
        // Different template parameters are not contained by each other during assertion reconciliation
        if (input_generic.parameter_name != container_generic.parameter_name
            || input_generic.defining_entity != container_generic.defining_entity)
            && !is_forwarded_template_parameter(codebase, input_generic, container_generic)
        {
            return false;
        }
    }

    if let TAtomic::Mixed(mixed) = container_type_part
        && !matches!(input_type_part, TAtomic::Mixed(_) | TAtomic::Never | TAtomic::GenericParameter(_))
        && ((mixed.is_truthy() && !input_type_part.is_truthy()) || (mixed.is_falsy() && !input_type_part.is_falsy()))
    {
        return false;
    }

    if container_type_part.is_vanilla_mixed() || container_type_part.is_templated_as_vanilla_mixed() {
        return !(matches!(container_type_part, TAtomic::Mixed(mixed) if mixed.is_non_null())
            && matches!(input_type_part, TAtomic::Null));
    }

    if container_type_part.is_mixed() || container_type_part.is_templated_as_mixed() {
        if matches!(container_type_part, TAtomic::Mixed(mixed) if mixed.is_non_null())
            && (matches!(input_type_part, TAtomic::Null)
                || matches!(input_type_part, TAtomic::Mixed(mixed) if !mixed.is_non_null()))
        {
            return false;
        }

        if matches!(container_type_part, TAtomic::Mixed(mixed) if mixed.is_truthy()) && input_type_part.is_falsy() {
            return false;
        }

        if matches!(container_type_part, TAtomic::Mixed(mixed) if mixed.is_falsy()) && input_type_part.is_truthy() {
            return false;
        }

        return true;
    }

    if input_type_part.is_derived() || container_type_part.is_derived() {
        return derived_comparator::is_contained_by(
            codebase,
            input_type_part,
            container_type_part,
            inside_assertion,
            &mut ComparisonResult::new(),
        );
    }

    if input_type_part.is_some_scalar() {
        if container_type_part.is_generic_scalar() {
            return true;
        }

        if container_type_part.is_some_scalar() {
            return scalar_comparator::is_contained_by(
                codebase,
                input_type_part,
                container_type_part,
                inside_assertion,
                atomic_comparison_result,
            );
        }
    }

    if matches!(container_type_part, TAtomic::Placeholder) || matches!(input_type_part, TAtomic::Placeholder) {
        return true;
    }

    if matches!(input_type_part, TAtomic::Never) {
        return true;
    }

    if input_type_part.is_mixed() || input_type_part.is_templated_as_mixed() {
        atomic_comparison_result.type_coerced = Some(true);
        atomic_comparison_result.type_coerced_from_nested_mixed = Some(true);
        return false;
    }

    if let TAtomic::Object(TObject::Enum(enum_container)) = container_type_part {
        return match input_type_part {
            TAtomic::Object(TObject::Enum(enum_input)) => {
                if !codebase.is_instance_of(enum_input.get_name().as_bytes(), enum_container.get_name().as_bytes()) {
                    return false;
                }

                if let Some(container_case) = enum_container.case.as_ref() {
                    if let Some(input_case) = enum_input.case.as_ref() {
                        return container_case == input_case;
                    }
                    return false;
                }

                true
            }
            TAtomic::Object(TObject::Named(named_object)) if enum_container.case.is_none() => {
                if !codebase.is_instance_of(named_object.get_name().as_bytes(), enum_container.get_name().as_bytes()) {
                    return false;
                }

                if named_object.has_type_parameters() {
                    atomic_comparison_result.type_coerced = Some(true);
                }

                true
            }
            _ => false,
        };
    }

    if matches!(input_type_part, TAtomic::Null) {
        if let TAtomic::GenericParameter(TGenericParameter { constraint, .. }) = container_type_part
            && (constraint.is_nullable() || constraint.is_mixed())
        {
            return true;
        }

        return false;
    }

    if let TAtomic::Callable(TCallable::Signature(_)) = container_type_part {
        if can_atomic_be_callable(input_type_part, codebase) {
            return callable_comparator::is_contained_by(
                codebase,
                input_type_part,
                container_type_part,
                atomic_comparison_result,
            );
        }

        return false;
    }

    if let TAtomic::Callable(input_callable) = input_type_part
        && input_callable.is_closure()
        && let TAtomic::Object(TObject::Named(container_object)) = container_type_part
        && container_object.get_name().as_bytes().eq_ignore_ascii_case(b"Closure")
    {
        return true;
    }

    if let TAtomic::Resource(_) = container_type_part {
        return resource_comparator::is_contained_by(input_type_part, container_type_part);
    }

    if let TAtomic::Array(container_array) = container_type_part
        && let TAtomic::Array(input_array) = input_type_part
    {
        return array_comparator::is_array_contained_by_array(
            codebase,
            input_array,
            container_array,
            inside_assertion,
            atomic_comparison_result,
        );
    }

    if let TAtomic::Iterable(_) = container_type_part {
        return iterable_comparator::is_contained_by(
            codebase,
            input_type_part,
            container_type_part,
            inside_assertion,
            atomic_comparison_result,
        );
    }

    if matches!(container_type_part, TAtomic::Object(TObject::Any))
        && (matches!(input_type_part, TAtomic::Object(_) | TAtomic::Reference(TReference::Symbol { .. }))
            || matches!(input_type_part, TAtomic::Callable(callable) if callable.is_closure()))
    {
        return true;
    }

    if let TAtomic::Reference(TReference::Symbol { name: missing_class, .. }) = container_type_part
        && is_object_of_missing_class(codebase, input_type_part, *missing_class)
    {
        return true;
    }

    if let TAtomic::Object(TObject::HasMethod(container_has_method)) = container_type_part {
        return match input_type_part {
            TAtomic::Object(TObject::Named(input_object)) => {
                codebase.method_exists(input_object.get_name().as_bytes(), container_has_method.get_method().as_bytes())
            }
            TAtomic::Object(TObject::Enum(input_enum)) => {
                codebase.method_exists(input_enum.get_name().as_bytes(), container_has_method.get_method().as_bytes())
            }
            TAtomic::Object(TObject::HasMethod(input_has_method)) => {
                input_has_method.has_method(container_has_method.get_method().as_bytes())
            }
            TAtomic::Callable(callable) if callable.is_closure() => {
                codebase.method_exists(b"Closure", container_has_method.get_method().as_bytes())
            }
            _ => false,
        };
    }

    if let TAtomic::Object(TObject::WithProperties(container_object_with_properties)) = container_type_part
        && let TAtomic::Object(input_object) = input_type_part
    {
        return match input_object {
            TObject::Any => {
                !container_object_with_properties.sealed && container_object_with_properties.known_properties.is_empty()
            }
            TObject::WithProperties(input_object_with_properties) => {
                if container_object_with_properties.sealed && !input_object_with_properties.sealed {
                    return false;
                }

                for (container_property_name, (container_property_indefinite, container_property_type)) in
                    &container_object_with_properties.known_properties
                {
                    let Some((input_property_indefinite, input_property_type)) =
                        input_object_with_properties.known_properties.get(container_property_name)
                    else {
                        if *container_property_indefinite && input_object_with_properties.sealed {
                            continue;
                        }

                        return false;
                    };

                    if !*container_property_indefinite && *input_property_indefinite {
                        return false;
                    }

                    if !union_comparator::is_contained_by(
                        codebase,
                        input_property_type,
                        container_property_type,
                        false,
                        false,
                        inside_assertion,
                        atomic_comparison_result,
                    ) {
                        return false;
                    }
                }

                true
            }
            TObject::Named(TNamedObject { name: input_object_name, .. })
            | TObject::Enum(TEnum { name: input_object_name, .. }) => {
                let Some(class_like_metadata) = codebase.get_class_like_by_name(*input_object_name) else {
                    return false;
                };

                let type_parameters = match input_object {
                    TObject::Named(named) => named.get_type_parameters(),
                    _ => None,
                };

                for (container_property_name, (container_property_indefinite, container_property_type)) in
                    &container_object_with_properties.known_properties
                {
                    let property_name = concat_word!(b"$", container_property_name);

                    let declaring_class = class_like_metadata.declaring_property_ids.get(&property_name).copied();
                    let real_property = declaring_class
                        .and_then(|declaring_class| codebase.get_class_like_by_name(declaring_class))
                        .and_then(|declaring_metadata| declaring_metadata.properties.get(&property_name));

                    // Structural containment is an external view: a publicly readable real
                    // property governs; otherwise a magic `@property*` tag applies, when the
                    // class has a `__get` to serve it.
                    let declared_property = match real_property {
                        Some(real) if real.read_visibility.is_public() && !real.flags.is_static() => Some(real),
                        _ if class_like_metadata.flags.allows_dynamic_properties()
                            || class_like_metadata.declaring_method_ids.contains_key(&word("__get")) =>
                        {
                            class_like_metadata
                                .magic_property_ids
                                .get(&property_name)
                                .and_then(|tag_class| codebase.get_class_like_by_name(*tag_class))
                                .and_then(|tag_metadata| tag_metadata.magic_properties.get(&property_name))
                        }
                        _ => None,
                    };

                    let Some(declared_property) = declared_property else {
                        if *container_property_indefinite {
                            continue;
                        }
                        return false;
                    };

                    match declared_property.type_metadata.as_ref() {
                        Some(property_type_metadata) => {
                            let mut property_type = specialize_property_type(
                                codebase,
                                &property_type_metadata.type_union,
                                class_like_metadata,
                                type_parameters,
                            );

                            if property_type.is_expandable() {
                                expander::expand_union(
                                    codebase,
                                    property_type.to_mut(),
                                    &TypeExpansionOptions {
                                        self_class: Some(property_self_class(
                                            codebase,
                                            class_like_metadata,
                                            declaring_class,
                                        )),
                                        static_class_type: StaticClassType::Object(input_object.clone()),
                                        ..Default::default()
                                    },
                                );
                            }

                            if !union_comparator::is_contained_by(
                                codebase,
                                &property_type,
                                container_property_type,
                                false,
                                false,
                                inside_assertion,
                                atomic_comparison_result,
                            ) {
                                return false;
                            }
                        }
                        None => {
                            if !container_property_type.is_mixed() {
                                return false;
                            }
                        }
                    }
                }

                if container_object_with_properties.sealed {
                    // For sealed objects, we need to ensure the input object doesn't have
                    // properties that aren't in the container type
                    for property_name in class_like_metadata.declaring_property_ids.keys() {
                        let actual_property_name = word(property_name.as_bytes().trim_prefix(b"$"));

                        // Check if this property exists in our container's known properties
                        if !container_object_with_properties.known_properties.contains_key(&actual_property_name) {
                            return false; // Input object has a property not allowed in sealed container
                        }
                    }
                }

                true
            }
            TObject::HasMethod(_) | TObject::HasProperty(_) => false,
        };
    }

    if matches!(input_type_part, TAtomic::Object(TObject::Any))
        && let TAtomic::Object(TObject::Named(_) | TObject::Enum(_)) = container_type_part
    {
        atomic_comparison_result.type_coerced = Some(true);
        return false;
    }

    if let TAtomic::GenericParameter(container_generic) = container_type_part
        && let TAtomic::GenericParameter(input_generic) = input_type_part
    {
        if (input_generic.parameter_name == container_generic.parameter_name
            && input_generic.defining_entity == container_generic.defining_entity)
            || is_forwarded_template_parameter(codebase, input_generic, container_generic)
        {
            return union_comparator::is_contained_by(
                codebase,
                &input_generic.constraint,
                &container_generic.constraint,
                false,
                input_generic.constraint.ignore_falsable_issues(),
                inside_assertion,
                atomic_comparison_result,
            );
        }

        return input_generic.constraint.types.iter().all(|input_constraint_part| {
            is_contained_by(
                codebase,
                input_constraint_part,
                container_type_part,
                inside_assertion,
                atomic_comparison_result,
            )
        });
    }

    if (matches!(input_type_part, TAtomic::Object(TObject::Named(_) | TObject::Enum(_)))
        || input_type_part.is_templated_as_object())
        && (matches!(container_type_part, TAtomic::Object(TObject::Named(_) | TObject::Enum(_)))
            || container_type_part.is_templated_as_object())
    {
        if !object_comparator::is_intersection_shallowly_contained_by(
            codebase,
            input_type_part,
            container_type_part,
            inside_assertion,
            atomic_comparison_result,
        ) {
            return false;
        }

        if matches!(container_type_part, TAtomic::Object(TObject::Named(obj)) if obj.has_type_parameters())
            && !match input_type_part {
                TAtomic::GenericParameter(TGenericParameter { constraint, .. }) => {
                    constraint.types.iter().any(|part| {
                        is_contained_by(codebase, part, container_type_part, inside_assertion, atomic_comparison_result)
                    })
                }
                _ => generic_comparator::is_contained_by(
                    codebase,
                    input_type_part,
                    container_type_part,
                    inside_assertion,
                    atomic_comparison_result,
                ),
            }
        {
            return false;
        }

        return true;
    }

    if let TAtomic::GenericParameter(TGenericParameter { constraint: container_constraint, .. }) = container_type_part {
        return inside_assertion
            && container_constraint.types.iter().any(|container_extends_type_part| {
                is_contained_by(
                    codebase,
                    input_type_part,
                    container_extends_type_part,
                    inside_assertion,
                    atomic_comparison_result,
                )
            });
    }

    if let TAtomic::GenericParameter(TGenericParameter { constraint: input_constraint, .. }) = input_type_part {
        for input_constraint_part in input_constraint.types.iter() {
            if matches!(input_constraint_part, TAtomic::Null) && matches!(container_type_part, TAtomic::Null) {
                continue;
            }

            if is_contained_by(
                codebase,
                input_constraint_part,
                container_type_part,
                inside_assertion,
                atomic_comparison_result,
            ) {
                return true;
            }
        }

        return false;
    }

    false
}

fn is_object_of_missing_class(codebase: &CodebaseMetadata, atomic: &TAtomic, missing_class: Word) -> bool {
    let (TAtomic::Reference(TReference::Symbol { name, .. })
    | TAtomic::Object(TObject::Named(TNamedObject { name, .. }) | TObject::Enum(TEnum { name, .. }))) = atomic
    else {
        return false;
    };

    name.as_bytes().eq_ignore_ascii_case(missing_class.as_bytes())
        || codebase.get_class_like_by_name(*name).is_some_and(|metadata| {
            metadata.invalid_dependencies.contains(&ascii_lowercase_word(missing_class.as_bytes()))
        })
}

fn is_forwarded_template_parameter(
    codebase: &CodebaseMetadata,
    input_generic: &TGenericParameter,
    container_generic: &TGenericParameter,
) -> bool {
    let (GenericParent::ClassLike(input_class), GenericParent::ClassLike(container_class)) =
        (&input_generic.defining_entity, &container_generic.defining_entity)
    else {
        return false;
    };

    input_class != container_class
        && codebase
            .get_class_like_by_name(*input_class)
            .and_then(|metadata| metadata.template_extended_parameters.get(container_class))
            .is_some_and(|parameters| parameters.contains_key(&container_generic.parameter_name))
}

/// Whether a `descendant` object can also be an `ancestor` object, judged by their type parameters:
/// an invariant one without templates must be the same type, a bivariant one always fits, and
/// any other must overlap.
fn type_parameters_can_overlap(
    codebase: &CodebaseMetadata,
    descendant: &TAtomic,
    descendant_metadata: &ClassLikeMetadata,
    ancestor: &TAtomic,
    ancestor_metadata: &ClassLikeMetadata,
    inside_assertion: bool,
) -> bool {
    let TAtomic::Object(TObject::Named(ancestor_object)) = ancestor else {
        return true;
    };

    let Some(ancestor_parameters) = ancestor_object.get_type_parameters() else {
        return true;
    };

    let descendant_parameters = match descendant {
        TAtomic::Object(TObject::Named(descendant_object)) => descendant_object.get_type_parameters(),
        _ => None,
    };

    ancestor_parameters.iter().enumerate().all(|(offset, ancestor_parameter)| {
        let Some((template_name, _)) = ancestor_metadata.template_types.get_index(offset) else {
            return true;
        };

        let variance = ancestor_metadata.template_variance.get(offset).copied().unwrap_or(Variance::Invariant);
        if variance.is_bivariant() {
            return true;
        }

        let Some(specialized) = get_specialized_template_type(
            codebase,
            *template_name,
            ancestor_metadata.name,
            descendant_metadata,
            descendant_parameters,
        ) else {
            return true;
        };

        if variance.is_invariant() && !specialized.has_template_types() && !ancestor_parameter.has_template_types() {
            let contained = |input: &TUnion, container: &TUnion| {
                union_comparator::is_contained_by(
                    codebase,
                    input,
                    container,
                    false,
                    false,
                    inside_assertion,
                    &mut ComparisonResult::new(),
                )
            };

            return contained(&specialized, ancestor_parameter) && contained(ancestor_parameter, &specialized);
        }

        union_comparator::can_expression_types_be_identical(
            codebase,
            &specialized,
            ancestor_parameter,
            inside_assertion,
            false,
        )
    })
}

/// The class `self` names in a property's type: the class declaring it, or for a trait the nearest class of
/// the object that uses the trait.
pub(crate) fn property_self_class(
    codebase: &CodebaseMetadata,
    class_like_metadata: &ClassLikeMetadata,
    declaring_class: Option<Word>,
) -> Word {
    let Some(declaring_metadata) = declaring_class.and_then(|class| codebase.get_class_like_by_name(class)) else {
        return class_like_metadata.original_name;
    };

    if !declaring_metadata.kind.is_trait() {
        return declaring_metadata.original_name;
    }

    let mut user = class_like_metadata;
    while let Some(parent) = user.direct_parent_class.and_then(|parent| codebase.get_class_like_by_name(parent))
        && codebase.class_uses_trait(parent.name.as_bytes(), declaring_metadata.name.as_bytes())
    {
        user = parent;
    }

    user.original_name
}

pub(crate) fn specialize_property_type<'property>(
    codebase: &CodebaseMetadata,
    property_type: &'property TUnion,
    class_like_metadata: &ClassLikeMetadata,
    type_parameters: Option<&[TUnion]>,
) -> Cow<'property, TUnion> {
    if !property_type.has_template_types() {
        return Cow::Borrowed(property_type);
    }

    let mut template_result = TemplateResult::default();
    for template in property_type.get_template_types() {
        if let TAtomic::GenericParameter(parameter) = template
            && let GenericParent::ClassLike(defining_class) = parameter.defining_entity
            && let Some(specialized) = get_specialized_template_type(
                codebase,
                parameter.parameter_name,
                defining_class,
                class_like_metadata,
                type_parameters,
            )
        {
            template_result.add_lower_bound(parameter.parameter_name, parameter.defining_entity, specialized);
        }
    }

    Cow::Owned(inferred_type_replacer::replace(property_type, &template_result, codebase))
}

/// Whether an alias reaches itself through aliases alone, with no array or object in between,
/// as `A = B|int` with `B = A|string` does: such a cycle adds no values.
pub(super) fn alias_names_itself<'codebase>(
    codebase: &'codebase CodebaseMetadata,
    root: &TAtomic,
    alias: &TAlias,
    visited: &mut Vec<&'codebase TAtomic>,
) -> bool {
    alias.resolve(codebase).is_some_and(|body| {
        body.types.iter().any(|atomic| {
            let TAtomic::Alias(inner) = atomic else {
                return false;
            };

            if atomic == root {
                return true;
            }

            if visited.contains(&atomic) {
                return false;
            }

            visited.push(atomic);
            alias_names_itself(codebase, root, inner, visited)
        })
    })
}

pub(crate) fn can_be_identical(
    codebase: &CodebaseMetadata,
    first_part: &TAtomic,
    second_part: &TAtomic,
    inside_assertion: bool,
    allow_type_coercion: bool,
) -> bool {
    if matches!(
        (first_part, second_part),
        (TAtomic::Void, TAtomic::Null | TAtomic::Void) | (TAtomic::Null, TAtomic::Void)
    ) {
        return true;
    }

    if !allow_type_coercion
        && (matches!(first_part, TAtomic::Scalar(TScalar::Float(TFloat::Nan)))
            || matches!(second_part, TAtomic::Scalar(TScalar::Float(TFloat::Nan))))
    {
        return false;
    }

    if let (TAtomic::Iterable(_), object @ TAtomic::Object(TObject::Named(named)))
    | (object @ TAtomic::Object(TObject::Named(named)), TAtomic::Iterable(_)) = (first_part, second_part)
        && !named.has_intersection_types()
        && !object.is_traversable(codebase)
        && codebase.get_class_like(named.name.as_bytes()).is_some_and(|metadata| metadata.flags.is_final())
    {
        return false;
    }

    if matches!(
        (first_part, second_part),
        // If either part is a variable, they can be identical
        (TAtomic::Variable(_) | TAtomic::Mixed(_), _)
            | (_, TAtomic::Variable(_) | TAtomic::Mixed(_))
            | (TAtomic::Iterable(_), TAtomic::Iterable(_) | TAtomic::Array(_) | TAtomic::Object(_))
            | (TAtomic::Array(_) | TAtomic::Object(_), TAtomic::Iterable(_))
            | (TAtomic::Scalar(TScalar::Numeric | TScalar::ArrayKey), TAtomic::Scalar(TScalar::String(_)))
            | (TAtomic::Scalar(TScalar::String(_)), TAtomic::Scalar(TScalar::Numeric | TScalar::ArrayKey))
            | (
                TAtomic::Scalar(TScalar::Integer(_) | TScalar::Float(_) | TScalar::ArrayKey),
                TAtomic::Scalar(TScalar::Numeric)
            )
            | (
                TAtomic::Scalar(TScalar::Numeric),
                TAtomic::Scalar(TScalar::Integer(_) | TScalar::Float(_) | TScalar::ArrayKey)
            )
    ) {
        return true;
    }

    // (class-string, string) overlap: when both sides are literal, the exact
    // class name must equal the exact string; otherwise they can overlap.
    if let (TAtomic::Scalar(TScalar::ClassLikeString(class_string)), TAtomic::Scalar(TScalar::String(string)))
    | (TAtomic::Scalar(TScalar::String(string)), TAtomic::Scalar(TScalar::ClassLikeString(class_string))) =
        (first_part, second_part)
    {
        return match (class_string, string.get_known_literal_value()) {
            (TClassLikeString::Literal { value }, Some(str_value)) => value.as_bytes().eq_ignore_ascii_case(str_value),
            (_, Some(str_value)) if !is_valid_class_name(str_value) => false,
            (_, Some(str_value)) => {
                let name = str_value.strip_prefix(b"\\").unwrap_or(str_value);

                match (codebase.get_class_like(name), class_string.constraint()) {
                    (Some(metadata), Some(TAtomic::Object(TObject::Named(constraint)))) => {
                        codebase.is_instance_of(metadata.name.as_bytes(), constraint.name.as_bytes())
                    }
                    _ => true,
                }
            }
            _ => true,
        };
    }

    if let Some((TAtomic::Callable(callable), other)) = match (first_part, second_part) {
        (TAtomic::Callable(_), TAtomic::Callable(_)) => None,
        (TAtomic::Callable(_), other) => Some((first_part, other)),
        (other, TAtomic::Callable(_)) => Some((second_part, other)),
        _ => None,
    } && callable.is_closure()
        && !can_atomic_be_closure(other, codebase)
    {
        return false;
    }

    if matches!(first_part, TAtomic::Callable(_)) != matches!(second_part, TAtomic::Callable(_))
        && can_atomic_be_callable(first_part, codebase)
        && can_atomic_be_callable(second_part, codebase)
    {
        return true;
    }

    if let (
        TAtomic::Object(TObject::Named(named)),
        TAtomic::Object(structural @ (TObject::HasMethod(_) | TObject::HasProperty(_))),
    )
    | (
        TAtomic::Object(structural @ (TObject::HasMethod(_) | TObject::HasProperty(_))),
        TAtomic::Object(TObject::Named(named)),
    ) = (first_part, second_part)
    {
        let name = named.name.as_bytes();

        return !codebase.get_class_like(name).is_some_and(|metadata| metadata.flags.is_final())
            || match structural {
                TObject::HasMethod(has_method) => codebase.method_exists(name, has_method.method.as_bytes()),
                TObject::HasProperty(has_property) => codebase.property_exists(name, has_property.property.as_bytes()),
                _ => true,
            };
    }

    if matches!(
        (first_part, second_part),
        (TAtomic::Object(TObject::HasMethod(_)), TAtomic::Object(TObject::WithProperties(_)))
            | (TAtomic::Object(TObject::WithProperties(_)), TAtomic::Object(TObject::HasMethod(_)))
    ) {
        return true;
    }

    if let (TAtomic::Object(TObject::Enum(first_enum)), TAtomic::Object(TObject::Enum(second_enum))) =
        (first_part, second_part)
    {
        if !first_enum.name.as_bytes().eq_ignore_ascii_case(second_enum.name.as_bytes()) {
            return false;
        }

        return match (first_enum.case, second_enum.case) {
            (Some(first_case), Some(second_case)) => first_case == second_case,
            _ => true,
        };
    }

    if let (TAtomic::Array(first_array), TAtomic::Array(second_array)) = (first_part, second_part)
        && ((first_array.is_empty() && is_surely_non_empty(second_array))
            || (second_array.is_empty() && is_surely_non_empty(first_array)))
    {
        return false;
    }

    if (first_part.is_list() && second_part.is_non_empty_list())
        || (second_part.is_list() && first_part.is_non_empty_list())
    {
        return if let (TAtomic::Array(TArray::List(first_list)), TAtomic::Array(TArray::List(second_list))) =
            (first_part, second_part)
        {
            list_values_can_match(codebase, first_list, second_list, inside_assertion)
                && list_values_can_match(codebase, second_list, first_list, inside_assertion)
        } else {
            false
        };
    }

    if inside_assertion
        && let (TAtomic::Array(first_array), TAtomic::Array(second_array)) = (first_part, second_part)
        && first_array.get_minimum_size() == 0
        && second_array.get_minimum_size() == 0
    {
        return true;
    }

    if let (TAtomic::Array(TArray::Keyed(first_array)), TAtomic::Array(TArray::Keyed(second_array))) =
        (first_part, second_part)
    {
        return keyed_arrays_can_be_identical(first_array, second_array, codebase, inside_assertion);
    }

    if let (TAtomic::Array(TArray::Keyed(keyed_array)), TAtomic::Array(TArray::List(list)))
    | (TAtomic::Array(TArray::List(list)), TAtomic::Array(TArray::Keyed(keyed_array))) = (first_part, second_part)
    {
        if keyed_array.known_non_list {
            return false;
        }

        if let Some(known_items) = &keyed_array.known_items {
            for (key, item) in known_items.iter() {
                if key.is_string() && is_certain_item(item) {
                    return false;
                }
            }
        }

        if let Some((key_type, _)) = keyed_array.parameters.as_ref()
            && !key_type.has_int()
        {
            return false;
        }

        let list_has_known_elements = list.known_elements.as_deref().is_some_and(|e| !e.is_empty());
        let list_element_is_never = list.element_type.is_never();

        if let Some((_, keyed_val_type)) = keyed_array.parameters.as_ref() {
            if list_has_known_elements
                && list_element_is_never
                && let Some(known_elements) = list.known_elements.as_deref()
            {
                for (_, list_elem_type) in known_elements.values() {
                    if union_comparator::can_expression_types_be_identical(
                        codebase,
                        keyed_val_type.as_ref(),
                        list_elem_type,
                        inside_assertion,
                        false,
                    ) {
                        return true;
                    }
                }

                return false;
            }

            return union_comparator::can_expression_types_be_identical(
                codebase,
                keyed_val_type.as_ref(),
                list.element_type.as_ref(),
                inside_assertion,
                false,
            );
        }

        if let Some(known_items) = &keyed_array.known_items {
            if known_items.is_empty() {
                return true;
            }

            if let Some(known_elements) = &list.known_elements {
                if known_elements.is_empty() {
                    // Fall through to check against general element type
                } else {
                    for (_, keyed_item_type) in known_items.values() {
                        for (_, list_elem_type) in known_elements.values() {
                            if union_comparator::can_expression_types_be_identical(
                                codebase,
                                keyed_item_type,
                                list_elem_type,
                                inside_assertion,
                                false,
                            ) {
                                return true;
                            }
                        }
                    }

                    return false;
                }
            }

            if !list_element_is_never {
                for (_, keyed_item_type) in known_items.values() {
                    if union_comparator::can_expression_types_be_identical(
                        codebase,
                        keyed_item_type,
                        list.element_type.as_ref(),
                        inside_assertion,
                        false,
                    ) {
                        return true;
                    }
                }

                return false;
            }

            // If list element is never and has no known elements, keyed array can't be a list
            return false;
        }

        // If keyed array has neither parameters nor known_items, it's an empty array
        // which can be a list
        return true;
    }

    if let (TAtomic::Scalar(TScalar::Integer(first_integer)), TAtomic::Scalar(TScalar::Integer(second_integer))) =
        (first_part, second_part)
        && (inside_assertion || !first_integer.is_of_literal_origin() && !second_integer.is_of_literal_origin())
        && first_integer.overlaps(*second_integer)
    {
        return true;
    }

    if let (TAtomic::Scalar(TScalar::String(first_string)), TAtomic::Scalar(TScalar::String(second_string))) =
        (first_part, second_part)
        && strings_can_be_identical(first_string, second_string)
    {
        return true;
    }

    let mut first_comparison_result = ComparisonResult::new();
    let mut second_comparison_result = ComparisonResult::new();

    if is_contained_by(codebase, first_part, second_part, inside_assertion, &mut first_comparison_result)
        || is_contained_by(codebase, second_part, first_part, inside_assertion, &mut second_comparison_result)
        || (first_comparison_result.type_coerced.unwrap_or(false)
            && second_comparison_result.type_coerced.unwrap_or(false))
        || (allow_type_coercion
            && (scalars_can_be_identical_with_coercion(first_part, second_part)
                || stringable_can_equal_string(codebase, first_part, second_part)))
    {
        return true;
    }

    if let TAtomic::GenericParameter(first_generic) = first_part {
        for first_constraint_part in first_generic.constraint.types.iter() {
            if can_be_identical(codebase, first_constraint_part, second_part, inside_assertion, allow_type_coercion) {
                return true;
            }
        }
    }

    if let TAtomic::GenericParameter(second_generic) = second_part {
        for second_constraint_part in second_generic.constraint.types.iter() {
            if can_be_identical(codebase, first_part, second_constraint_part, inside_assertion, allow_type_coercion) {
                return true;
            }
        }
    }

    if let (TAtomic::Object(first_object), TAtomic::Object(second_object)) = (first_part, second_part)
        && let (Some(first_name), Some(second_name)) = (first_object.get_name(), second_object.get_name())
    {
        let first_intersections = first_part.get_intersection_types().unwrap_or_default();
        let second_intersections = second_part.get_intersection_types().unwrap_or_default();
        if !first_intersections.is_empty() || !second_intersections.is_empty() {
            let bare = |atomic: &TAtomic| {
                let mut atomic = atomic.clone();
                if let Some(types) = atomic.get_intersection_types_mut() {
                    types.clear();
                }

                atomic
            };

            let first_parts: Vec<TAtomic> =
                std::iter::once(bare(first_part)).chain(first_intersections.iter().cloned()).collect();
            let second_parts: Vec<TAtomic> =
                std::iter::once(bare(second_part)).chain(second_intersections.iter().cloned()).collect();

            return first_parts.iter().all(|first| {
                second_parts
                    .iter()
                    .all(|second| can_be_identical(codebase, first, second, inside_assertion, allow_type_coercion))
            });
        }

        return match (codebase.get_class_like_by_name(first_name), codebase.get_class_like_by_name(second_name)) {
            (Some(c1), Some(c2))
                if (codebase.is_instance_of(c1.name.as_bytes(), c2.name.as_bytes())
                    && type_parameters_can_overlap(codebase, first_part, c1, second_part, c2, inside_assertion))
                    || (c1.name != c2.name
                        && codebase.is_instance_of(c2.name.as_bytes(), c1.name.as_bytes())
                        && type_parameters_can_overlap(
                            codebase,
                            second_part,
                            c2,
                            first_part,
                            c1,
                            inside_assertion,
                        )) =>
            {
                true
            }
            (Some(c1), Some(c2)) => {
                let final_class_outside = |class: &ClassLikeMetadata, interface: &ClassLikeMetadata| {
                    (class.flags.is_final() || class.kind.is_enum())
                        && !codebase.is_instance_of(class.name.as_bytes(), interface.name.as_bytes())
                };

                (((c1.kind.is_interface() || c1.kind.is_trait()) && !final_class_outside(c2, c1))
                    || ((c2.kind.is_interface() || c2.kind.is_trait()) && !final_class_outside(c1, c2)))
                    && codebase.can_share_enum(c1.name.as_bytes(), c2.name.as_bytes())
            }
            _ => true,
        };
    }

    match (first_part, second_part) {
        (
            TAtomic::Object(TObject::WithProperties(first_shape)),
            TAtomic::Object(TObject::WithProperties(second_shape)),
        ) => {
            let conflicts = |left: &TObjectWithProperties, right: &TObjectWithProperties| {
                left.known_properties.iter().any(|(name, (optional, left_type))| {
                    match right.known_properties.get(name) {
                        Some((_, right_type)) => !union_comparator::can_expression_types_be_identical(
                            codebase,
                            left_type,
                            right_type,
                            inside_assertion,
                            allow_type_coercion,
                        ),
                        None => right.sealed && !optional,
                    }
                })
            };

            return !conflicts(first_shape, second_shape) && !conflicts(second_shape, first_shape);
        }
        (TAtomic::Object(TObject::Named(named)), TAtomic::Object(TObject::WithProperties(_)))
        | (TAtomic::Object(TObject::WithProperties(_)), TAtomic::Object(TObject::Named(named)))
            if named.name.as_bytes().eq_ignore_ascii_case(b"stdClass") =>
        {
            return true;
        }
        (TAtomic::Object(TObject::Enum(enum_object)), TAtomic::Object(TObject::WithProperties(shape)))
        | (TAtomic::Object(TObject::WithProperties(shape)), TAtomic::Object(TObject::Enum(enum_object))) => {
            let backing_type =
                codebase.get_class_like_by_name(enum_object.name).and_then(|enum_| enum_.enum_type.clone());

            return shape.known_properties.iter().all(|(name, (optional, shape_type))| {
                let property_type = match name.as_bytes() {
                    b"name" => Some(get_string()),
                    b"value" => backing_type.clone().map(TUnion::from_atomic),
                    _ => None,
                };

                property_type.map_or(*optional, |property_type| {
                    union_comparator::can_expression_types_be_identical(
                        codebase,
                        &property_type,
                        shape_type,
                        inside_assertion,
                        allow_type_coercion,
                    )
                })
            });
        }
        (TAtomic::Object(TObject::Named(named)), TAtomic::Object(TObject::WithProperties(shape)))
        | (TAtomic::Object(TObject::WithProperties(shape)), TAtomic::Object(TObject::Named(named))) => {
            let Some(class) = codebase.get_class_like_by_name(named.name) else {
                return true;
            };

            let may_add_members = class.flags.allows_dynamic_properties()
                || class.declaring_method_ids.contains_key(&word("__get"))
                || (inside_assertion && !class.flags.is_final());

            if shape.sealed
                && class.declaring_property_ids.keys().any(|property_name| {
                    !shape.known_properties.contains_key(&word(property_name.as_bytes().trim_prefix(b"$")))
                })
            {
                return false;
            }

            return shape.known_properties.iter().all(|(name, (optional, shape_type))| {
                let property_name = concat_word!(b"$", name);
                let property = class
                    .declaring_property_ids
                    .get(&property_name)
                    .and_then(|declaring_class| codebase.get_class_like_by_name(*declaring_class))
                    .and_then(|declaring_class| declaring_class.properties.get(&property_name))
                    .filter(|property| property.read_visibility.is_public() && !property.flags.is_static());

                match property.and_then(|property| property.type_metadata.as_ref()) {
                    Some(property_type) => union_comparator::can_expression_types_be_identical(
                        codebase,
                        &property_type.type_union,
                        shape_type,
                        inside_assertion,
                        allow_type_coercion,
                    ),
                    None if property.is_some() => true,
                    None => *optional || may_add_members,
                }
            });
        }
        _ => {}
    }

    matches!(
        (first_part, second_part),
        (TAtomic::Object(_), TAtomic::Reference(TReference::Symbol { .. }))
            | (
                TAtomic::Reference(TReference::Symbol { .. }),
                TAtomic::Object(_) | TAtomic::Reference(TReference::Symbol { .. })
            )
    )
}

/// Checks whether two string types can share at least one concrete value.
///
/// PHP string flags (casing, non-emptiness, numeric-ness, callable-ness) live
/// on independent dimensions, so types like `non-empty-string` and
/// `lowercase-string` are not in a subtype relation yet still overlap
/// (`"abc"` is both). Subtype-based comparison misses this; we enumerate the
/// conflicts instead and return `true` whenever none apply.
fn strings_can_be_identical(lhs: &TString, rhs: &TString) -> bool {
    if let (Some(TStringLiteral::Value(l)), Some(TStringLiteral::Value(r))) = (&lhs.literal, &rhs.literal) {
        return l == r;
    }

    let literal_value = match (&lhs.literal, &rhs.literal) {
        (Some(TStringLiteral::Value(v)), _) => Some((v.as_bytes(), rhs)),
        (_, Some(TStringLiteral::Value(v))) => Some((v.as_bytes(), lhs)),
        _ => None,
    };

    if let Some((value, constraints)) = literal_value {
        if constraints.is_non_empty && value.is_empty() {
            return false;
        }

        match constraints.casing {
            TStringCasing::Lowercase if value.iter().any(u8::is_ascii_uppercase) => return false,
            TStringCasing::Uppercase if value.iter().any(u8::is_ascii_lowercase) => return false,
            _ => {}
        }

        return true;
    }

    true
}

fn stringable_can_equal_string(codebase: &CodebaseMetadata, first: &TAtomic, second: &TAtomic) -> bool {
    match (first, second) {
        (TAtomic::Object(TObject::Named(named)), TAtomic::Scalar(TScalar::String(_)))
        | (TAtomic::Scalar(TScalar::String(_)), TAtomic::Object(TObject::Named(named))) => {
            codebase.is_instance_of(named.name.as_bytes(), b"Stringable")
        }
        _ => false,
    }
}

#[must_use]
pub fn scalars_can_be_identical_with_coercion(first: &TAtomic, second: &TAtomic) -> bool {
    let (TAtomic::Scalar(first_scalar), TAtomic::Scalar(second_scalar)) = (first, second) else {
        return false;
    };

    match (first_scalar, second_scalar) {
        (TScalar::Generic, _) | (_, TScalar::Generic) => true,
        (TScalar::ArrayKey, _) | (_, TScalar::ArrayKey) => true,
        (TScalar::Bool(b1), TScalar::Bool(b2)) => !(b1.is_true() && b2.is_false() || b1.is_false() && b2.is_true()),
        (TScalar::Bool(b), other) | (other, TScalar::Bool(b)) => {
            !(b.is_true() && other.is_falsy() || b.is_false() && other.is_truthy())
        }
        (TScalar::Integer(i1), TScalar::Integer(i2)) => {
            if let (Some(v1), Some(v2)) = (i1.get_literal_value(), i2.get_literal_value()) {
                v1 == v2
            } else {
                i1.overlaps(*i2)
            }
        }
        (TScalar::Float(f1), TScalar::Float(f2)) => {
            if let (Some(v1), Some(v2)) = (f1.get_literal_value(), f2.get_literal_value()) { v1 == v2 } else { true }
        }
        (TScalar::String(s1), TScalar::String(s2)) => {
            if let (Some(v1), Some(v2)) = (s1.get_known_literal_value(), s2.get_known_literal_value()) {
                v1 == v2
                    || (s1.is_numeric
                        && s2.is_numeric
                        && match (from_utf8(v1), from_utf8(v2)) {
                            (Ok(str1), Ok(str2)) => {
                                let str1 = str1.trim();
                                let str2 = str2.trim();

                                if let (Ok(num1), Ok(num2)) = (str1.parse::<i64>(), str2.parse::<i64>()) {
                                    num1 == num2
                                } else {
                                    match (str1.parse::<f64>(), str2.parse::<f64>()) {
                                        (Ok(num1), Ok(num2)) => num1 == num2,
                                        _ => false,
                                    }
                                }
                            }
                            _ => false,
                        })
            } else {
                s1.get_known_literal_value().is_none_or(|_| s1.is_numeric)
                    && s2.get_known_literal_value().is_none_or(|_| s2.is_numeric)
            }
        }
        (TScalar::String(s), TScalar::ClassLikeString(cls)) | (TScalar::ClassLikeString(cls), TScalar::String(s)) => {
            if let (Some(v1), TClassLikeString::Literal { value }) = (s.get_known_literal_value(), cls) {
                v1.eq_ignore_ascii_case(value.as_bytes())
            } else {
                true
            }
        }
        (TScalar::ClassLikeString(c1), TScalar::ClassLikeString(c2)) => {
            if let (TClassLikeString::Literal { value: v1 }, TClassLikeString::Literal { value: v2 }) = (c1, c2) {
                v1.as_bytes().eq_ignore_ascii_case(v2.as_bytes())
            } else {
                true
            }
        }
        (TScalar::Integer(i), TScalar::Float(f)) | (TScalar::Float(f), TScalar::Integer(i)) => {
            if let (Some(iv), Some(fv)) = (i.get_literal_value(), f.get_literal_value()) {
                (iv as f64) == fv
            } else {
                true
            }
        }
        (TScalar::Integer(i), TScalar::String(s)) | (TScalar::String(s), TScalar::Integer(i)) => {
            if let Some(s_val) = s.get_known_literal_value() {
                if let Ok(s_str) = from_utf8(s_val) {
                    if let Ok(s_int) = s_str.trim().parse::<i64>() {
                        if let Some(i_val) = i.get_literal_value() {
                            i_val == s_int
                        } else {
                            i.overlaps(TInteger::literal(s_int))
                        }
                    } else if let Ok(s_float) = s_str.trim().parse::<f64>() {
                        if let Some(i_val) = i.get_literal_value() { (i_val as f64) == s_float } else { true }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                true
            }
        }
        (TScalar::Float(f), TScalar::String(s)) | (TScalar::String(s), TScalar::Float(f)) => {
            if let Some(s_val) = s.get_known_literal_value() {
                if let Ok(s_str) = from_utf8(s_val) {
                    if let Ok(s_float) = s_str.trim().parse::<f64>() {
                        if let Some(f_val) = f.get_literal_value() { f_val == s_float } else { true }
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                true
            }
        }
        (TScalar::ClassLikeString(_), TScalar::Integer(_) | TScalar::Float(_))
        | (TScalar::Integer(_) | TScalar::Float(_), TScalar::ClassLikeString(_)) => false,
        (TScalar::Numeric, TScalar::String(s)) | (TScalar::String(s), TScalar::Numeric) => {
            if let Some(s_val) = s.get_known_literal_value() {
                if let Ok(s_str) = from_utf8(s_val) { s_str.trim().parse::<f64>().is_ok() } else { false }
            } else {
                true
            }
        }
        (TScalar::Numeric, TScalar::ClassLikeString(_)) | (TScalar::ClassLikeString(_), TScalar::Numeric) => false,
        (TScalar::Numeric, _) | (_, TScalar::Numeric) => true,
    }
}

fn entry_can_match_parameters(
    codebase: &CodebaseMetadata,
    entry: &(bool, TUnion),
    parameters: Option<&(Arc<TUnion>, Arc<TUnion>)>,
    inside_assertion: bool,
) -> bool {
    match parameters {
        Some(parameters) => union_comparator::can_expression_types_be_identical(
            codebase,
            &entry.1,
            &parameters.1,
            inside_assertion,
            false,
        ),
        None => !is_certain_item(entry),
    }
}

fn parameters_can_be_identical(
    codebase: &CodebaseMetadata,
    first_array: &TKeyedArray,
    second_array: &TKeyedArray,
    inside_assertion: bool,
) -> bool {
    match (&first_array.parameters, &second_array.parameters) {
        (Some(first_parameters), Some(second_parameters)) => {
            union_comparator::can_expression_types_be_identical(
                codebase,
                &first_parameters.0,
                &second_parameters.0,
                inside_assertion,
                false,
            ) && union_comparator::can_expression_types_be_identical(
                codebase,
                &first_parameters.1,
                &second_parameters.1,
                inside_assertion,
                false,
            )
        }
        _ => true,
    }
}

fn is_surely_non_empty(array: &TArray) -> bool {
    match array {
        TArray::List(list) => list.non_empty,
        TArray::Keyed(keyed) => {
            keyed.non_empty || keyed.known_items.as_ref().is_some_and(|items| items.values().any(is_certain_item))
        }
    }
}

fn list_values_can_match(codebase: &CodebaseMetadata, list: &TList, other: &TList, inside_assertion: bool) -> bool {
    let other_values: Vec<&TUnion> = other
        .known_elements
        .iter()
        .flat_map(|elements| elements.values().map(|(_, element_type)| element_type))
        .chain((!other.element_type.is_never()).then_some(other.element_type.as_ref()))
        .collect();

    let can_match = |value: &TUnion| {
        other_values.iter().any(|other_value| {
            union_comparator::can_expression_types_be_identical(codebase, value, other_value, inside_assertion, false)
        })
    };

    list.known_elements
        .iter()
        .flat_map(|elements| elements.values())
        .all(|element| !is_certain_item(element) || can_match(&element.1))
        && (list.element_type.is_never() || can_match(&list.element_type))
}

fn keyed_arrays_can_be_identical(
    first_array: &TKeyedArray,
    second_array: &TKeyedArray,
    codebase: &CodebaseMetadata,
    inside_assertion: bool,
) -> bool {
    if first_array.non_empty || second_array.non_empty {
        return parameters_can_be_identical(codebase, first_array, second_array, inside_assertion)
            && (!inside_assertion || shared_items_can_be_identical(codebase, first_array, second_array));
    }

    match (&first_array.known_items, &second_array.known_items) {
        (Some(first_known_items), Some(second_known_items)) => {
            let mut all_keys = first_known_items.keys().collect::<Vec<_>>();
            all_keys.extend(second_known_items.keys());

            for key in all_keys {
                match (first_known_items.get(key), second_known_items.get(key)) {
                    (Some(first_entry), Some(second_entry)) => {
                        if !union_comparator::can_expression_types_be_identical(
                            codebase,
                            &first_entry.1,
                            &second_entry.1,
                            inside_assertion,
                            false,
                        ) {
                            return false;
                        }
                    }
                    (Some(first_entry), None) => {
                        if !entry_can_match_parameters(
                            codebase,
                            first_entry,
                            second_array.parameters.as_ref(),
                            inside_assertion,
                        ) {
                            return false;
                        }
                    }
                    (None, Some(second_entry)) => {
                        if !entry_can_match_parameters(
                            codebase,
                            second_entry,
                            first_array.parameters.as_ref(),
                            inside_assertion,
                        ) {
                            return false;
                        }
                    }
                    #[allow(clippy::unreachable)]
                    (None, None) => {
                        unreachable!("key {key:?} should exist in at least one map, but found in neither");
                    }
                }
            }
        }
        (Some(first_known_items), None) => {
            for first_entry in first_known_items.values() {
                if !entry_can_match_parameters(
                    codebase,
                    first_entry,
                    second_array.parameters.as_ref(),
                    inside_assertion,
                ) {
                    return false;
                }
            }
        }
        (None, Some(second_known_items)) => {
            for second_entry in second_known_items.values() {
                if !entry_can_match_parameters(
                    codebase,
                    second_entry,
                    first_array.parameters.as_ref(),
                    inside_assertion,
                ) {
                    return false;
                }
            }
        }
        _ => {}
    }

    parameters_can_be_identical(codebase, first_array, second_array, inside_assertion)
}

fn shared_items_can_be_identical(
    codebase: &CodebaseMetadata,
    first_array: &TKeyedArray,
    second_array: &TKeyedArray,
) -> bool {
    let items_can_match = |array: &TKeyedArray, other: &TKeyedArray| {
        array.known_items.as_ref().is_none_or(|items| {
            items.iter().all(|(key, item)| {
                let other_type = match other.known_items.as_ref().and_then(|other_items| other_items.get(key)) {
                    Some(other_item) if !is_certain_item(item) && !is_certain_item(other_item) => return true,
                    Some((_, other_type)) => other_type,
                    None if !is_certain_item(item) => return true,
                    None => match &other.parameters {
                        Some((_, value_type)) => value_type,
                        None => return true,
                    },
                };

                union_comparator::can_expression_types_be_identical(codebase, &item.1, other_type, true, false)
            })
        })
    };

    items_can_match(first_array, second_array) && items_can_match(second_array, first_array)
}

#[must_use]
pub fn can_atomic_be_closure(atomic: &TAtomic, codebase: &CodebaseMetadata) -> bool {
    match atomic {
        TAtomic::Object(TObject::Named(named)) => codebase.is_instance_of(b"Closure", named.name.as_bytes()),
        TAtomic::Object(TObject::Enum(_)) | TAtomic::Scalar(_) | TAtomic::Array(_) | TAtomic::Null => false,
        TAtomic::GenericParameter(parameter) => {
            parameter.constraint.types.iter().any(|constraint| can_atomic_be_closure(constraint, codebase))
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use mago_word::ascii_lowercase_word;
    use mago_word::word;

    use crate::ttype::atomic::TAtomic;
    use crate::ttype::atomic::alias::TAlias;
    use crate::ttype::atomic::scalar::TScalar;
    use crate::ttype::atomic::scalar::class_like_string::TClassLikeString;
    use crate::ttype::atomic::scalar::class_like_string::TClassLikeStringKind;
    use crate::ttype::atomic::scalar::string::TString;
    use crate::ttype::comparator::ComparisonResult;
    use crate::ttype::comparator::tests::create_test_codebase;

    use super::can_be_identical;
    use super::is_contained_by;

    fn class_string_literal(name: &str) -> TAtomic {
        TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::literal(word(name))))
    }

    fn class_string_any() -> TAtomic {
        TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::any(TClassLikeStringKind::Class)))
    }

    fn string_literal(value: &str) -> TAtomic {
        TAtomic::Scalar(TScalar::String(TString::known_literal(word(value))))
    }

    fn general_string() -> TAtomic {
        TAtomic::Scalar(TScalar::String(TString::general()))
    }

    #[test]
    fn literal_class_string_and_mismatching_literal_string_cannot_be_identical() {
        let codebase = create_test_codebase("<?php");
        let class_string = class_string_literal("Baz");
        let string = string_literal("foo");

        assert!(!can_be_identical(&codebase, &class_string, &string, false, false));
        assert!(!can_be_identical(&codebase, &string, &class_string, false, false));
    }

    #[test]
    fn literal_class_string_and_matching_literal_string_can_be_identical() {
        let codebase = create_test_codebase("<?php");
        let class_string = class_string_literal("Baz");
        let string = string_literal("Baz");

        assert!(can_be_identical(&codebase, &class_string, &string, false, false));
        assert!(can_be_identical(&codebase, &string, &class_string, false, false));
    }

    #[test]
    fn literal_class_string_and_literal_string_match_case_insensitively() {
        let codebase = create_test_codebase("<?php");
        let class_string = class_string_literal("Baz");
        let string = string_literal("bAZ");

        assert!(can_be_identical(&codebase, &class_string, &string, false, false));
        assert!(can_be_identical(&codebase, &string, &class_string, false, false));
    }

    #[test]
    fn literal_class_string_and_general_string_can_be_identical() {
        let codebase = create_test_codebase("<?php");
        let class_string = class_string_literal("Baz");
        let string = general_string();

        assert!(can_be_identical(&codebase, &class_string, &string, false, false));
        assert!(can_be_identical(&codebase, &string, &class_string, false, false));
    }

    #[test]
    fn any_class_string_and_literal_string_can_be_identical() {
        let codebase = create_test_codebase("<?php");
        let class_string = class_string_any();
        let string = string_literal("foo");

        assert!(can_be_identical(&codebase, &class_string, &string, false, false));
        assert!(can_be_identical(&codebase, &string, &class_string, false, false));
    }

    #[test]
    fn aliases_of_aliases_are_compared_member_by_member() {
        let codebase = create_test_codebase(
            "<?php
            /**
             * @psalm-type A = B|C
             * @psalm-type B = int
             * @psalm-type C = string
             */
            final class Foo {}
            ",
        );
        let alias = TAtomic::Alias(TAlias::new(ascii_lowercase_word(b"foo"), word("A")));
        let int = TAtomic::Scalar(TScalar::int());
        let string = general_string();

        for _ in 0..2 {
            assert!(is_contained_by(&codebase, &string, &alias, false, &mut ComparisonResult::new()));
            assert!(!is_contained_by(&codebase, &alias, &int, false, &mut ComparisonResult::new()));
        }
    }
}
