use mago_allocator::Arena;
use std::collections::BTreeMap;
use std::sync::Arc;

use mago_codex::assertion::Assertion;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::derived::TDerived;
use mago_codex::ttype::atomic::derived::intersection::TDerivedIntersection;
use mago_codex::ttype::atomic::mixed::truthiness::TMixedTruthiness;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::atomic::resource::TResource;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::bool::TBool;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_arraykey;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_null;
use mago_codex::ttype::get_undefined_null;
use mago_codex::ttype::intersect_union_types;
use mago_codex::ttype::union::TUnion;
use mago_span::Span;
use mago_word::Word;
use mago_word::ascii_lowercase_word;
use mago_word::word;

use crate::reconciler::Context;
use crate::reconciler::map_generic_constraint;
use crate::reconciler::negated_assertion_reconciler;
use crate::reconciler::simple_assertion_reconciler::get_acceptable_type;
use crate::reconciler::simple_assertion_reconciler::get_callable_array_shape;
use crate::reconciler::simple_assertion_reconciler::intersect_null;
use crate::reconciler::simple_assertion_reconciler::reconcile_non_empty_countable;
use crate::reconciler::trigger_issue_for_impossible;

pub(crate) fn reconcile<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    span: Option<&Span>,
    negated: bool,
) -> Option<TUnion>
where
    A: Arena,
{
    let assertion_type = assertion.get_type();

    if let Some(assertion_type) = assertion_type {
        // `mixed is not T` -> `mixed`, unless `T` is null,
        // in which case it becomes `nonnull`
        if existing_var_type.is_mixed() && !assertion_type.is_null() {
            return Some(existing_var_type.clone());
        }

        match assertion_type {
            TAtomic::Scalar(TScalar::Generic)
                if !assertion.has_equality()
                    && existing_var_type
                        .types
                        .iter()
                        .any(|atomic| matches!(atomic, TAtomic::Callable(callable) if !callable.is_closure())) =>
            {
                let callables_split = TUnion::from_vec(
                    existing_var_type
                        .types
                        .iter()
                        .flat_map(|atomic| match atomic {
                            TAtomic::Callable(callable) if !callable.is_closure() => {
                                vec![get_callable_array(atomic), get_callable_object(atomic)]
                            }
                            other => vec![other.clone()],
                        })
                        .collect(),
                );

                return Some(negated_assertion_reconciler::reconcile(
                    context,
                    assertion,
                    &callables_split,
                    None,
                    callables_split.get_id(),
                    None,
                    negated,
                ));
            }
            TAtomic::Object(TObject::Any) => {
                return Some(subtract_object(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                ));
            }
            TAtomic::Object(TObject::HasMethod(has_method)) => {
                return Some(subtract_has_method(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    has_method.method,
                    negated,
                    span,
                ));
            }
            TAtomic::Object(TObject::HasProperty(_)) => {
                return Some(existing_var_type.clone());
            }
            TAtomic::Object(TObject::Named(subtracting_named))
                if existing_var_type
                    .types
                    .iter()
                    .filter_map(|existing_atomic| match existing_atomic {
                        TAtomic::Object(TObject::Named(existing_named)) => Some(&existing_named.name),
                        _ => None,
                    })
                    .filter_map(|existing_class| {
                        if context.codebase.is_instance_of(subtracting_named.name.as_bytes(), existing_class.as_bytes())
                        {
                            context.codebase.get_class_like(existing_class.as_bytes())
                        } else {
                            None
                        }
                    })
                    .any(|parent_class| {
                        parent_class.permitted_inheritors.as_ref().is_some_and(|permitted_inheritors| {
                            permitted_inheritors.contains(&ascii_lowercase_word(subtracting_named.name.as_bytes()))
                        })
                    }) =>
            {
                return Some(subtract_object(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                ));
            }
            TAtomic::Scalar(TScalar::Bool(bool)) if bool.is_general() => {
                return Some(subtract_bool(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                ));
            }
            TAtomic::Scalar(TScalar::Float(
                removed @ (TFloat::Finite
                | TFloat::PositiveInfinite
                | TFloat::NegativeInfinite
                | TFloat::Nan
                | TFloat::Literal(_)),
            )) if !assertion.has_equality() => {
                return Some(subtract_float_part(context, assertion, existing_var_type, key, negated, span, *removed));
            }
            TAtomic::Scalar(TScalar::Float(TFloat::Float)) => {
                return Some(subtract_float(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                ));
            }
            TAtomic::Scalar(TScalar::Integer(integer_to_subtract)) => {
                return Some(subtract_int(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                    integer_to_subtract,
                ));
            }
            TAtomic::Scalar(TScalar::String(string)) if string.is_boring() => {
                return Some(subtract_string(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                ));
            }
            TAtomic::Scalar(TScalar::ArrayKey) => {
                return Some(subtract_arraykey(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                ));
            }
            TAtomic::Scalar(TScalar::Numeric) => {
                return Some(subtract_numeric(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                ));
            }
            TAtomic::Array(array) if array.is_empty() && matches!(assertion, Assertion::IsNotIdentical(_)) => {
                return Some(reconcile_non_empty_countable(context, assertion, existing_var_type, key, negated, span));
            }
            TAtomic::Array(TArray::List(_)) => {
                return Some(subtract_list_array(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                ));
            }
            TAtomic::Array(TArray::Keyed(TKeyedArray { known_items: None, parameters: Some(parameters), .. }))
                if parameters.0.is_placeholder() && parameters.1.is_placeholder() =>
            {
                return Some(subtract_keyed_array(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                ));
            }
            TAtomic::Null => {
                return Some(subtract_null(context, assertion, existing_var_type, key, negated, span));
            }
            TAtomic::Resource(resource_to_subtract) => {
                return Some(subtract_resource(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    *resource_to_subtract,
                ));
            }
            TAtomic::Mixed(mixed) if mixed.is_non_null() => {
                return Some(intersect_null(context, assertion, existing_var_type, key, negated, span));
            }
            TAtomic::Scalar(TScalar::Bool(bool)) if bool.value.is_some() => {
                return Some(subtract_bool_literal(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                    bool.value == Some(false),
                ));
            }
            _ => (),
        }
    }

    match assertion {
        Assertion::Falsy | Assertion::Empty => {
            Some(reconcile_falsy_or_empty(context, assertion, existing_var_type, key, negated, span))
        }
        Assertion::IsNotIsset => Some(reconcile_not_isset(existing_var_type, key)),
        Assertion::ArrayKeyDoesNotExist => Some(get_undefined_null()),
        Assertion::DoesNotHaveArrayKey(key_name) => {
            Some(reconcile_no_array_key(context, assertion, existing_var_type, key, span, key_name, negated))
        }
        Assertion::DoesNotHaveNonnullEntryForKey(key_name) => {
            Some(reconcile_no_nonnull_entry_for_key(existing_var_type, key_name))
        }
        Assertion::NotInArray(typed_value) => {
            Some(reconcile_not_in_array(context, assertion, existing_var_type, key, negated, span, typed_value))
        }
        Assertion::EmptyCountable => {
            Some(reconcile_empty_countable(context, assertion, existing_var_type, key, negated, span))
        }
        Assertion::DoesNotHaveExactCount(count) => {
            Some(reconcile_not_exactly_countable(context, assertion, existing_var_type, key, negated, span, *count))
        }
        Assertion::DoesNotHasAtLeastCount(count) => {
            Some(reconcile_countable_below(context, assertion, existing_var_type, key, negated, span, *count))
        }
        Assertion::NotCountable(_) => {
            let mut atomics = vec![];
            for existing_atomic in existing_var_type.types.as_ref() {
                match existing_atomic {
                    TAtomic::Array(_) => {}
                    TAtomic::Iterable(iterable) => {
                        let mut traversable = TNamedObject::new(word("Traversable")).with_type_parameters(Some(vec![
                            (*iterable.key_type).clone(),
                            (*iterable.value_type).clone(),
                        ]));

                        if let Some(intersections) = iterable.get_intersection_types() {
                            for intersection in intersections.iter().cloned() {
                                traversable.add_intersection_type(intersection);
                            }
                        }

                        atomics.push(TAtomic::Object(TObject::Named(traversable)));
                    }
                    _ => {
                        atomics.push(existing_atomic.clone());
                    }
                }
            }

            let new_var_type = existing_var_type.clone_with_types(atomics);
            if new_var_type.types.is_empty() {
                return Some(get_never());
            }

            Some(new_var_type)
        }
        _ => None,
    }
}

fn subtract_object<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return existing_var_type.clone();
    }

    let mut did_remove_type = false;

    let mut new_var_type = existing_var_type.clone();

    let existing_var_types = std::mem::take(new_var_type.types.to_mut());

    let mut acceptable_types = vec![];

    // Get the type being subtracted from the assertion
    let type_to_subtract = assertion.get_type();

    for atomic in existing_var_types {
        if let TAtomic::GenericParameter(generic_parameter) = &atomic {
            if !is_equality && !generic_parameter.constraint.is_mixed() {
                if let Some(atomic) = map_generic_constraint(generic_parameter, |constraint| {
                    subtract_object(context, assertion, constraint, None, false, None, is_equality)
                }) {
                    acceptable_types.push(atomic);
                }
            } else {
                acceptable_types.push(atomic);
            }

            did_remove_type = true;
        } else if let TAtomic::Iterable(iterable) = &atomic
            && !is_equality
            && !iterable.has_intersection_types()
            && matches!(type_to_subtract, Some(TAtomic::Object(TObject::Any)))
        {
            did_remove_type = true;

            let key_type = if iterable.key_type.is_always_array_key(false) {
                Arc::clone(&iterable.key_type)
            } else {
                Arc::new(get_arraykey())
            };

            acceptable_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray::new_with_parameters(
                key_type,
                Arc::clone(&iterable.value_type),
            ))));
        } else if let TAtomic::Callable(callable) = &atomic
            && !is_equality
            && matches!(type_to_subtract, Some(TAtomic::Object(TObject::Any)))
        {
            did_remove_type = true;
            if !callable.is_closure() {
                acceptable_types.push(get_callable_string(&atomic));
                acceptable_types.push(get_callable_array(&atomic));
            }
        } else if atomic.is_object_type() {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            } else if let TAtomic::Object(TObject::Named(existing_named)) = &atomic
                && let Some(TAtomic::Object(TObject::Named(subtracting_named))) = type_to_subtract
            {
                let lowercase_subtracting_name = ascii_lowercase_word(subtracting_named.get_name().as_bytes());

                if existing_named.get_name().as_bytes().eq_ignore_ascii_case(lowercase_subtracting_name.as_bytes()) {
                } else if let Some(existing_metadata) =
                    context.codebase.get_class_like(existing_named.get_name().as_bytes())
                    && let Some(permitted_inheritors) = &existing_metadata.permitted_inheritors
                    && context
                        .codebase
                        .is_instance_of(lowercase_subtracting_name.as_bytes(), existing_named.get_name().as_bytes())
                    && permitted_inheritors.contains(&lowercase_subtracting_name)
                {
                    let parent_type_params = existing_named.get_type_parameters();
                    acceptable_types.extend(
                        permitted_inheritors
                            .iter()
                            .filter(|inheritor| {
                                !inheritor.as_bytes().eq_ignore_ascii_case(lowercase_subtracting_name.as_bytes())
                                    && !context
                                        .codebase
                                        .is_instance_of(inheritor.as_bytes(), lowercase_subtracting_name.as_bytes())
                            })
                            .map(|inheritor| {
                                let child = TNamedObject::new(
                                    context
                                        .codebase
                                        .get_class_like(inheritor.as_bytes())
                                        .map_or(*inheritor, |m| m.original_name),
                                );

                                if let Some(type_params) = parent_type_params {
                                    child.with_type_parameters(Some(type_params.to_vec()))
                                } else {
                                    child
                                }
                            })
                            .map(TObject::Named)
                            .map(TAtomic::Object),
                    );

                    if existing_metadata.kind.is_class() && !existing_metadata.flags.is_abstract() {
                        acceptable_types.push(atomic);
                    }
                } else {
                    // Either not a sealed class, or we're subtracting something that's not in the permitted list,
                    // or this is a concrete class (not abstract/interface) - just keep it
                    acceptable_types.push(atomic);
                }
            }

            // Otherwise (no concrete subtracting class to compare against) the object atomic is dropped:
            // negating `is_object` removes every object branch from the union.
        } else if let TAtomic::Iterable(iterable) = &atomic
            && !is_equality
            && matches!(type_to_subtract, Some(TAtomic::Object(TObject::Any)))
        {
            // `iterable` is `array|Traversable`; removing the object part leaves the array part.
            did_remove_type = true;

            let key_type = if iterable.key_type.is_always_array_key(false) {
                Arc::clone(&iterable.key_type)
            } else {
                Arc::new(get_arraykey())
            };

            acceptable_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray::new_with_parameters(
                key_type,
                Arc::clone(&iterable.value_type),
            ))));
        } else {
            acceptable_types.push(atomic);
        }
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

fn subtract_has_method<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    method_name: Word,
    negated: bool,
    span: Option<&Span>,
) -> TUnion
where
    A: Arena,
{
    let mut did_remove_type = false;
    let mut acceptable_types = vec![];

    for atomic in existing_var_type.types.as_ref() {
        let class_name = match atomic {
            TAtomic::Object(TObject::Named(named_object)) => named_object.name,
            TAtomic::Object(TObject::Enum(enum_object)) => enum_object.name,
            _ => {
                did_remove_type = true;
                acceptable_types.push(atomic.clone());
                continue;
            }
        };

        if context
            .codebase
            .get_declaring_method(class_name.as_bytes(), method_name.as_bytes())
            .is_some_and(|method| !method.flags.is_magic_method())
        {
            did_remove_type = true;
            continue;
        }

        if !context.codebase.get_class_like(class_name.as_bytes()).is_some_and(|m| m.flags.is_final()) {
            did_remove_type = true;
        }

        acceptable_types.push(atomic.clone());
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        existing_var_type.clone(),
    )
}

fn subtract_list_array<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return existing_var_type.clone();
    }

    let mut did_remove_type = false;
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    let assertion_type = assertion.get_type();
    let list_to_subtract = if let Some(TAtomic::Array(TArray::List(list))) = assertion_type
        && list.element_type.is_never()
        && list.known_elements.is_some()
    {
        Some(list)
    } else {
        None
    };

    for atomic in new_var_type.types.to_mut().drain(..) {
        if let TAtomic::GenericParameter(generic_parameter) = &atomic {
            if !is_equality && !generic_parameter.constraint.is_mixed() {
                if let Some(atomic) = map_generic_constraint(generic_parameter, |constraint| {
                    subtract_list_array(context, assertion, constraint, None, false, None, is_equality)
                }) {
                    acceptable_types.push(atomic);
                }
            } else {
                acceptable_types.push(atomic);
            }

            did_remove_type = true;
        } else if let TAtomic::Array(TArray::List(existing_list)) = &atomic
            && existing_list.element_type.is_never()
            && existing_list.known_elements.is_some()
        {
            did_remove_type = true;

            if let Some(list_to_subtract) = list_to_subtract {
                if let Some(subtracted_lists) = subtract_list_elements(existing_list, list_to_subtract) {
                    for subtracted_list in subtracted_lists {
                        acceptable_types.push(TAtomic::Array(TArray::List(subtracted_list)));
                    }
                } else {
                    acceptable_types.push(atomic);
                }
            } else {
                acceptable_types.push(atomic);
            }
        } else if let TAtomic::Array(TArray::Keyed(_)) = atomic {
            did_remove_type = true;
            acceptable_types.push(atomic);
        } else {
            acceptable_types.push(atomic);
        }
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

fn subtract_keyed_array<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return existing_var_type.clone();
    }

    let mut did_remove_type = false;
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    for atomic in new_var_type.types.to_mut().drain(..) {
        if let TAtomic::GenericParameter(generic_parameter) = &atomic {
            if !is_equality && !generic_parameter.constraint.is_mixed() {
                if let Some(atomic) = map_generic_constraint(generic_parameter, |constraint| {
                    subtract_keyed_array(context, assertion, constraint, None, false, None, is_equality)
                }) {
                    acceptable_types.push(atomic);
                }
            } else {
                acceptable_types.push(atomic);
            }

            did_remove_type = true;
        } else if let TAtomic::Array(TArray::Keyed(_)) = atomic {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            }
        } else if let TAtomic::Callable(callable) = &atomic
            && !is_equality
            && !callable.is_closure()
        {
            did_remove_type = true;
            acceptable_types.push(get_callable_string(&atomic));
            acceptable_types.push(get_callable_object(&atomic));
        } else {
            acceptable_types.push(atomic);
        }
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

fn subtract_string<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return existing_var_type.clone();
    }

    let mut did_remove_type = false;
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    for atomic in new_var_type.types.to_mut().drain(..) {
        if let TAtomic::GenericParameter(generic_parameter) = &atomic {
            did_remove_type = true;

            if !is_equality && !generic_parameter.constraint.is_mixed() {
                if let Some(atomic) = map_generic_constraint(generic_parameter, |constraint| {
                    subtract_string(context, assertion, constraint, None, false, None, is_equality)
                }) {
                    acceptable_types.push(atomic);
                }
            } else {
                acceptable_types.push(atomic);
            }
        } else if atomic == TAtomic::Scalar(TScalar::ArrayKey) {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            } else {
                acceptable_types.push(TAtomic::Scalar(TScalar::int()));
            }
        } else if atomic == TAtomic::Scalar(TScalar::Generic) {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            } else {
                acceptable_types.push(TAtomic::Scalar(TScalar::int()));
                acceptable_types.push(TAtomic::Scalar(TScalar::float()));
                acceptable_types.push(TAtomic::Scalar(TScalar::bool()));
            }
        } else if let TAtomic::Callable(callable) = &atomic
            && !is_equality
            && !callable.is_closure()
        {
            did_remove_type = true;
            acceptable_types.push(get_callable_array(&atomic));
            acceptable_types.push(get_callable_object(&atomic));
        } else if atomic.is_any_string()
            || matches!(&atomic, TAtomic::Derived(TDerived::Intersection(intersection))
                if intersection.get_base_type().types.iter().all(TAtomic::is_any_string))
        {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            }
        } else if atomic == TAtomic::Scalar(TScalar::Numeric) {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            } else {
                acceptable_types.push(TAtomic::Scalar(TScalar::int()));
                acceptable_types.push(TAtomic::Scalar(TScalar::float()));
            }
        } else {
            acceptable_types.push(atomic);
        }
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

fn subtract_numeric<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return existing_var_type.clone();
    }

    let mut did_remove_type = false;
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    for atomic in new_var_type.types.to_mut().drain(..) {
        if let TAtomic::GenericParameter(generic_parameter) = &atomic {
            did_remove_type = true;

            if !is_equality && !generic_parameter.constraint.is_mixed() {
                if let Some(atomic) = map_generic_constraint(generic_parameter, |constraint| {
                    subtract_numeric(context, assertion, constraint, None, false, None, is_equality)
                }) {
                    acceptable_types.push(atomic);
                }
            } else {
                acceptable_types.push(atomic);
            }
        } else if atomic == TAtomic::Scalar(TScalar::ArrayKey) {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            } else {
                acceptable_types.push(TAtomic::Scalar(TScalar::string()));
            }
        } else if atomic == TAtomic::Scalar(TScalar::Generic) {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            } else {
                acceptable_types.push(TAtomic::Scalar(TScalar::string()));
                acceptable_types.push(TAtomic::Scalar(TScalar::bool()));
            }
        } else if atomic == TAtomic::Scalar(TScalar::Numeric) {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            }
        } else if let TAtomic::Scalar(TScalar::Integer(_)) = atomic {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            }
        } else if let TAtomic::Scalar(TScalar::Float(_)) = atomic {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            }
        } else if let TAtomic::Scalar(TScalar::String(existing_string)) = &atomic {
            if existing_string.is_numeric {
                did_remove_type = true;

                if is_equality {
                    acceptable_types.push(atomic);
                }
            } else {
                did_remove_type = true;
                acceptable_types.push(atomic);
            }
        } else {
            acceptable_types.push(atomic);
        }
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

fn subtract_int<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
    integer_to_subtract: &TInteger,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return existing_var_type.clone();
    }

    let mut did_remove_type = false;
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    for atomic in new_var_type.types.to_mut().drain(..) {
        if let TAtomic::GenericParameter(generic_parameter) = &atomic {
            did_remove_type = true;

            if !is_equality && !generic_parameter.constraint.is_mixed() {
                if let Some(atomic) = map_generic_constraint(generic_parameter, |constraint| {
                    subtract_int(context, assertion, constraint, None, false, None, is_equality, integer_to_subtract)
                }) {
                    acceptable_types.push(atomic);
                }
            } else {
                acceptable_types.push(atomic);
            }
        } else if atomic == TAtomic::Scalar(TScalar::ArrayKey) {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            } else {
                acceptable_types.push(TAtomic::Scalar(TScalar::string()));
            }
        } else if atomic == TAtomic::Scalar(TScalar::Generic) {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            } else {
                acceptable_types.push(TAtomic::Scalar(TScalar::string()));
                acceptable_types.push(TAtomic::Scalar(TScalar::float()));
                acceptable_types.push(TAtomic::Scalar(TScalar::bool()));
            }
        } else if atomic == TAtomic::Scalar(TScalar::Numeric) && matches!(integer_to_subtract, TInteger::Unspecified) {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            } else {
                acceptable_types.push(TAtomic::Scalar(TScalar::float()));
                acceptable_types.push(TAtomic::Scalar(TScalar::numeric_string()));
            }
        } else if let TAtomic::Scalar(TScalar::Integer(existing_integer)) = atomic {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            } else {
                acceptable_types.extend(
                    existing_integer
                        .difference(*integer_to_subtract, false)
                        .into_iter()
                        .map(|i| TAtomic::Scalar(TScalar::Integer(i))),
                );
            }
        } else if atomic.is_int() {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            }
        } else {
            acceptable_types.push(atomic);
        }
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

fn subtract_float<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return existing_var_type.clone();
    }

    let mut did_remove_type = false;
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    for atomic in new_var_type.types.to_mut().drain(..) {
        if let TAtomic::GenericParameter(generic_parameter) = &atomic {
            if !is_equality && !generic_parameter.constraint.is_mixed() {
                if let Some(new_atomic) = map_generic_constraint(generic_parameter, |constraint| {
                    subtract_float(context, assertion, constraint, None, false, None, is_equality)
                }) {
                    acceptable_types.push(new_atomic);
                }
            } else {
                acceptable_types.push(atomic);
            }

            did_remove_type = true;
        } else if atomic == TAtomic::Scalar(TScalar::Generic) {
            if is_equality {
                acceptable_types.push(atomic);
            } else {
                acceptable_types.push(TAtomic::Scalar(TScalar::string()));
                acceptable_types.push(TAtomic::Scalar(TScalar::int()));
                acceptable_types.push(TAtomic::Scalar(TScalar::bool()));
            }

            did_remove_type = true;
        } else if atomic == TAtomic::Scalar(TScalar::Numeric) {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            } else {
                acceptable_types.push(TAtomic::Scalar(TScalar::int()));
                acceptable_types.push(TAtomic::Scalar(TScalar::numeric_string()));
            }
        } else if let TAtomic::Scalar(TScalar::Float(_)) = atomic {
            did_remove_type = true;

            if is_equality {
                acceptable_types.push(atomic);
            }
        } else {
            acceptable_types.push(atomic);
        }
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

/// Removes `finite-float` or a float literal from a type, splitting `float` into `finite-float`, `INF`, `-INF`
/// and `NAN` as needed (the else branch of `is_finite()`, `is_nan()` or `is_infinite()`).
fn subtract_float_part<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    removed: TFloat,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return existing_var_type.clone();
    }

    let mut did_remove_type = false;
    let mut acceptable_types = vec![];
    for atomic in existing_var_type.types.iter() {
        match atomic {
            TAtomic::Scalar(TScalar::Float(float)) => {
                let remaining = float.without(removed);
                did_remove_type |= remaining.as_slice() != [*float];
                acceptable_types.extend(remaining.into_iter().map(|float| TAtomic::Scalar(TScalar::Float(float))));
            }
            TAtomic::GenericParameter(generic_parameter) if !generic_parameter.constraint.is_mixed() => {
                did_remove_type = true;
                if let Some(new_atomic) = map_generic_constraint(generic_parameter, |constraint| {
                    subtract_float_part(context, assertion, constraint, None, false, None, removed)
                }) {
                    acceptable_types.push(new_atomic);
                }
            }
            TAtomic::Scalar(TScalar::Numeric | TScalar::Generic) | TAtomic::GenericParameter(_) => {
                did_remove_type = true;
                acceptable_types.push(atomic.clone());
            }
            TAtomic::Scalar(TScalar::String(string)) if string.is_numeric => {
                did_remove_type = true;
                acceptable_types.push(atomic.clone());
            }
            _ => acceptable_types.push(atomic.clone()),
        }
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        existing_var_type.clone(),
    )
}

fn subtract_arraykey<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return existing_var_type.clone();
    }

    let mut did_remove_type = false;
    let existing_var_types = existing_var_type.types.as_ref();
    let mut new_existing_var_type = existing_var_type.clone();

    for atomic in existing_var_types {
        if let TAtomic::GenericParameter(generic_parameter) = atomic {
            did_remove_type = true;

            if !is_equality
                && !generic_parameter.constraint.is_mixed()
                && let Some(new_atomic) = map_generic_constraint(generic_parameter, |constraint| {
                    subtract_arraykey(context, assertion, constraint, None, false, None, is_equality)
                })
            {
                new_existing_var_type.remove_type(atomic);
                new_existing_var_type.types.to_mut().push(new_atomic);
            }
        } else if matches!(atomic, TAtomic::Scalar(TScalar::Generic)) {
            if !is_equality {
                new_existing_var_type.remove_type(atomic);
                new_existing_var_type.types.to_mut().push(TAtomic::Scalar(TScalar::float()));
                new_existing_var_type.types.to_mut().push(TAtomic::Scalar(TScalar::bool()));
            }

            did_remove_type = true;
        } else if atomic.is_int() || atomic.is_any_string() || matches!(atomic, TAtomic::Scalar(TScalar::ArrayKey)) {
            did_remove_type = true;

            if !is_equality {
                new_existing_var_type.remove_type(atomic);
            }
        }
    }

    if (new_existing_var_type.types.is_empty() || !did_remove_type)
        && let Some(key) = key
        && let Some(pos) = span
    {
        let old_var_type_atom = existing_var_type.get_id();
        trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, !did_remove_type, negated, pos);
    }

    if new_existing_var_type.types.is_empty() {
        return get_never();
    }

    new_existing_var_type
}

fn subtract_bool<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return existing_var_type.clone();
    }

    let existing_var_types = existing_var_type.types.as_ref();
    let mut did_remove_type = false;
    let mut new_existing_var_type = existing_var_type.clone();

    for atomic in existing_var_types {
        if let TAtomic::GenericParameter(generic_parameter) = atomic {
            if !is_equality && !generic_parameter.constraint.is_mixed() {
                if let Some(new_atomic) = map_generic_constraint(generic_parameter, |constraint| {
                    subtract_bool(context, assertion, constraint, None, false, None, is_equality)
                }) {
                    new_existing_var_type.remove_type(atomic);
                    new_existing_var_type.types.to_mut().push(new_atomic);
                    did_remove_type = true;
                }
            } else {
                did_remove_type = true;
            }
        } else if matches!(atomic, TAtomic::Scalar(TScalar::Generic)) {
            if !is_equality {
                new_existing_var_type.remove_type(atomic);
                new_existing_var_type.types.to_mut().push(TAtomic::Scalar(TScalar::string()));
                new_existing_var_type.types.to_mut().push(TAtomic::Scalar(TScalar::int()));
                new_existing_var_type.types.to_mut().push(TAtomic::Scalar(TScalar::float()));
            }

            did_remove_type = true;
        } else if atomic.is_bool() {
            did_remove_type = true;

            if !is_equality {
                new_existing_var_type.remove_type(atomic);
            }
        }
    }

    if (new_existing_var_type.types.is_empty() || !did_remove_type)
        && let Some(key) = key
        && let Some(pos) = span
    {
        let old_var_type_atom = existing_var_type.get_id();
        trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, !did_remove_type, negated, pos);
    }

    if new_existing_var_type.types.is_empty() {
        return get_never();
    }

    new_existing_var_type
}

pub(crate) fn subtract_null<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
) -> TUnion
where
    A: Arena,
{
    let mut did_remove_type = false;
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    for atomic in new_var_type.types.to_mut().drain(..) {
        match atomic {
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;

                if let Some(atomic) = map_generic_constraint(&generic_parameter, |constraint| {
                    subtract_null(context, assertion, constraint, None, false, None)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable { .. } => {
                did_remove_type = true;
                acceptable_types.push(atomic);
            }
            TAtomic::Mixed(mixed) => {
                if mixed.is_non_null() {
                    acceptable_types.push(atomic);
                } else {
                    acceptable_types.push(TAtomic::Mixed(mixed.with_is_non_null(true)));
                    did_remove_type = true;
                }
            }
            TAtomic::Null => {
                did_remove_type = true;
            }
            _ => {
                acceptable_types.push(atomic);
            }
        }
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

pub(crate) fn subtract_resource<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    resource_to_subtract: TResource,
) -> TUnion
where
    A: Arena,
{
    let mut did_remove_type = false;
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    for atomic in new_var_type.types.to_mut().drain(..) {
        match atomic {
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;

                if let Some(atomic) = map_generic_constraint(&generic_parameter, |constraint| {
                    subtract_resource(context, assertion, constraint, None, false, None, resource_to_subtract)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Resource(existing_resource) => match (existing_resource.closed, resource_to_subtract.closed) {
                (Some(true), Some(true)) | (Some(false), Some(false)) | (_, None) => {
                    did_remove_type = true;
                }
                (None, Some(true)) => {
                    acceptable_types.push(TAtomic::Resource(TResource { closed: Some(false) }));
                    did_remove_type = true;
                }
                (None, Some(false)) => {
                    acceptable_types.push(TAtomic::Resource(TResource { closed: Some(true) }));
                    did_remove_type = true;
                }
                _ => {
                    acceptable_types.push(atomic);
                }
            },
            _ => {
                acceptable_types.push(atomic);
            }
        }
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

#[allow(clippy::too_many_arguments)]
fn subtract_bool_literal<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
    subtracted_is_false: bool,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return existing_var_type.clone();
    }

    let remaining_bool =
        if subtracted_is_false { TAtomic::Scalar(TScalar::r#true()) } else { TAtomic::Scalar(TScalar::r#false()) };

    let existing_var_types = existing_var_type.types.as_ref();
    let mut did_remove_type = false;
    let mut new_existing_var_type = existing_var_type.clone();

    for atomic in existing_var_types {
        match atomic {
            TAtomic::GenericParameter(generic_parameter) => {
                if !is_equality
                    && let Some(new_atomic) = map_generic_constraint(generic_parameter, |constraint| {
                        subtract_bool_literal(
                            context,
                            assertion,
                            constraint,
                            None,
                            false,
                            None,
                            is_equality,
                            subtracted_is_false,
                        )
                    })
                {
                    new_existing_var_type.remove_type(atomic);
                    new_existing_var_type.types.to_mut().push(new_atomic);
                } else {
                    did_remove_type = true;
                }
            }
            TAtomic::Scalar(TScalar::Generic) => {
                new_existing_var_type.remove_type(atomic);
                new_existing_var_type.types.to_mut().push(remaining_bool.clone());
                new_existing_var_type.types.to_mut().push(TAtomic::Scalar(TScalar::string()));
                new_existing_var_type.types.to_mut().push(TAtomic::Scalar(TScalar::int()));
                new_existing_var_type.types.to_mut().push(TAtomic::Scalar(TScalar::float()));
                did_remove_type = true;
            }
            TAtomic::Scalar(TScalar::Bool(bool)) if bool.is_general() => {
                new_existing_var_type.remove_type(atomic);
                new_existing_var_type.types.to_mut().push(remaining_bool.clone());
                did_remove_type = true;
            }
            TAtomic::Scalar(TScalar::Bool(bool)) if bool.value == Some(!subtracted_is_false) => {
                did_remove_type = true;
                new_existing_var_type.remove_type(atomic);
            }
            _ => {}
        }
    }

    if (new_existing_var_type.types.is_empty() || !did_remove_type)
        && let Some(key) = key
        && let Some(pos) = span
    {
        let old_var_type_atom = existing_var_type.get_id();
        trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, !did_remove_type, negated, pos);
    }

    if new_existing_var_type.types.is_empty() {
        return get_never();
    }

    new_existing_var_type
}

pub(crate) fn reconcile_falsy_or_empty<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
) -> TUnion
where
    A: Arena,
{
    let mut did_remove_type = existing_var_type.possibly_undefined_from_try();
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    let is_empty_assertion = matches!(assertion, Assertion::Empty);
    let possibly_undefined_from_try = new_var_type.possibly_undefined_from_try();

    for atomic in new_var_type.types.to_mut().drain(..) {
        if atomic.is_truthy() && !possibly_undefined_from_try {
            did_remove_type = true;
        } else if !atomic.is_falsy() {
            did_remove_type = true;

            match atomic {
                TAtomic::GenericParameter(generic_parameter) => {
                    if let Some(atomic) = map_generic_constraint(&generic_parameter, |constraint| {
                        reconcile_falsy_or_empty(context, assertion, constraint, None, false, None)
                    }) {
                        acceptable_types.push(atomic);
                    }
                }
                TAtomic::Variable { .. } => {
                    acceptable_types.push(atomic);
                }
                TAtomic::Array(TArray::List(_)) => {
                    acceptable_types.push(TAtomic::Array(TArray::List(TList::new(Arc::new(get_never())))));
                }
                TAtomic::Array(TArray::Keyed(_)) => {
                    acceptable_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray::new())));
                }
                TAtomic::Mixed(mixed) => {
                    if is_empty_assertion {
                        acceptable_types.push(TAtomic::Mixed(mixed.as_empty()));
                    } else {
                        acceptable_types.push(TAtomic::Mixed(mixed.with_truthiness(TMixedTruthiness::Falsy)));
                    }
                }
                TAtomic::Scalar(TScalar::Bool(bool)) if bool.is_general() => {
                    acceptable_types.push(TAtomic::Scalar(TScalar::r#false()));
                }
                TAtomic::Scalar(TScalar::String(s)) => {
                    if !s.is_non_empty {
                        acceptable_types.push(TAtomic::Scalar(TScalar::literal_string(word(""))));
                    }

                    if !is_empty_assertion {
                        acceptable_types.push(TAtomic::Scalar(TScalar::literal_string(word("0"))));
                    }
                }
                TAtomic::Scalar(TScalar::Integer(i)) => {
                    if i.contains(TInteger::Literal(0)) {
                        acceptable_types.push(TAtomic::Scalar(TScalar::literal_int(0)));
                    }
                }
                _ => {
                    acceptable_types.push(atomic);
                }
            }
        } else {
            acceptable_types.push(atomic);
        }
    }

    new_var_type.set_possibly_undefined_from_try(false);

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

fn reconcile_not_isset(existing_var_type: &TUnion, key: Option<&[u8]>) -> TUnion {
    if existing_var_type.possibly_undefined() || existing_var_type.possibly_undefined_from_try() {
        if let Some(key) = key
            && memchr::memchr(b'[', key).is_none()
            && memchr::memmem::find(key, b"->").is_some()
            && !existing_var_type.can_be_null()
            && !existing_var_type.is_mixed()
        {
            return existing_var_type.clone();
        }

        return get_undefined_null();
    }

    if existing_var_type.can_be_null() {
        return get_null();
    }

    if key.is_some() && (!existing_var_type.is_mixed() || existing_var_type.is_always_truthy()) {
        return get_never();
    }

    get_undefined_null()
}

fn reconcile_empty_countable<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
) -> TUnion
where
    A: Arena,
{
    let mut did_remove_type = existing_var_type.possibly_undefined_from_try();
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    for atomic in new_var_type.types.to_mut().drain(..) {
        if let TAtomic::Array(TArray::List(_)) = atomic {
            did_remove_type = true;

            if !atomic.is_truthy() {
                acceptable_types.push(TAtomic::Array(TArray::List(TList::new(Arc::new(get_never())))));
            }
        } else if let TAtomic::Array(TArray::Keyed(_)) = atomic {
            did_remove_type = true;

            if !atomic.is_truthy() {
                acceptable_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray::new())));
            }
        } else if let TAtomic::Mixed(mixed) = atomic {
            did_remove_type = true;

            if !mixed.is_truthy() {
                acceptable_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray::new())));
            }

            acceptable_types.push(TAtomic::Object(TObject::Named(TNamedObject::new(word("Countable")))));
        } else {
            did_remove_type |= matches!(atomic, TAtomic::Object(_));
            acceptable_types.push(atomic);
        }
    }

    new_var_type.set_possibly_undefined_from_try(false);

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

fn reconcile_not_exactly_countable<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    count: usize,
) -> TUnion
where
    A: Arena,
{
    let mut did_remove_type = existing_var_type.possibly_undefined_from_try();
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    for mut atomic in new_var_type.types.to_mut().drain(..) {
        if let TAtomic::Array(array) = &mut atomic
            && let Some(maximum_size) = get_sealed_size(array)
            && maximum_size == count
        {
            did_remove_type = true;
            if array.get_minimum_size() == count {
                continue;
            }

            if let TArray::List(list) = array
                && let Some(known_elements) = list.known_elements.as_mut()
            {
                Arc::make_mut(known_elements).remove(&(count - 1));
            }
        }

        if let TAtomic::Array(TArray::List(TList { known_count, .. })) = atomic {
            if let Some(known_count) = &known_count {
                if *known_count == count {
                    did_remove_type = true;
                    continue;
                }
            } else if !atomic.is_falsy() {
                did_remove_type = true;
            }

            // A list whose required items number `count` has one more when its count is not `count`.
            if let TAtomic::Array(TArray::List(list)) = &mut atomic
                && let Some(known_elements) = list.known_elements.as_mut()
                && known_elements.values().take_while(|(optional, _)| !optional).count() == count
            {
                match Arc::make_mut(known_elements).get_mut(&count) {
                    Some((optional, _)) => {
                        *optional = false;
                        list.non_empty = true;
                    }
                    None if list.element_type.is_never() => continue,
                    None => {}
                }
            }
        } else if atomic.is_keyed_array() && !atomic.is_false() {
            did_remove_type = true;
        }

        acceptable_types.push(atomic);
    }

    new_var_type.set_possibly_undefined_from_try(false);

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

fn reconcile_countable_below<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    count: usize,
) -> TUnion
where
    A: Arena,
{
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    for mut atomic in new_var_type.types.to_mut().drain(..) {
        if let TAtomic::Array(array) = &mut atomic {
            if array.get_minimum_size() >= count {
                continue;
            }

            if let TArray::List(list) = array
                && let Some(known_elements) = list.known_elements.as_mut()
                && known_elements.keys().any(|index| index + 1 >= count)
            {
                Arc::make_mut(known_elements).retain(|index, _| index + 1 < count);
                if known_elements.is_empty() {
                    list.known_elements = None;
                }
            }
        }

        acceptable_types.push(atomic);
    }

    get_acceptable_type(
        context,
        acceptable_types,
        true,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        false,
        new_var_type,
    )
}

fn get_sealed_size(array: &TArray) -> Option<usize> {
    if !array.is_sealed() {
        return None;
    }

    Some(match array {
        TArray::Keyed(keyed) => keyed.known_items.as_ref().map_or(0, |items| items.len()),
        TArray::List(list) => list.known_elements.as_ref().map_or(0, |elements| elements.len()),
    })
}

fn reconcile_not_in_array<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    typed_value: &TUnion,
) -> TUnion
where
    A: Arena,
{
    let intersection = intersect_union_types(typed_value, existing_var_type, context.codebase);

    if intersection.is_some() {
        return existing_var_type.clone();
    }

    if let Some(key) = key
        && let Some(pos) = span
    {
        trigger_issue_for_impossible(context, existing_var_type.get_id(), key, assertion, true, negated, pos);
    }

    existing_var_type.clone()
}

fn reconcile_no_array_key<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    span: Option<&Span>,
    key_name: &ArrayKey,
    negated: bool,
) -> TUnion
where
    A: Arena,
{
    let mut did_remove_type = existing_var_type.possibly_undefined_from_try();
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    for mut atomic in new_var_type.types.to_mut().drain(..) {
        match &mut atomic {
            TAtomic::Array(TArray::Keyed(TKeyedArray { known_items, parameters, .. })) => {
                if let Some(known_items) = known_items {
                    if let Some(known_item) = known_items.get(key_name) {
                        if known_item.0 {
                            Arc::make_mut(known_items).remove(key_name);
                            did_remove_type = true;
                        } else {
                            did_remove_type = true;

                            continue;
                        }
                    } else if let Some((key_parameter, _)) = parameters
                        && union_comparator::can_expression_types_be_identical(
                            context.codebase,
                            &key_name.to_general_union(),
                            key_parameter,
                            false,
                            false,
                        )
                    {
                        did_remove_type = true;
                    }
                } else if let Some((key_parameter, _)) = parameters
                    && union_comparator::can_expression_types_be_identical(
                        context.codebase,
                        &key_name.to_general_union(),
                        key_parameter,
                        false,
                        false,
                    )
                {
                    did_remove_type = true;
                }

                acceptable_types.push(atomic);
            }
            TAtomic::Array(TArray::List(TList { known_elements, element_type, .. })) => {
                if let ArrayKey::Integer(i) = key_name {
                    if let Some(known_elements) = known_elements {
                        if let Some(known_element) = known_elements.get(&(*i as usize)) {
                            if known_element.0 {
                                Arc::make_mut(known_elements).remove(&(*i as usize));
                                did_remove_type = true;
                            }
                        } else if !element_type.is_never() {
                            did_remove_type = true;
                        }
                    } else if !element_type.is_never() {
                        did_remove_type = true;
                    }
                }

                acceptable_types.push(atomic);
            }
            TAtomic::GenericParameter(generic_parameter) => {
                if generic_parameter.constraint.is_mixed() {
                    acceptable_types.push(atomic);
                } else if let Some(atomic) = map_generic_constraint(generic_parameter, |constraint| {
                    reconcile_no_array_key(context, assertion, constraint, None, None, key_name, negated)
                }) {
                    acceptable_types.push(atomic);
                }

                did_remove_type = true;
            }
            TAtomic::Mixed(_) => {
                did_remove_type = true;
                acceptable_types.push(atomic);
            }
            TAtomic::Object(TObject::Named(_)) => {
                did_remove_type = true;
                acceptable_types.push(atomic);
            }
            _ => {
                did_remove_type = true;
            }
        }
    }

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        true,
        new_var_type,
    )
}

fn reconcile_no_nonnull_entry_for_key(existing_var_type: &TUnion, key_name: &ArrayKey) -> TUnion {
    let mut existing_var_type = existing_var_type.clone();

    for atomic in existing_var_type.types.to_mut() {
        if let TAtomic::Array(TArray::Keyed(TKeyedArray { known_items, .. })) = atomic {
            let mut all_known_items_removed = false;
            if let Some(known_items_inner) = known_items {
                if let Some(known_item) = Arc::make_mut(known_items_inner).remove(key_name) {
                    if !known_item.0 {
                        // impossible to not have this key
                        // todo emit issue
                    }

                    if known_items_inner.is_empty() {
                        all_known_items_removed = true;
                    }
                }
            }

            if all_known_items_removed {
                *known_items = None;
            }
        }
    }

    existing_var_type
}

/// Subtracts a specific list type from an existing list type by generating all possible
/// combinations and removing the specific combination being subtracted.
///
/// This function handles cases like `list{bool, bool} - list{true, true}` by:
///
/// 1. Expanding `list{bool, bool}` to all concrete combinations: `[true,true]`, `[true,false]`, `[false,true]`, `[false,false]`
/// 2. Removing the specific combination `[true,true]`
/// 3. Returning the remaining combinations as separate `TList` objects
///
/// # Arguments
///
/// * `existing_list` - The list type to subtract from (e.g., `list{bool, bool}`)
/// * `list_to_subtract` - The specific list type to subtract (e.g., `list{true, true}`)
///
/// # Returns
///
/// * `Some(Vec<TList>)` - Vector of remaining list combinations after subtraction
/// * `None` - If subtraction cannot be performed (e.g., different sizes or no known elements)
fn subtract_list_elements(existing_list: &TList, list_to_subtract: &TList) -> Option<Vec<TList>> {
    if let (Some(existing_elements), Some(subtract_elements)) =
        (&existing_list.known_elements, &list_to_subtract.known_elements)
    {
        let existing_size = existing_elements.len();
        let subtract_size = subtract_elements.len();

        if existing_size == subtract_size {
            let all_combinations = generate_all_combinations(existing_elements);

            let subtract_combination = extract_specific_combination(subtract_elements);

            let mut remaining_combinations: Vec<Vec<TAtomic>> = Vec::with_capacity(all_combinations.len());

            for current_combination in all_combinations {
                if !combinations_are_equal(&current_combination, &subtract_combination) {
                    remaining_combinations.push(current_combination);
                }
            }

            // Step 4: Convert remaining combinations to TList objects
            let mut result_lists = Vec::with_capacity(remaining_combinations.len());
            for atomic_combination in remaining_combinations {
                let mut known_elements = BTreeMap::new();
                for (element_index, atomic_type) in atomic_combination.into_iter().enumerate() {
                    let single_element_union = TUnion::from_atomic(atomic_type);
                    known_elements.insert(element_index, (false, single_element_union));
                }

                let mut result_list = TList::new(Arc::new(get_never()));
                result_list.known_elements = Some(known_elements.into());
                result_list.known_count = Some(existing_size);
                result_list.non_empty = existing_list.non_empty || existing_size > 0;
                if result_lists.iter().any(|existing_list| existing_list == &result_list) {
                    continue;
                }

                result_lists.push(result_list);
            }

            return Some(result_lists);
        }
    }

    // For other cases, fall back to the old behavior
    None
}

/// Generates all possible combinations from a list's elements by expanding union types
/// to their concrete atomic components.
///
/// For example, if given elements `[bool, bool]`, this will expand to:
/// `[[true, true], [true, false], [false, true], [false, false]]`
///
/// # Arguments
/// * `existing_elements` - Map of element positions to their union types
///
/// # Returns
/// * `Vec<Vec<TAtomic>>` - All possible combinations as vectors of atomic types
fn generate_all_combinations(existing_elements: &BTreeMap<usize, (bool, TUnion)>) -> Vec<Vec<TAtomic>> {
    let element_count = existing_elements.len();
    if element_count == 0 {
        return vec![];
    }

    // Extract and expand element types in order
    let mut element_types = Vec::with_capacity(element_count);
    for i in 0..element_count {
        if let Some((_, element_type)) = existing_elements.get(&i) {
            let expanded_atomics = expand_union_to_concrete_types(element_type);
            element_types.push(expanded_atomics);
        }
    }

    let expected_combinations = element_types.iter().map(std::vec::Vec::len).product::<usize>();
    let mut all_combinations = Vec::with_capacity(expected_combinations);

    // Generate cartesian product of all possible element combinations
    generate_cartesian_product(&element_types, 0, Vec::with_capacity(element_count), &mut all_combinations);

    all_combinations
}

/// Expands a union type to its concrete atomic components.
///
/// For example, a general `bool` type is expanded to `[true, false]`.
/// Other atomic types are kept as-is.
///
/// # Arguments
///
/// * `union_type` - The union type to expand
///
/// # Returns
///
/// * `Vec<TAtomic>` - Vector of concrete atomic types
fn expand_union_to_concrete_types(union_type: &TUnion) -> Vec<TAtomic> {
    let mut expanded_atomics = Vec::new();

    for atomic in union_type.types.as_ref() {
        match atomic {
            // General bool type expands to true and false
            TAtomic::Scalar(TScalar::Bool(bool_type)) if bool_type.value.is_none() => {
                expanded_atomics.push(TAtomic::Scalar(TScalar::Bool(TBool { value: Some(true) })));
                expanded_atomics.push(TAtomic::Scalar(TScalar::Bool(TBool { value: Some(false) })));
            }
            // For specific values or other types, keep as-is
            _ => expanded_atomics.push(atomic.clone()),
        }
    }

    expanded_atomics
}

/// Recursively generates the cartesian product of multiple sets of atomic types.
///
/// This is a helper function that builds all possible combinations by selecting
/// one element from each set and combining them.
///
/// # Arguments
/// * `element_types` - Array of sets, where each set contains possible atomic types for that position
/// * `current_index` - Current position being processed (for recursion)
/// * `current_combination` - Partial combination being built (for recursion)
/// * `result_combinations` - Output vector to store all complete combinations
fn generate_cartesian_product(
    element_types: &[Vec<TAtomic>],
    current_index: usize,
    current_combination: Vec<TAtomic>,
    result_combinations: &mut Vec<Vec<TAtomic>>,
) {
    if current_index >= element_types.len() {
        result_combinations.push(current_combination);
        return;
    }

    for atomic in &element_types[current_index] {
        let mut new_combination = current_combination.clone();
        new_combination.push(atomic.clone());

        generate_cartesian_product(element_types, current_index + 1, new_combination, result_combinations);
    }
}

/// Extracts the specific combination of atomic types from the elements to be subtracted.
///
/// This function assumes that each element in the subtract list contains exactly one
/// atomic type (i.e., specific values like `true` rather than union types like `bool`).
///
/// # Arguments
/// * `subtract_elements` - Map of element positions to their union types (should contain single atomics)
///
/// # Returns
/// * `Vec<TAtomic>` - Vector of atomic types representing the specific combination to subtract
fn extract_specific_combination(subtract_elements: &BTreeMap<usize, (bool, TUnion)>) -> Vec<TAtomic> {
    let element_count = subtract_elements.len();
    let mut combination = Vec::with_capacity(element_count);

    for i in 0..element_count {
        if let Some((_, element_type)) = subtract_elements.get(&i)
            && let Some(first_atomic) = element_type.types.as_ref().first()
        {
            combination.push(first_atomic.clone());
        }
    }

    combination
}

/// Checks if two combinations of atomic types are equal by comparing each element.
///
/// # Arguments
/// * `first_combination` - First combination to compare
/// * `second_combination` - Second combination to compare
///
/// # Returns
/// * `bool` - `true` if combinations are equal (same length and all elements match), `false` otherwise
fn combinations_are_equal(first_combination: &[TAtomic], second_combination: &[TAtomic]) -> bool {
    first_combination.len() == second_combination.len()
        && first_combination.iter().zip(second_combination.iter()).all(|(a, b)| a == b)
}

pub(super) fn get_callable_string(callable: &TAtomic) -> TAtomic {
    let mut intersection =
        TDerivedIntersection::new(TUnion::from_atomic(TAtomic::Scalar(TScalar::String(TString::callable()))));
    intersection.add_intersection_type(callable.clone());

    TAtomic::Derived(TDerived::Intersection(intersection))
}

pub(super) fn get_callable_object(callable: &TAtomic) -> TAtomic {
    let mut object = TAtomic::Object(TObject::new_has_method(word("__invoke")));
    object.add_intersection_type(callable.clone());

    object
}

fn get_callable_array(callable: &TAtomic) -> TAtomic {
    let mut intersection = TDerivedIntersection::new(TUnion::from_atomic(get_callable_array_shape()));
    intersection.add_intersection_type(callable.clone());

    TAtomic::Derived(TDerived::Intersection(intersection))
}
