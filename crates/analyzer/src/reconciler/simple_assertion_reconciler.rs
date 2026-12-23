use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use mago_allocator::Arena;
use mago_codex::assertion::Assertion;
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::keyed::TKeyedArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::derived::TDerived;
use mago_codex::ttype::atomic::derived::intersection::TDerivedIntersection;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::iterable::TIterable;
use mago_codex::ttype::atomic::mixed::truthiness::TMixedTruthiness;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::atomic::resource::TResource;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::bool::TBool;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeStringKind;
use mago_codex::ttype::atomic::scalar::float::TFloat;
use mago_codex::ttype::atomic::scalar::int::TInteger;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringCasing;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::atomic_comparator;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::get_arraykey;
use mago_codex::ttype::get_callable_array;
use mago_codex::ttype::get_callable_string;
use mago_codex::ttype::get_closed_resource;
use mago_codex::ttype::get_float;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_mixed_iterable;
use mago_codex::ttype::get_mixed_keyed_array;
use mago_codex::ttype::get_mixed_list;
use mago_codex::ttype::get_mixed_maybe_from_loop;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_non_empty_string;
use mago_codex::ttype::get_null;
use mago_codex::ttype::get_numeric;
use mago_codex::ttype::get_object;
use mago_codex::ttype::get_open_resource;
use mago_codex::ttype::get_resource;
use mago_codex::ttype::get_scalar;
use mago_codex::ttype::get_string_with_props;
use mago_codex::ttype::get_union_from_integer;
use mago_codex::ttype::intersect_union_types;
use mago_codex::ttype::shared::EMPTY_STRING_ATOMIC;
use mago_codex::ttype::shared::MIXED_KEYED_ARRAY_ATOMIC;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;
use mago_php_version::PHPVersion;
use mago_span::Span;
use mago_word::Word;
use mago_word::word;

use crate::assertion::is_int_range_bound;
use crate::intersect_simple;
use crate::reconciler::Context;
use crate::reconciler::map_concrete_generic_constraint;
use crate::reconciler::map_generic_constraint_or_else;
use crate::reconciler::refine_array_key;
use crate::reconciler::simple_negated_assertion_reconciler::reconcile_falsy_or_empty;
use crate::reconciler::simple_negated_assertion_reconciler::subtract_null;
use crate::reconciler::trigger_issue_for_impossible;

// This performs type intersections and more general reconciliations
pub(crate) fn reconcile<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    span: Option<&Span>,
    negated: bool,
    inside_loop: bool,
) -> Option<TUnion>
where
    A: Arena,
{
    if let Some(assertion_type) = assertion.get_type() {
        // `mixed is T` -> `T`, and a truthy `mixed` keeps its truthiness
        if existing_var_type.is_mixed() && (!assertion_type.is_null() || existing_var_type.can_be_null()) {
            // `method_exists()` also holds for the name of a class with that method.
            let asserted_type = if matches!(assertion_type, TAtomic::Object(TObject::HasMethod(_))) {
                TUnion::from_vec(vec![
                    assertion_type.clone(),
                    TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::class_string())),
                ])
            } else {
                wrap_atomic(assertion_type.clone())
            };
            if let [TAtomic::Mixed(mixed)] = existing_var_type.types.as_ref()
                && !assertion.has_equality()
            {
                if mixed.is_truthy() {
                    return Some(reconcile_truthy_or_non_empty(
                        context,
                        &Assertion::Truthy,
                        &asserted_type,
                        None,
                        false,
                        None,
                    ));
                }

                if mixed.is_falsy() {
                    return Some(reconcile_falsy_or_empty(
                        context,
                        &Assertion::Falsy,
                        &asserted_type,
                        None,
                        false,
                        None,
                    ));
                }
            }

            return Some(asserted_type);
        }

        match assertion_type {
            TAtomic::Scalar(TScalar::Generic) => {
                let existing_var_type = &callables_as_callable_strings(existing_var_type);

                return intersect_simple!(
                    TAtomic::Scalar(_),
                    TAtomic::Mixed(_),
                    context,
                    get_scalar(),
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                );
            }
            TAtomic::Null => {
                return Some(intersect_null(context, assertion, existing_var_type, key, negated, span));
            }
            TAtomic::Resource(resource_to_intersect) => {
                return Some(intersect_resource(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    *resource_to_intersect,
                ));
            }
            TAtomic::Mixed(mixed) if mixed.is_non_null() => {
                return Some(subtract_null(context, assertion, existing_var_type, key, !negated, span));
            }
            TAtomic::Object(TObject::Any) => {
                return Some(intersect_object(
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
                return Some(reconcile_has_method(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    has_method.method,
                    negated,
                    span,
                ));
            }
            TAtomic::Object(TObject::HasProperty(has_property)) => {
                return Some(reconcile_has_property(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    has_property.property,
                    negated,
                    span,
                ));
            }
            TAtomic::Iterable(TIterable { key_type, value_type, intersection_types: None })
                if (key_type.is_mixed() || key_type.is_array_key()) && value_type.is_mixed() =>
            {
                return Some(intersect_iterable(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                ));
            }
            TAtomic::Array(TArray::List(TList { known_elements: None, non_empty, element_type, .. }))
                if element_type.is_placeholder() || element_type.is_mixed() =>
            {
                return Some(intersect_array_list(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                    *non_empty,
                ));
            }
            TAtomic::Array(TArray::Keyed(TKeyedArray { known_items: None, parameters: Some(parameters), .. }))
                if (parameters.0.is_placeholder() || parameters.0.is_array_key())
                    && (parameters.1.is_placeholder() || parameters.1.is_mixed()) =>
            {
                return Some(intersect_keyed_array(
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
                return Some(intersect_arraykey(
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
                return Some(intersect_numeric(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                ));
            }
            TAtomic::Scalar(TScalar::String(str)) if str.is_general() => {
                return Some(intersect_string(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                    str.is_non_empty,
                    str.is_truthy,
                    str.is_numeric,
                    str.is_callable,
                    str.casing,
                ));
            }
            TAtomic::Scalar(TScalar::Bool(bool)) => {
                return Some(intersect_bool(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                    *bool,
                ));
            }
            TAtomic::Scalar(TScalar::Float(
                float @ (TFloat::Float
                | TFloat::Finite
                | TFloat::Nan
                | TFloat::PositiveInfinite
                | TFloat::NegativeInfinite),
            )) => {
                return Some(intersect_float(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                    float,
                ));
            }
            TAtomic::Scalar(TScalar::Integer(i)) if !i.is_literal() => {
                return Some(intersect_int(
                    context,
                    assertion,
                    existing_var_type,
                    key,
                    negated,
                    span,
                    assertion.has_equality(),
                    i,
                ));
            }
            _ => {}
        }
    }

    match assertion {
        Assertion::Any
        | Assertion::IsLessThanVariable(_)
        | Assertion::IsLessThanOrEqualVariable(_)
        | Assertion::IsGreaterThanVariable(_)
        | Assertion::IsGreaterThanOrEqualVariable(_) => Some(existing_var_type.clone()),
        Assertion::StringLengthLessThan(length) => Some(reconcile_string_length_less_than(existing_var_type, *length)),
        Assertion::StringLengthGreaterThanOrEqual(length) => {
            Some(reconcile_string_length_greater_than_or_equal(existing_var_type, *length))
        }
        Assertion::Truthy | Assertion::NonEmpty => {
            Some(reconcile_truthy_or_non_empty(context, assertion, existing_var_type, key, negated, span))
        }
        Assertion::IsEqualIsset | Assertion::IsIsset => {
            Some(reconcile_isset(context, assertion, existing_var_type, key, negated, span, inside_loop))
        }
        Assertion::HasStringArrayAccess => {
            Some(reconcile_array_access(context, assertion, existing_var_type, key, negated, span, false))
        }
        Assertion::HasIntOrStringArrayAccess => {
            Some(reconcile_array_access(context, assertion, existing_var_type, key, negated, span, true))
        }
        Assertion::ArrayKeyExists => {
            let mut existing_var_type = existing_var_type.clone();
            if existing_var_type.is_never() {
                existing_var_type = get_mixed_maybe_from_loop(inside_loop);
            }
            existing_var_type.set_possibly_undefined(false, None);
            existing_var_type.set_possibly_undefined_from_try(false);
            Some(existing_var_type)
        }
        Assertion::InArray(typed_value) => {
            Some(reconcile_in_array(context, assertion, existing_var_type, key, negated, span, typed_value))
        }
        Assertion::HasArrayKey(key_name) => {
            Some(reconcile_has_array_key(context, assertion, existing_var_type, key, key_name, negated, span))
        }
        Assertion::HasNonnullEntryForKey(key_name) => Some(reconcile_has_nonnull_entry_for_key(
            context,
            assertion,
            existing_var_type,
            key,
            key_name,
            negated,
            span,
        )),
        Assertion::NonEmptyCountable(_) => {
            Some(reconcile_non_empty_countable(context, assertion, existing_var_type, key, negated, span))
        }
        Assertion::HasExactCount(count) => Some(reconcile_countable_with_bound(
            context,
            assertion,
            existing_var_type,
            key,
            negated,
            span,
            *count,
            true,
        )),
        Assertion::HasAtLeastCount(count) => Some(reconcile_countable_with_bound(
            context,
            assertion,
            existing_var_type,
            key,
            negated,
            span,
            *count,
            false,
        )),
        Assertion::IsLessThan(value) | Assertion::IsLessThanFromBound(value) => Some(reconcile_integer_comparison(
            context,
            assertion,
            existing_var_type,
            key,
            negated,
            span,
            *value,
            true,
            false,
        )),
        Assertion::IsGreaterThan(value) | Assertion::IsGreaterThanFromBound(value) => {
            Some(reconcile_integer_comparison(
                context,
                assertion,
                existing_var_type,
                key,
                negated,
                span,
                *value,
                false,
                false,
            ))
        }
        Assertion::IsLessThanOrEqual(value) | Assertion::IsLessThanOrEqualFromBound(value) => Some(
            reconcile_integer_comparison(context, assertion, existing_var_type, key, negated, span, *value, true, true),
        ),
        Assertion::IsGreaterThanOrEqual(value) | Assertion::IsGreaterThanOrEqualFromBound(value) => {
            Some(reconcile_integer_comparison(
                context,
                assertion,
                existing_var_type,
                key,
                negated,
                span,
                *value,
                false,
                true,
            ))
        }
        Assertion::Countable => Some(reconcile_countable(context, assertion, existing_var_type, key, negated, span)),
        _ => None,
    }
}

fn reconcile_string_length_greater_than_or_equal(existing_var_type: &TUnion, length: i64) -> TUnion {
    if length <= 0 {
        return existing_var_type.clone();
    }

    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = Vec::new();

    for atomic in std::mem::take(new_var_type.types.to_mut()) {
        match atomic {
            TAtomic::Scalar(TScalar::String(mut string)) => {
                if string.is_empty() {
                    continue;
                }

                string.is_non_empty = true;
                acceptable_types.push(TAtomic::Scalar(TScalar::String(string)));
            }
            TAtomic::GenericParameter(generic_parameter) => {
                if let Some(atomic) = map_concrete_generic_constraint(&generic_parameter, |constraint| {
                    reconcile_string_length_greater_than_or_equal(constraint, length)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            atomic => acceptable_types.push(atomic),
        }
    }

    new_var_type.types = Cow::Owned(acceptable_types);
    new_var_type
}

fn reconcile_string_length_less_than(existing_var_type: &TUnion, length: i64) -> TUnion {
    if length != 1 {
        return existing_var_type.clone();
    }

    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = Vec::new();

    for atomic in std::mem::take(new_var_type.types.to_mut()) {
        match atomic {
            TAtomic::Scalar(TScalar::String(string)) => {
                if !string.is_non_empty && !string.is_truthy && (!string.is_known_literal() || string.is_empty()) {
                    acceptable_types.push(EMPTY_STRING_ATOMIC.clone());
                }
            }
            TAtomic::GenericParameter(generic_parameter) => {
                if let Some(atomic) = map_concrete_generic_constraint(&generic_parameter, |constraint| {
                    reconcile_string_length_less_than(constraint, length)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            atomic => acceptable_types.push(atomic),
        }
    }

    new_var_type.types = Cow::Owned(acceptable_types);
    new_var_type
}

pub(crate) fn intersect_null<A>(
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
    if existing_var_type.is_mixed() && existing_var_type.can_be_null() {
        return get_null();
    }

    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        match atomic {
            TAtomic::Null => {
                acceptable_types.push(TAtomic::Null);
            }
            TAtomic::Mixed(mixed) if !mixed.is_isset_from_loop() && (mixed.is_vanilla() || !mixed.is_non_null()) => {
                acceptable_types.push(TAtomic::Null);
                did_remove_type = true;
            }
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;
                if let Some(atomic) = map_generic_constraint_or_else(generic_parameter, get_null, |constraint| {
                    intersect_null(context, assertion, constraint, None, false, None)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable(_) => {
                if !existing_var_type.is_nullable() {
                    acceptable_types.push(atomic.clone());
                }

                did_remove_type = true;
            }
            TAtomic::Object(TObject::Named(named_object)) if !named_object.has_type_parameters() => {
                did_remove_type = true;
            }
            _ => {
                did_remove_type = true;
            }
        }
    }

    if (acceptable_types.is_empty() || !did_remove_type)
        && let Some(key) = key
        && let Some(span) = span
    {
        let old_var_type_atom = existing_var_type.get_id();

        trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, !did_remove_type, negated, span);
    }

    if !acceptable_types.is_empty() {
        return TUnion::from_vec(acceptable_types);
    }

    get_never()
}

pub(crate) fn intersect_resource<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    resource_to_intersection: TResource,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return match resource_to_intersection.closed {
            None => get_resource(),
            Some(true) => get_closed_resource(),
            Some(false) => get_open_resource(),
        };
    }

    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        match atomic {
            TAtomic::Resource(existing_resource) => match (existing_resource.closed, resource_to_intersection.closed) {
                (Some(true), Some(true)) | (Some(false), Some(false)) | (None | Some(_), None) => {
                    acceptable_types.push(TAtomic::Resource(*existing_resource));
                }
                (None, Some(true | false)) => {
                    did_remove_type = true;

                    acceptable_types.push(TAtomic::Resource(resource_to_intersection));
                }
                (Some(true), Some(false)) | (Some(false), Some(true)) => {
                    did_remove_type = true;
                }
            },
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;
                if let Some(atomic) = map_generic_constraint_or_else(
                    generic_parameter,
                    || TUnion::from_atomic(TAtomic::Resource(resource_to_intersection)),
                    |constraint| {
                        intersect_resource(context, assertion, constraint, None, false, None, resource_to_intersection)
                    },
                ) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Mixed(_) => {
                did_remove_type = true;
                acceptable_types.push(TAtomic::Resource(resource_to_intersection));
            }
            _ => {
                did_remove_type = true;
            }
        }
    }

    if (acceptable_types.is_empty() || !did_remove_type)
        && let Some(key) = key
        && let Some(span) = span
    {
        let old_var_type_atom = existing_var_type.get_id();

        trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, !did_remove_type, negated, span);
    }

    if !acceptable_types.is_empty() {
        return TUnion::from_vec(acceptable_types);
    }

    get_never()
}

fn intersect_object<A>(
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
        return get_object();
    }

    let mut object_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        if atomic.is_object_type() {
            object_types.push(atomic.clone());
        } else if let TAtomic::GenericParameter(generic_parameter) = atomic {
            did_remove_type = true;

            if let Some(atomic) = map_generic_constraint_or_else(generic_parameter, get_object, |constraint| {
                intersect_object(context, assertion, constraint, None, false, None, is_equality)
            }) {
                object_types.push(atomic);
            }
        } else if let TAtomic::Mixed(_) = atomic {
            did_remove_type = true;
            object_types.push(TAtomic::Object(TObject::Any));
        } else if let TAtomic::Iterable(iterable) = atomic {
            did_remove_type = true;

            object_types.push(TAtomic::Object(TObject::Named(
                TNamedObject::new(word("Traversable"))
                    .with_type_parameters(Some(vec![(*iterable.key_type).clone(), (*iterable.value_type).clone()])),
            )));
        } else if let TAtomic::Callable(_) = atomic {
            did_remove_type = true;

            let mut callable_object = TAtomic::Object(TObject::new_has_method(word("__invoke")));
            callable_object.add_intersection_type(atomic.clone());
            object_types.push(callable_object);
        } else if let TAtomic::Derived(TDerived::Intersection(intersection)) = atomic {
            let new_base =
                intersect_object(context, assertion, intersection.get_base_type(), None, false, None, is_equality);
            if !new_base.is_never() {
                if &new_base == intersection.get_base_type() {
                    object_types.push(atomic.clone());
                } else {
                    did_remove_type = true;
                    let mut new_intersection = TDerivedIntersection::new(new_base);
                    for it in intersection.get_intersection_types().unwrap_or_default() {
                        new_intersection.add_intersection_type(it.clone());
                    }
                    object_types.push(TAtomic::Derived(TDerived::Intersection(new_intersection)));
                }
            } else {
                did_remove_type = true;
            }
        } else {
            did_remove_type = true;
        }
    }

    if (object_types.is_empty() || (!did_remove_type && !is_equality))
        && let Some(key) = key
        && let Some(span) = span
    {
        let old_var_type_atom = existing_var_type.get_id();

        trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, !did_remove_type, negated, span);
    }

    if !object_types.is_empty() {
        return TUnion::from_vec(object_types);
    }

    get_never()
}

fn finalize<A>(
    context: &mut Context<'_, '_, A>,
    acceptable_types: Vec<TAtomic>,
    did_remove_type: bool,
    key: Option<&[u8]>,
    span: Option<&Span>,
    existing_var_type: &TUnion,
    assertion: &Assertion,
    negated: bool,
    is_equality: bool,
) -> TUnion
where
    A: Arena,
{
    if (acceptable_types.is_empty() || (!did_remove_type && !is_equality))
        && let Some(key) = key
        && let Some(span) = span
    {
        trigger_issue_for_impossible(
            context,
            existing_var_type.get_id(),
            key,
            assertion,
            !did_remove_type,
            negated,
            span,
        );
    }

    if !acceptable_types.is_empty() {
        return TUnion::from_vec(acceptable_types);
    }

    get_never()
}

fn intersect_iterable<A>(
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
        return get_mixed_iterable();
    }

    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        if atomic.is_array_or_traversable(context.codebase) {
            acceptable_types.push(atomic.clone());

            continue;
        }

        match atomic {
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;

                if let Some(atomic) =
                    map_generic_constraint_or_else(generic_parameter, get_mixed_iterable, |constraint| {
                        intersect_iterable(context, assertion, constraint, None, false, span, is_equality)
                    })
                {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable(_) => {
                acceptable_types.push(atomic.clone());
                did_remove_type = true;
            }
            TAtomic::Object(TObject::Any) => {
                did_remove_type = true;
                acceptable_types.push(TAtomic::Object(TObject::Named(TNamedObject::new(word("Traversable")))));
            }
            TAtomic::Object(TObject::Named(named_object))
                if context
                    .codebase
                    .get_class_like(named_object.name.as_bytes())
                    .is_some_and(|metadata| !metadata.flags.is_final() && !metadata.kind.is_enum()) =>
            {
                did_remove_type = true;
                let mut intersection = atomic.clone();
                intersection
                    .add_intersection_type(TAtomic::Object(TObject::Named(TNamedObject::new(word("Traversable")))));
                acceptable_types.push(intersection);
            }
            _ => {
                did_remove_type = true;
            }
        }
    }

    finalize(context, acceptable_types, did_remove_type, key, span, existing_var_type, assertion, negated, is_equality)
}

fn intersect_array_list<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
    is_non_empty: bool,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return wrap_atomic(if is_non_empty {
            TAtomic::Array(TArray::List(TList::new_non_empty(Arc::new(get_mixed()))))
        } else {
            TAtomic::Array(TArray::List(TList::new(Arc::new(get_mixed()))))
        });
    }

    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    'outer: for atomic in existing_var_type.types.as_ref() {
        match atomic {
            TAtomic::Array(TArray::Keyed(TKeyedArray { known_items, parameters, non_empty, known_non_list })) => {
                if *known_non_list {
                    did_remove_type = true;
                    continue;
                }

                if parameters.is_none()
                    && let Some(known_items) = known_items
                {
                    did_remove_type = true;
                    if let Some(list) = list_of_sealed_shape(known_items, is_non_empty || *non_empty) {
                        acceptable_types.push(list);
                    }

                    continue;
                }

                if let Some(known_items) = known_items {
                    for (k, (optional, _)) in known_items.iter() {
                        if *optional {
                            continue;
                        }
                        if !k.is_integer() {
                            did_remove_type = true;
                            continue 'outer;
                        }
                    }
                }

                let element_type = if let Some((key_parameter, value_parameter)) = parameters {
                    if !key_parameter.has_int() {
                        did_remove_type = true;
                        if !is_non_empty && !*non_empty && known_items.is_none() {
                            acceptable_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray::new())));
                        }

                        continue 'outer;
                    }

                    Arc::clone(value_parameter)
                } else {
                    Arc::new(get_mixed())
                };

                did_remove_type = true;
                acceptable_types.push(if is_non_empty || *non_empty {
                    TAtomic::Array(TArray::List(TList::new_non_empty(element_type)))
                } else {
                    TAtomic::Array(TArray::List(TList::new(element_type)))
                });
            }
            TAtomic::Array(TArray::List(list)) => {
                if is_non_empty && !list.non_empty {
                    did_remove_type = true;
                    let mut list = list.clone();
                    list.non_empty = true;
                    acceptable_types.push(TAtomic::Array(TArray::List(list)));
                } else {
                    acceptable_types.push(atomic.clone());
                }
            }
            TAtomic::Iterable(iterable) => {
                let element_type = iterable.get_value_type();

                acceptable_types.push(if is_non_empty {
                    TAtomic::Array(TArray::List(TList::new_non_empty(Arc::new(element_type.clone()))))
                } else {
                    TAtomic::Array(TArray::List(TList::new(Arc::new(element_type.clone()))))
                });
            }
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;

                if let Some(atomic) = map_generic_constraint_or_else(generic_parameter, get_mixed_list, |constraint| {
                    intersect_array_list(context, assertion, constraint, None, false, span, is_equality, is_non_empty)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable(_) => {
                acceptable_types.push(atomic.clone());
                did_remove_type = true;
            }
            TAtomic::Object(TObject::Named(_)) => {
                did_remove_type = true;
            }
            TAtomic::Callable(callable) => {
                did_remove_type = true;
                if !callable.is_closure() {
                    acceptable_types.push(get_callable_array_shape());
                }
            }
            _ => {
                did_remove_type = true;
            }
        }
    }

    finalize(context, acceptable_types, did_remove_type, key, span, existing_var_type, assertion, negated, is_equality)
}

/// The lists a sealed shape can be: a list has the keys `0` to `n - 1`, so a key after a gap is absent and a key
/// before a set one is set. `None` when the shape can never be a list.
pub(crate) fn list_of_sealed_shape(
    known_items: &BTreeMap<ArrayKey, (bool, TUnion)>,
    non_empty: bool,
) -> Option<TAtomic> {
    let mut elements: BTreeMap<usize, (bool, TUnion)> = BTreeMap::new();
    let mut last_required_key: Option<usize> = non_empty.then_some(0);

    for (key, (optional, value)) in known_items {
        let ArrayKey::Integer(index) = key else {
            if *optional {
                continue;
            }

            return None;
        };

        if usize::try_from(*index).ok() != Some(elements.len()) {
            if *optional {
                continue;
            }

            return None;
        }

        if !*optional {
            last_required_key = Some(elements.len());
        }

        elements.insert(elements.len(), (*optional, value.clone()));
    }

    if last_required_key.is_some_and(|last_required_key| last_required_key >= elements.len()) {
        return None;
    }

    if elements.is_empty() {
        return Some(TAtomic::Array(TArray::Keyed(TKeyedArray::new())));
    }

    if let Some(last_required_key) = last_required_key {
        for (index, (optional, _)) in &mut elements {
            if *index < last_required_key {
                *optional = false;
            }
        }
    }

    Some(TAtomic::Array(TArray::List(TList {
        element_type: Arc::new(get_never()),
        known_elements: Some(Arc::new(elements)),
        known_count: None,
        non_empty: last_required_key.is_some(),
    })))
}

fn intersect_keyed_array<A>(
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
    let assertion_type = assertion.get_type();

    if existing_var_type.is_mixed() {
        return if let Some(assertion_type) = assertion_type {
            wrap_atomic(assertion_type.clone())
        } else {
            get_mixed_keyed_array()
        };
    }

    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        match atomic {
            TAtomic::Array(TArray::Keyed(keyed_array)) if !keyed_array.has_known_items() => {
                let mut non_empty = keyed_array.is_non_empty();

                if let Some(TAtomic::Array(assertion_array)) = assertion_type
                    && assertion_array.is_non_empty()
                {
                    non_empty = true;
                }

                acceptable_types.push(TAtomic::Array(TArray::Keyed(keyed_array.as_non_empty_array(non_empty))));
            }
            TAtomic::Array(TArray::Keyed(keyed_array)) => {
                acceptable_types.push(TAtomic::Array(TArray::Keyed(keyed_array.clone())));
            }
            TAtomic::Array(TArray::List(list)) => {
                let mut list = list.clone();
                if let Some(TAtomic::Array(assertion_array)) = assertion_type
                    && assertion_array.is_non_empty()
                {
                    list.non_empty = true;
                }

                acceptable_types.push(TAtomic::Array(TArray::List(list)));
            }
            TAtomic::Iterable(iterable) => {
                let key_type = refine_array_key(iterable.get_key_type());
                let value_type = iterable.get_value_type();

                acceptable_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray::new_with_parameters(
                    Arc::new(key_type),
                    Arc::new(value_type.clone()),
                ))));
            }
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;

                if let Some(atomic) =
                    map_generic_constraint_or_else(generic_parameter, get_mixed_keyed_array, |constraint| {
                        intersect_keyed_array(context, assertion, constraint, None, false, None, is_equality)
                    })
                {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable(_) => {
                acceptable_types.push(atomic.clone());
                did_remove_type = true;
            }
            TAtomic::Mixed(_) => {
                did_remove_type = true;
                if existing_var_type.types.iter().any(|atomic| matches!(atomic, TAtomic::Array(_))) {
                    continue;
                }

                match assertion_type {
                    Some(assertion_type) => acceptable_types.push(assertion_type.clone()),
                    None => acceptable_types.extend(get_mixed_keyed_array().types.iter().cloned()),
                }
            }
            TAtomic::Object(TObject::Named(_)) => {
                did_remove_type = true;
            }
            TAtomic::Callable(callable) => {
                did_remove_type = true;
                if !callable.is_closure() {
                    acceptable_types.push(get_callable_array_shape());
                }
            }
            TAtomic::Derived(TDerived::Intersection(intersection))
                if intersection.get_base_type().types.iter().all(|base| matches!(base, TAtomic::Array(_))) =>
            {
                did_remove_type = true;
                acceptable_types.extend(intersection.get_base_type().types.iter().cloned());
            }
            _ => {
                did_remove_type = true;
            }
        }
    }

    finalize(context, acceptable_types, did_remove_type, key, span, existing_var_type, assertion, negated, is_equality)
}

fn intersect_arraykey<A>(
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
        return get_arraykey();
    }

    if matches!(assertion, Assertion::IsEqual(_)) {
        return existing_var_type.clone();
    }

    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        match atomic {
            TAtomic::Mixed(_) | TAtomic::Scalar(TScalar::Generic) => {
                return get_arraykey();
            }
            TAtomic::Scalar(TScalar::Numeric) => {
                did_remove_type = true; // removed `float`

                acceptable_types.push(TAtomic::Scalar(TScalar::String(TString::numeric())));
                acceptable_types.push(TAtomic::Scalar(TScalar::Integer(TInteger::Unspecified)));
            }
            TAtomic::Scalar(TScalar::Integer(integer)) => {
                acceptable_types.push(TAtomic::Scalar(TScalar::Integer(*integer)));
            }
            TAtomic::Scalar(TScalar::String(string)) => {
                acceptable_types.push(TAtomic::Scalar(TScalar::String(*string)));
            }
            TAtomic::Scalar(TScalar::ClassLikeString(class_like_string)) => {
                acceptable_types.push(TAtomic::Scalar(TScalar::ClassLikeString(class_like_string.clone())));
            }
            TAtomic::Scalar(TScalar::ArrayKey) => {
                acceptable_types.push(TAtomic::Scalar(TScalar::ArrayKey));
            }
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;

                if let Some(atomic) = map_generic_constraint_or_else(generic_parameter, get_arraykey, |constraint| {
                    intersect_arraykey(context, assertion, constraint, None, false, None, is_equality)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable(_) => {
                acceptable_types.push(atomic.clone());
                did_remove_type = true;
            }
            _ => {
                did_remove_type = true;
            }
        }
    }

    finalize(context, acceptable_types, did_remove_type, key, span, existing_var_type, assertion, negated, is_equality)
}

fn intersect_numeric<A>(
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
    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        match atomic {
            TAtomic::Mixed(_) | TAtomic::Scalar(TScalar::Generic) => {
                return get_numeric();
            }
            TAtomic::Scalar(TScalar::Numeric) => {
                acceptable_types.push(TAtomic::Scalar(TScalar::Numeric));
            }
            TAtomic::Scalar(TScalar::Float(float)) => {
                acceptable_types.push(TAtomic::Scalar(TScalar::Float(*float)));
            }
            TAtomic::Scalar(TScalar::Integer(integer)) => {
                acceptable_types.push(TAtomic::Scalar(TScalar::Integer(*integer)));
            }
            TAtomic::Scalar(TScalar::String(existing_string)) if existing_string.is_numeric => {
                acceptable_types.push(atomic.clone());
            }
            TAtomic::Scalar(TScalar::ArrayKey) => {
                did_remove_type = true; // we remove the `non-numeric` string part

                acceptable_types.push(TAtomic::Scalar(TScalar::int()));
                acceptable_types.push(TAtomic::Scalar(TScalar::numeric_string()));
            }
            TAtomic::Scalar(TScalar::String(existing_string)) => {
                did_remove_type = true; // we remove the `non-numeric` string part

                if !existing_string.is_callable {
                    acceptable_types.push(TAtomic::Scalar(TScalar::String(existing_string.as_numeric(false))));
                }
            }
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;
                if let Some(atomic) = map_generic_constraint_or_else(generic_parameter, get_numeric, |constraint| {
                    intersect_numeric(context, assertion, constraint, None, false, None, is_equality)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable(_) => {
                acceptable_types.push(atomic.clone());
                did_remove_type = true;
            }
            _ => {
                did_remove_type = true;
            }
        }
    }

    finalize(context, acceptable_types, did_remove_type, key, span, existing_var_type, assertion, negated, is_equality)
}

fn intersect_string<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
    is_non_empty: bool,
    is_truthy: bool,
    is_numeric: bool,
    is_callable: bool,
    casing: TStringCasing,
) -> TUnion
where
    A: Arena,
{
    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;
    let asserted_type = get_string_with_props(is_numeric, is_truthy, is_non_empty, is_callable, casing);

    for atomic in existing_var_type.types.as_ref() {
        match atomic {
            _ if loosely_equals_any_scalar(assertion, atomic) => {
                acceptable_types.push(atomic.clone());
            }
            TAtomic::Scalar(TScalar::String(existing_string)) => {
                if existing_string.is_known_literal() {
                    if atomic_comparator::is_contained_by(
                        context.codebase,
                        atomic,
                        asserted_type.get_single(),
                        false,
                        &mut ComparisonResult::new(),
                    ) {
                        acceptable_types.push(atomic.clone());
                    } else {
                        did_remove_type = true;
                    }

                    continue;
                }

                if (is_callable && existing_string.is_numeric) || (is_numeric && existing_string.is_callable) {
                    did_remove_type = true;
                    continue;
                }

                if (is_numeric && !existing_string.is_numeric)
                    || (is_truthy && !existing_string.is_truthy)
                    || (is_non_empty && !existing_string.is_non_empty)
                {
                    did_remove_type = true;
                }

                let mut narrowed = get_string_with_props(
                    is_numeric || existing_string.is_numeric,
                    is_truthy || existing_string.is_truthy,
                    is_non_empty || existing_string.is_non_empty,
                    is_callable || existing_string.is_callable,
                    match (casing, existing_string.casing) {
                        (TStringCasing::Unspecified, existing) => existing,
                        (asserted, TStringCasing::Unspecified) => asserted,
                        (_, existing) => existing,
                    },
                )
                .get_single_owned();

                if let TAtomic::Scalar(TScalar::String(narrowed_string)) = &mut narrowed {
                    narrowed_string.literal = existing_string.literal;
                }

                acceptable_types.push(narrowed);
            }
            TAtomic::Scalar(TScalar::ClassLikeString(_)) if !is_numeric => {
                acceptable_types.push(atomic.clone());
            }
            TAtomic::Mixed(_) | TAtomic::Scalar(TScalar::Generic | TScalar::ArrayKey) => {
                return asserted_type;
            }
            TAtomic::Scalar(TScalar::Numeric) => {
                did_remove_type = true;
                if !is_callable {
                    acceptable_types.push(
                        get_string_with_props(true, is_truthy, is_non_empty, is_callable, casing).get_single_owned(),
                    );
                }
            }
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;

                if let Some(atomic) = map_generic_constraint_or_else(
                    generic_parameter,
                    || get_string_with_props(is_numeric, is_truthy, is_non_empty, is_callable, casing),
                    |constraint| {
                        intersect_string(
                            context,
                            assertion,
                            constraint,
                            None,
                            false,
                            None,
                            is_equality,
                            is_non_empty,
                            is_truthy,
                            is_numeric,
                            is_callable,
                            casing,
                        )
                    },
                ) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable(_) => {
                acceptable_types.push(atomic.clone());
                did_remove_type = true;
            }
            TAtomic::Callable(callable) => {
                did_remove_type = true;

                if !callable.is_closure() {
                    let mut intersection = TDerivedIntersection::new(TUnion::from_atomic(
                        get_string_with_props(is_numeric, true, true, true, casing).get_single_owned(),
                    ));
                    intersection.add_intersection_type(atomic.clone());
                    acceptable_types.push(TAtomic::Derived(TDerived::Intersection(intersection)));
                }
            }
            TAtomic::Derived(TDerived::Intersection(intersection)) => {
                let new_base = intersect_string(
                    context,
                    assertion,
                    intersection.get_base_type(),
                    None,
                    false,
                    None,
                    is_equality,
                    is_non_empty,
                    is_truthy,
                    is_numeric,
                    is_callable,
                    casing,
                );
                if !new_base.is_never() {
                    if &new_base == intersection.get_base_type() {
                        acceptable_types.push(atomic.clone());
                    } else {
                        did_remove_type = true;
                        let mut new_intersection = TDerivedIntersection::new(new_base);
                        for it in intersection.get_intersection_types().unwrap_or_default() {
                            new_intersection.add_intersection_type(it.clone());
                        }
                        acceptable_types.push(TAtomic::Derived(TDerived::Intersection(new_intersection)));
                    }
                } else {
                    did_remove_type = true;
                }
            }
            TAtomic::Object(_) => {
                did_remove_type = true;
            }
            _ => {
                if (matches!(assertion, Assertion::IsEqual(_)) && atomic.is_numeric())
                    || atomic_comparator::is_contained_by(
                        context.codebase,
                        atomic,
                        asserted_type.get_single(),
                        false,
                        &mut ComparisonResult::new(),
                    )
                {
                    acceptable_types.push(atomic.clone());
                } else {
                    did_remove_type = true;
                }
            }
        }
    }

    finalize(context, acceptable_types, did_remove_type, key, span, existing_var_type, assertion, negated, is_equality)
}

fn intersect_bool<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
    boolean: TBool,
) -> TUnion
where
    A: Arena,
{
    // `$value == $bool` casts `$value` to bool, so any type can loosely equal some bool.
    if boolean.is_general() && matches!(assertion, Assertion::IsEqual(_)) {
        return existing_var_type.clone();
    }

    // Treat specific boolean values (true/false literals) as equality checks
    // even if the assertion is IsType rather than IsIdentical
    let is_equality = is_equality || !boolean.is_general();

    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        match atomic {
            TAtomic::Scalar(TScalar::Bool(existing_bool)) => {
                if boolean.is_general() || *existing_bool == boolean {
                    acceptable_types.push(atomic.clone());
                } else if existing_bool.is_general() {
                    acceptable_types.push(TAtomic::Scalar(TScalar::Bool(boolean)));
                } else {
                    did_remove_type = true;
                }
            }
            TAtomic::Mixed(_) | TAtomic::Scalar(TScalar::Generic | TScalar::ArrayKey) => {
                return TUnion::from_atomic(TAtomic::Scalar(TScalar::Bool(boolean)));
            }
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;

                if let Some(atomic) = map_generic_constraint_or_else(
                    generic_parameter,
                    || TUnion::from_atomic(TAtomic::Scalar(TScalar::Bool(boolean))),
                    |constraint| {
                        intersect_bool(context, assertion, constraint, None, false, None, is_equality, boolean)
                    },
                ) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable(_) => {
                acceptable_types.push(atomic.clone());
                did_remove_type = true;
            }
            _ => {
                if atomic_comparator::is_contained_by(
                    context.codebase,
                    atomic,
                    &TAtomic::Scalar(TScalar::Bool(boolean)),
                    false,
                    &mut ComparisonResult::new(),
                ) {
                    acceptable_types.push(atomic.clone());
                } else {
                    did_remove_type = true;
                }
            }
        }
    }

    finalize(context, acceptable_types, did_remove_type, key, span, existing_var_type, assertion, negated, is_equality)
}

fn intersect_float<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
    float: &TFloat,
) -> TUnion
where
    A: Arena,
{
    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        match atomic {
            _ if loosely_equals_any_scalar(assertion, atomic) => {
                acceptable_types.push(atomic.clone());
            }
            // Keep the narrower of the two floats: `is_float()` keeps a `finite-float`, `is_nan()` turns a `float`
            // into `nan-float` and a `finite-float` into nothing.
            TAtomic::Scalar(TScalar::Float(existing)) => {
                if float.contains(*existing) {
                    acceptable_types.push(atomic.clone());
                } else if existing.contains(*float) {
                    acceptable_types.push(TAtomic::Scalar(TScalar::Float(*float)));
                } else {
                    did_remove_type = true;
                }
            }
            // `3 == 3.0` holds, and a float loosely equals a string such as `"INF"`.
            TAtomic::Scalar(TScalar::Integer(_) | TScalar::String(_)) if matches!(assertion, Assertion::IsEqual(_)) => {
                acceptable_types.push(atomic.clone());
            }
            TAtomic::Mixed(_) | TAtomic::Scalar(TScalar::Generic | TScalar::Numeric) => {
                return get_float();
            }
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;

                if let Some(atomic) = map_generic_constraint_or_else(generic_parameter, get_float, |constraint| {
                    intersect_float(context, assertion, constraint, None, false, None, is_equality, float)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable(_) => {
                acceptable_types.push(atomic.clone());
                did_remove_type = true;
            }
            _ => {
                if atomic_comparator::is_contained_by(
                    context.codebase,
                    atomic,
                    &TAtomic::Scalar(TScalar::Float(*float)),
                    true,
                    &mut ComparisonResult::new(),
                ) {
                    acceptable_types.push(atomic.clone());
                } else {
                    did_remove_type = true;
                }
            }
        }
    }

    finalize(context, acceptable_types, did_remove_type, key, span, existing_var_type, assertion, negated, is_equality)
}

fn intersect_int<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    is_equality: bool,
    integer: &TInteger,
) -> TUnion
where
    A: Arena,
{
    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        match atomic {
            _ if loosely_equals_any_scalar(assertion, atomic) => {
                acceptable_types.push(atomic.clone());
            }
            TAtomic::Scalar(TScalar::Integer(existing_integer)) => {
                if let Some(intersection) = intersect_integer_types(*existing_integer, *integer) {
                    acceptable_types.push(TAtomic::Scalar(TScalar::Integer(intersection)));
                } else {
                    did_remove_type = true;
                }
            }
            TAtomic::Scalar(TScalar::String(string)) if matches!(assertion, Assertion::IsEqual(_)) => {
                if context.settings.version < PHPVersion::PHP80 {
                    acceptable_types.push(TAtomic::Scalar(TScalar::String(*string)));
                    continue;
                }

                did_remove_type |= !string.is_numeric;

                if !string.is_known_literal() || string.is_numeric {
                    acceptable_types.push(TAtomic::Scalar(TScalar::String(string.as_numeric(true))));
                }
            }
            TAtomic::Scalar(TScalar::Float(_)) if matches!(assertion, Assertion::IsEqual(_)) => {
                acceptable_types.push(atomic.clone());
            }
            TAtomic::Mixed(_) | TAtomic::Scalar(TScalar::Generic | TScalar::ArrayKey | TScalar::Numeric) => {
                return get_union_from_integer(integer);
            }
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;

                if let Some(atomic) = map_generic_constraint_or_else(
                    generic_parameter,
                    || get_union_from_integer(integer),
                    |constraint| intersect_int(context, assertion, constraint, None, false, None, is_equality, integer),
                ) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable(_) => {
                acceptable_types.push(atomic.clone());
                did_remove_type = true;
            }
            _ => {
                if atomic_comparator::is_contained_by(
                    context.codebase,
                    atomic,
                    &TAtomic::Scalar(TScalar::Integer(*integer)),
                    false,
                    &mut ComparisonResult::new(),
                ) {
                    acceptable_types.push(atomic.clone());
                } else {
                    did_remove_type = true;
                }
            }
        }
    }

    finalize(context, acceptable_types, did_remove_type, key, span, existing_var_type, assertion, negated, is_equality)
}

/// `null == 0`, `null == ''` and `true == 5` all hold, so a loose `==` against a
/// scalar cannot rule out `null` or `bool`.
fn loosely_equals_any_scalar(assertion: &Assertion, atomic: &TAtomic) -> bool {
    matches!(assertion, Assertion::IsEqual(_)) && matches!(atomic, TAtomic::Null | TAtomic::Scalar(TScalar::Bool(_)))
}

fn intersect_integer_types(existing: TInteger, asserted: TInteger) -> Option<TInteger> {
    if asserted.contains(existing) {
        return Some(existing);
    }

    if existing.contains(asserted) {
        return Some(asserted);
    }

    if !existing.overlaps(asserted) {
        return None;
    }

    let (existing_minimum, existing_maximum) = existing.get_bounds();
    let (asserted_minimum, asserted_maximum) = asserted.get_bounds();
    let minimum = match (existing_minimum, asserted_minimum) {
        (Some(existing), Some(asserted)) => Some(existing.max(asserted)),
        (existing, asserted) => existing.or(asserted),
    };
    let maximum = match (existing_maximum, asserted_maximum) {
        (Some(existing), Some(asserted)) => Some(existing.min(asserted)),
        (Some(existing), None) => Some(existing),
        (None, Some(asserted)) => Some(asserted),
        (None, None) => None,
    };

    Some(TInteger::from_bounds(minimum, maximum))
}

fn reconcile_truthy_or_non_empty<A>(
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
    let mut did_remove_type = existing_var_type.possibly_undefined() || existing_var_type.possibly_undefined_from_try();
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];

    let is_non_empty_assertion = matches!(assertion, Assertion::NonEmpty);
    let possibly_undefined_from_try = new_var_type.possibly_undefined_from_try();

    for atomic in new_var_type.types.to_mut().drain(..) {
        if atomic.is_falsy() {
            did_remove_type = true;
        } else if !atomic.is_truthy() || possibly_undefined_from_try {
            did_remove_type = true;

            match atomic {
                TAtomic::GenericParameter(generic_parameter) => {
                    if let Some(atomic) = map_concrete_generic_constraint(&generic_parameter, |constraint| {
                        reconcile_truthy_or_non_empty(context, assertion, constraint, None, false, None)
                    }) {
                        acceptable_types.push(atomic);
                    }
                }
                TAtomic::Variable { .. } => {
                    did_remove_type = true;
                    acceptable_types.push(atomic);
                }
                TAtomic::Scalar(TScalar::Bool(bool)) if bool.is_general() => {
                    acceptable_types.push(TAtomic::Scalar(TScalar::r#true()));
                }
                TAtomic::Array(TArray::List(mut list)) => {
                    list.make_non_empty();
                    acceptable_types.push(TAtomic::Array(TArray::List(list)));
                }
                TAtomic::Array(TArray::Keyed(mut keyed_array)) => {
                    keyed_array.non_empty = true;
                    acceptable_types.push(TAtomic::Array(TArray::Keyed(keyed_array)));
                }
                TAtomic::Mixed(mixed) => {
                    acceptable_types.push(TAtomic::Mixed(
                        mixed.with_is_isset_from_loop(false).with_truthiness(TMixedTruthiness::Truthy),
                    ));
                }
                TAtomic::Scalar(TScalar::String(mut str)) if !str.is_known_literal() => {
                    str.is_truthy = true;
                    str.is_non_empty = true;

                    acceptable_types.push(TAtomic::Scalar(TScalar::String(str)));
                }
                TAtomic::Scalar(TScalar::Integer(integer)) => {
                    acceptable_types.extend(
                        integer
                            .difference(TInteger::Literal(0), false)
                            .into_iter()
                            .map(|integer| TAtomic::Scalar(TScalar::Integer(integer))),
                    );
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
    new_var_type.set_possibly_undefined(false, None);

    get_acceptable_type(
        context,
        acceptable_types,
        did_remove_type,
        key,
        span,
        existing_var_type,
        assertion,
        negated,
        !is_non_empty_assertion,
        new_var_type,
    )
}

fn reconcile_isset<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    inside_loop: bool,
) -> TUnion
where
    A: Arena,
{
    let mut did_remove_type = existing_var_type.possibly_undefined() || existing_var_type.possibly_undefined_from_try();

    let mut new_var_type = existing_var_type.clone();

    let existing_var_types = std::mem::take(new_var_type.types.to_mut());

    let mut acceptable_types = vec![];

    for atomic in existing_var_types {
        if atomic == TAtomic::Null {
            did_remove_type = true;
        } else if let TAtomic::Mixed(mixed) = atomic {
            if mixed.is_non_null() {
                acceptable_types.push(TAtomic::Mixed(mixed));
            } else {
                acceptable_types.push(TAtomic::Mixed(mixed.with_is_non_null(true)));
                did_remove_type = true;
            }
        } else if let TAtomic::GenericParameter(generic_parameter) = &atomic
            && generic_parameter.constraint.has_null()
            && !generic_parameter.constraint.is_null()
        {
            did_remove_type = true;
            let mut generic_parameter = generic_parameter.clone();
            *Arc::make_mut(&mut generic_parameter.constraint) = generic_parameter.constraint.to_non_nullable();
            acceptable_types.push(TAtomic::GenericParameter(generic_parameter));
        } else {
            acceptable_types.push(atomic);
        }
    }

    // every type was removed, this is an impossible assertion
    if let Some(key) = key
        && let Some(span) = span
        && (!did_remove_type || acceptable_types.is_empty())
    {
        let old_var_type_atom = existing_var_type.get_id();

        trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, !did_remove_type, negated, span);
    }

    if acceptable_types.is_empty() {
        return get_mixed_maybe_from_loop(inside_loop);
    }

    new_var_type.set_possibly_undefined_from_try(false);
    new_var_type.set_possibly_undefined(false, None);
    new_var_type.types = Cow::Owned(acceptable_types);

    if new_var_type.is_never() {
        return get_mixed_maybe_from_loop(inside_loop);
    }

    new_var_type
}

pub(crate) fn get_callable_array_shape() -> TAtomic {
    let mut known_items = BTreeMap::new();

    known_items.insert(
        ArrayKey::Integer(0),
        (false, TUnion::from_vec(vec![TAtomic::Object(TObject::Any), TAtomic::Scalar(TScalar::class_string())])),
    );
    known_items.insert(ArrayKey::Integer(1), (false, get_non_empty_string()));

    TAtomic::Array(TArray::Keyed(TKeyedArray::new().with_known_items(known_items).with_non_empty(true)))
}

pub(crate) fn reconcile_non_empty_countable<A>(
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
            TAtomic::Array(TArray::List(mut list)) => {
                if !list.non_empty {
                    did_remove_type = true;
                }

                list.make_non_empty();
                acceptable_types.push(TAtomic::Array(TArray::List(list)));
            }
            TAtomic::Array(TArray::Keyed(TKeyedArray { non_empty, parameters, known_items, known_non_list })) => {
                if !non_empty {
                    did_remove_type = true;
                    if parameters.is_none() && known_items.as_ref().is_none_or(|items| items.is_empty()) {
                        continue;
                    }
                }

                acceptable_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray {
                    non_empty: true,
                    parameters,
                    known_items,
                    known_non_list,
                })));
            }
            TAtomic::Mixed(_) | TAtomic::Iterable(_) | TAtomic::Object(_) => {
                did_remove_type = true;
                acceptable_types.push(atomic);
            }
            TAtomic::GenericParameter(mut generic_parameter) => {
                did_remove_type = true;
                let constraint =
                    reconcile_non_empty_countable(context, assertion, &generic_parameter.constraint, None, false, None);
                if !constraint.is_never() {
                    generic_parameter.constraint = Arc::new(constraint);
                }

                acceptable_types.push(TAtomic::GenericParameter(generic_parameter));
            }
            _ => {
                acceptable_types.push(atomic);
            }
        }
    }

    if let Some(key) = key
        && let Some(span) = span
        && ((!did_remove_type && !assertion.has_equality() && *assertion != Assertion::NonEmptyCountable(false))
            || acceptable_types.is_empty())
    {
        let old_var_type_atom = existing_var_type.get_id();

        trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, !did_remove_type, negated, span);
    }

    if acceptable_types.is_empty() {
        return get_never();
    }

    new_var_type.types = Cow::Owned(acceptable_types);
    new_var_type
}

#[allow(clippy::too_many_arguments)]
fn reconcile_countable_with_bound<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    count: usize,
    exact: bool,
) -> TUnion
where
    A: Arena,
{
    let old_var_type_atom = existing_var_type.get_id();

    let mut did_remove_type = false;

    let existing_var_types = existing_var_type.types.as_ref();
    let mut existing_var_type = existing_var_type.clone();

    for atomic in existing_var_types {
        if let TAtomic::Array(TArray::List(TList { non_empty, known_count, element_type, known_elements })) = atomic {
            let needs_replacement = match known_count {
                Some(existing_count) => !*non_empty || *existing_count < count,
                None if exact => true,
                None => !*non_empty || count > 1,
            };

            if needs_replacement {
                existing_var_type.remove_type(atomic);
                let new_known_count = if exact { Some(count) } else { known_count.map(|_| count) };
                if !element_type.is_never() {
                    existing_var_type.types.to_mut().push(TAtomic::Array(TArray::List(TList {
                        element_type: Arc::clone(element_type),
                        known_elements: known_elements.clone(),
                        known_count: new_known_count,
                        non_empty: true,
                    })));
                } else if let Some(known_elements) = known_elements
                    && known_count.is_none()
                    && count <= known_elements.len()
                    && (!exact || known_elements.values().filter(|(optional, _)| !optional).count() <= count)
                {
                    let known_elements = known_elements
                        .iter()
                        .filter(|(index, _)| !exact || **index < count)
                        .map(|(index, (optional, value))| (*index, (*optional && *index >= count, value.clone())))
                        .collect();

                    existing_var_type.types.to_mut().push(TAtomic::Array(TArray::List(TList {
                        element_type: Arc::clone(element_type),
                        known_elements: Some(Arc::new(known_elements)),
                        known_count: new_known_count,
                        non_empty: count > 0,
                    })));
                }

                did_remove_type = true;
            }
        } else if let TAtomic::Array(TArray::Keyed(TKeyedArray {
            non_empty,
            parameters,
            known_items,
            known_non_list,
        })) = atomic
        {
            did_remove_type = true;

            if parameters.is_none()
                && let Some(items) = known_items
                && (items.len() < count || (exact && items.values().filter(|(optional, _)| !optional).count() > count))
            {
                existing_var_type.remove_type(atomic);
                continue;
            }

            let counted_items = known_items.as_ref().filter(|_| exact && parameters.is_none()).and_then(|items| {
                let required = items.values().filter(|(optional, _)| !optional).count();
                if required == items.len() {
                    None
                } else if count == items.len() {
                    Some(items.iter().map(|(key, (_, value))| (*key, (false, value.clone()))).collect())
                } else if count == required {
                    Some(
                        items
                            .iter()
                            .filter(|(_, (optional, _))| !optional)
                            .map(|(key, item)| (*key, item.clone()))
                            .collect(),
                    )
                } else {
                    None
                }
            });

            if let Some(counted_items) = counted_items {
                existing_var_type.remove_type(atomic);
                existing_var_type.types.to_mut().push(TAtomic::Array(TArray::Keyed(TKeyedArray {
                    known_items: Some(Arc::new(counted_items)),
                    parameters: None,
                    non_empty: count > 0,
                    known_non_list: *known_non_list,
                })));

                continue;
            }

            if !non_empty {
                existing_var_type.remove_type(atomic);

                if exact && parameters.is_none() && known_items.as_ref().map_or(0, |items| items.len()) < count {
                    continue;
                }

                existing_var_type.types.to_mut().push(TAtomic::Array(TArray::Keyed(TKeyedArray {
                    known_items: known_items.clone(),
                    parameters: parameters.clone(),
                    non_empty: true,
                    known_non_list: *known_non_list,
                })));
            }
        } else if atomic.is_null() {
            existing_var_type.remove_type(atomic);
            did_remove_type = true;
        }
    }

    if !did_remove_type || existing_var_type.types.is_empty() {
        // every type was removed, this is an impossible assertion
        if let Some(key) = key
            && let Some(span) = span
        {
            trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, !did_remove_type, negated, span);
        }

        if existing_var_type.types.is_empty() {
            return get_never();
        }
    }

    existing_var_type
}

fn reconcile_countable<A>(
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
    if existing_var_type.has_mixed() {
        return TUnion::from_vec(vec![
            TAtomic::Object(TObject::Named(TNamedObject::new(word("Countable")))),
            MIXED_KEYED_ARRAY_ATOMIC.clone(),
        ]);
    }

    let mut redundant = true;
    let mut countable_types = vec![];

    for atomic in existing_var_type.types.as_ref() {
        if let TAtomic::GenericParameter(parameter) = atomic {
            let constraint = reconcile_countable(context, assertion, &parameter.constraint, None, negated, None);
            if !constraint.is_never() {
                countable_types.push(TAtomic::GenericParameter(parameter.with_constraint(constraint)));
            }

            redundant = false;
        } else if atomic.is_countable(context.codebase) {
            countable_types.push(atomic.clone());
        } else if matches!(atomic, TAtomic::Object(TObject::Any)) {
            countable_types.push(TAtomic::Object(TObject::Named(TNamedObject::new(word("Countable")))));
            redundant = false;
        } else if matches!(atomic, TAtomic::Object(_)) {
            let mut countable = TNamedObject::new(word("Countable"));
            countable.add_intersection_type(atomic.clone());
            countable_types.push(TAtomic::Object(TObject::Named(countable)));

            redundant = false;
        } else if let TAtomic::Callable(_) = atomic {
            countable_types.push(get_callable_array());

            let mut countable = TNamedObject::new(word("Countable"));
            countable.add_intersection_type(atomic.clone());
            countable_types.push(TAtomic::Object(TObject::Named(countable)));

            redundant = false;
        } else if let TAtomic::Iterable(iterable) = atomic {
            let key_type = iterable.get_key_type();
            let array_key_type = if key_type.is_mixed() {
                Some(get_arraykey())
            } else {
                union_comparator::is_contained_by(
                    context.codebase,
                    key_type,
                    &get_arraykey(),
                    false,
                    false,
                    false,
                    &mut ComparisonResult::new(),
                )
                .then(|| key_type.clone())
            };

            if let Some(array_key_type) = array_key_type {
                countable_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray::new_with_parameters(
                    Arc::new(array_key_type),
                    Arc::new(iterable.get_value_type().clone()),
                ))));
            }

            let mut object = TNamedObject::new(word("Traversable"))
                .with_type_parameters(Some(vec![iterable.get_key_type().clone(), iterable.get_value_type().clone()]));

            object.add_intersection_type(TAtomic::Object(TObject::Named(TNamedObject::new(word("Countable")))));

            countable_types.push(TAtomic::Object(TObject::Named(object)));
            redundant = false;
        } else {
            redundant = false;
        }
    }

    if redundant || countable_types.is_empty() {
        // every type was removed, this is an impossible assertion
        if let Some(key) = key
            && let Some(span) = span
        {
            let old_var_type_atom = existing_var_type.get_id();

            trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, redundant, negated, span);
        }

        if countable_types.is_empty() {
            return get_never();
        }
    }

    existing_var_type.clone_with_types(countable_types)
}

fn reconcile_integer_comparison<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    value: i64,
    is_less_than: bool,
    or_equal: bool,
) -> TUnion
where
    A: Arena,
{
    let old_var_type_atom = existing_var_type.get_id();

    let existing_var_types = existing_var_type.types.as_ref();
    let mut existing_var_type = existing_var_type.clone();

    let mut redundant = true;

    // `null` and `false` compare as `false`, which is never greater than an int and only less than a non-zero one.
    let removes_null_and_false = if is_less_than { !or_equal && value == 0 } else { !or_equal || value > 0 };

    for atomic in existing_var_types {
        if removes_null_and_false
            && let TAtomic::Null | TAtomic::Scalar(TScalar::Bool(TBool { value: Some(false) })) = &atomic
        {
            existing_var_type.remove_type(atomic);
        }

        let narrow = |integer: &TInteger, redundant: &mut bool| {
            let new_integer = if integer.is_unspecified() {
                let bound = match (is_less_than, or_equal) {
                    (_, true) => Some(value),
                    (true, false) => value.checked_sub(1),
                    (false, false) => value.checked_add(1),
                };

                bound.map(|bound| if is_less_than { TInteger::To(bound) } else { TInteger::From(bound) })
            } else {
                match (is_less_than, or_equal) {
                    (true, false) => integer.to_less_than(value),
                    (true, true) => integer.to_less_than_or_equal(value),
                    (false, false) => integer.to_greater_than(value),
                    (false, true) => integer.to_greater_than_or_equal(value),
                }
            };

            if new_integer.is_none_or(|new_integer| new_integer != *integer) {
                *redundant = false;
            }

            new_integer.map(|new_integer| TAtomic::Scalar(TScalar::Integer(new_integer)))
        };

        match atomic {
            TAtomic::Scalar(TScalar::Integer(integer)) => {
                existing_var_type.remove_type(atomic);
                if let Some(new_atomic) = narrow(integer, &mut redundant) {
                    existing_var_type.types.to_mut().push(new_atomic);
                }
            }
            TAtomic::GenericParameter(generic_parameter)
                if generic_parameter
                    .constraint
                    .types
                    .iter()
                    .all(|constraint| matches!(constraint, TAtomic::Scalar(TScalar::Integer(_)))) =>
            {
                existing_var_type.remove_type(atomic);
                let constraint_types: Vec<TAtomic> = generic_parameter
                    .constraint
                    .types
                    .iter()
                    .filter_map(|constraint| match constraint {
                        TAtomic::Scalar(TScalar::Integer(integer)) => narrow(integer, &mut redundant),
                        _ => None,
                    })
                    .collect();

                if !constraint_types.is_empty() {
                    let mut generic_parameter = generic_parameter.clone();
                    generic_parameter.constraint = Arc::new(TUnion::from_vec(constraint_types));
                    existing_var_type.types.to_mut().push(TAtomic::GenericParameter(generic_parameter));
                }
            }
            TAtomic::Scalar(TScalar::Float(float)) => {
                existing_var_type.remove_type(atomic);

                // PHP compares the int as a float. `!($f < 5)` arrives here as `$f >= 5`, so `NAN`, which fails both,
                // stays; a separate clause drops it from `$f < 5`. A bound read from a range is never negated.
                let bound = value as f64;
                let holds = |number: f64| match (is_less_than, or_equal) {
                    (true, false) => number < bound,
                    (true, true) => number <= bound,
                    (false, false) => number > bound,
                    (false, true) => number >= bound,
                };

                match float.get_literal_value().filter(|number| !number.is_nan()) {
                    Some(number) if holds(number) => existing_var_type.types.to_mut().push(atomic.clone()),
                    Some(_) => redundant = false,
                    None => {
                        redundant = false;
                        let excluded = if is_less_than { TFloat::PositiveInfinite } else { TFloat::NegativeInfinite };
                        let kept = if assertion.is_negatable() { vec![*float] } else { float.without(TFloat::Nan) };
                        for part in kept.into_iter().flat_map(|part| part.without(excluded)) {
                            existing_var_type.types.to_mut().push(TAtomic::Scalar(TScalar::Float(part)));
                        }
                    }
                }
            }
            _ => redundant = false,
        }
    }

    if redundant || existing_var_type.types.is_empty() {
        if let Some(key) = key
            && let Some(span) = span
            && !is_int_range_bound(assertion)
        {
            trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, redundant, negated, span);
        }

        if existing_var_type.types.is_empty() {
            return get_never();
        }
    }

    existing_var_type
}

fn reconcile_array_access<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    negated: bool,
    span: Option<&Span>,
    allow_int_key: bool,
) -> TUnion
where
    A: Arena,
{
    let mut new_var_type = existing_var_type.clone();

    if new_var_type.is_mixed() {
        let mut result = get_mixed_keyed_array();
        result.set_possibly_undefined(
            new_var_type.possibly_undefined(),
            Some(new_var_type.possibly_undefined_from_try()),
        );
        return result;
    }

    if new_var_type.has_template() {
        return new_var_type;
    }

    new_var_type.types.to_mut().retain(|atomic| {
        (allow_int_key && atomic.is_array_accessible_with_int_or_string_key())
            || (!allow_int_key && atomic.is_array_accessible_with_string_key())
            || matches!(atomic, TAtomic::Scalar(TScalar::String(_)))
            || matches!(atomic, TAtomic::Object(TObject::Named(named)) if context.codebase.is_instance_of(named.name.as_bytes(), b"ArrayAccess"))
    });

    if new_var_type.types.is_empty() {
        // every type was removed, this is an impossible assertion
        if let Some(key) = key
            && let Some(span) = span
        {
            let old_var_type_atom = existing_var_type.get_id();

            trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, false, negated, span);
        }

        return get_never();
    }

    for atomic in new_var_type.types.to_mut() {
        match atomic {
            TAtomic::Array(TArray::Keyed(array)) => array.non_empty = true,
            TAtomic::Array(TArray::List(list)) => list.non_empty = true,
            _ => {}
        }
    }

    new_var_type
}

fn reconcile_in_array<A>(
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

    if let Some(intersection) = intersection {
        return intersection;
    }

    if let Some(key) = key
        && let Some(span) = span
    {
        trigger_issue_for_impossible(context, existing_var_type.get_id(), key, assertion, true, negated, span);
    }

    existing_var_type.clone()
}

/// PHP casts decimal numeric string keys to integers (`$arr['10']` is `$arr[10]`), so
/// normalize string keys before looking them up in `known_items`, which stores keys
/// already normalized to integers.
fn normalize_array_key(key: ArrayKey) -> ArrayKey {
    match key {
        ArrayKey::String(value) => ArrayKey::from_string(value),
        other => other,
    }
}

fn reconcile_has_array_key<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    key_name: &ArrayKey,
    negated: bool,
    span: Option<&Span>,
) -> TUnion
where
    A: Arena,
{
    let key_name = normalize_array_key(*key_name);

    let mut did_remove_type = existing_var_type.possibly_undefined();
    let mut new_var_type = existing_var_type.clone();
    let mut acceptable_types = vec![];
    let existing_var_types = std::mem::take(new_var_type.types.to_mut());

    for mut atomic in existing_var_types {
        match &mut atomic {
            TAtomic::Array(TArray::Keyed(TKeyedArray { known_items, parameters, non_empty, .. })) => {
                did_remove_type = true;
                if let Some(known_items) = known_items {
                    let known_items = Arc::make_mut(known_items);
                    if let Some(known_item) = known_items.get_mut(&key_name) {
                        if known_item.0 {
                            *non_empty = true;
                            *known_item = (false, known_item.1.clone());
                        }
                    } else if let Some((_, value_param)) = parameters {
                        *non_empty = true;
                        known_items.insert(key_name, (false, (**value_param).clone()));
                    } else {
                        continue;
                    }
                } else if let Some((key_param, value_param)) = parameters {
                    if union_comparator::can_expression_types_be_identical(
                        context.codebase,
                        &key_name.to_general_union(),
                        key_param.as_ref(),
                        false,
                        false,
                    ) {
                        *non_empty = true;
                        *known_items = Some(BTreeMap::from([(key_name, (false, (**value_param).clone()))]).into());
                    } else {
                        continue;
                    }
                } else {
                    continue;
                }

                acceptable_types.push(atomic);
            }
            TAtomic::Array(TArray::List(TList { known_elements, element_type, non_empty, .. })) => {
                did_remove_type = true;
                if let ArrayKey::Integer(i) = key_name {
                    if let Some(known_elements) = known_elements.as_mut().map(Arc::make_mut) {
                        if let Some(known_element) = known_elements.get_mut(&(i as usize)) {
                            if known_element.0 {
                                *non_empty = true;
                                *known_element = (false, known_element.1.clone());
                            }
                        } else if !element_type.is_never() {
                            *non_empty = true;
                            known_elements.insert(i as usize, (false, (**element_type).clone()));
                        } else {
                            continue;
                        }

                        require_list_elements_before(known_elements, i as usize);
                    } else if !element_type.is_never() {
                        *non_empty = true;
                        *known_elements =
                            Some(BTreeMap::from([(i as usize, (false, (**element_type).clone()))]).into());
                    }

                    acceptable_types.push(atomic);
                }
            }
            TAtomic::GenericParameter(TGenericParameter {
                parameter_name,
                defining_entity,
                intersection_types,
                constraint,
            }) => {
                if constraint.is_mixed() {
                    acceptable_types.push(atomic);
                } else {
                    let acceptable_atomic = TAtomic::GenericParameter(TGenericParameter {
                        constraint: Arc::new(reconcile_has_array_key(
                            context, assertion, constraint, None, &key_name, negated, None,
                        )),
                        parameter_name: *parameter_name,
                        defining_entity: *defining_entity,
                        intersection_types: intersection_types.clone(),
                    });

                    acceptable_types.push(acceptable_atomic);
                }
                did_remove_type = true;
            }
            TAtomic::Variable { .. } => {
                did_remove_type = true;
                acceptable_types.push(atomic);
            }
            TAtomic::Mixed(_) => {
                did_remove_type = true;
                let mut array = TKeyedArray::new_with_parameters(Arc::new(get_arraykey()), Arc::new(get_mixed()));
                array.non_empty = true;
                array.known_items = Some(BTreeMap::from([(key_name, (false, get_mixed()))]).into());
                acceptable_types.push(TAtomic::Array(TArray::Keyed(array)));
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

    // every type was removed, this is an impossible assertion
    if let Some(key) = key
        && let Some(span) = span
        && (!did_remove_type || acceptable_types.is_empty())
    {
        let old_var_type_atom = existing_var_type.get_id();

        trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, !did_remove_type, negated, span);
    }

    if acceptable_types.is_empty() {
        return get_never();
    }

    new_var_type.types = Cow::Owned(acceptable_types);
    new_var_type
}

fn require_list_elements_before(known_elements: &mut BTreeMap<usize, (bool, TUnion)>, index: usize) {
    for (_, (optional, _)) in known_elements.range_mut(..index) {
        *optional = false;
    }
}

fn reconcile_has_nonnull_entry_for_key<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    key_name: &ArrayKey,
    negated: bool,
    span: Option<&Span>,
) -> TUnion
where
    A: Arena,
{
    let key_name = normalize_array_key(*key_name);

    let mut new_var_type = existing_var_type.clone();

    let existing_var_types = std::mem::take(new_var_type.types.to_mut());

    let mut acceptable_types = vec![];

    for mut atomic in existing_var_types {
        match &mut atomic {
            TAtomic::Array(TArray::Keyed(TKeyedArray { known_items, parameters, .. })) => {
                if let Some(known_items) = known_items {
                    let known_items = Arc::make_mut(known_items);
                    if let Some(known_item) = known_items.get_mut(&key_name) {
                        let nonnull = subtract_null(context, assertion, &known_item.1, None, negated, None);

                        if known_item.0 {
                            *known_item = (false, nonnull);
                        } else if known_item.1 != nonnull {
                            known_item.1 = nonnull;
                        }
                    } else if let Some((_, value_param)) = parameters {
                        let nonnull = subtract_null(context, assertion, value_param, None, negated, None);
                        known_items.insert(key_name, (false, nonnull));
                    } else {
                        continue;
                    }
                } else if let Some((key_param, value_param)) = parameters {
                    if union_comparator::can_expression_types_be_identical(
                        context.codebase,
                        &key_name.to_general_union(),
                        key_param,
                        false,
                        false,
                    ) {
                        let nonnull = subtract_null(context, assertion, value_param, None, negated, None);
                        *known_items = Some(BTreeMap::from([(key_name, (false, nonnull))]).into());
                    } else {
                        continue;
                    }
                } else {
                    continue;
                }

                acceptable_types.push(atomic);
            }
            TAtomic::Array(TArray::List(TList { known_elements, element_type, .. })) => {
                let ArrayKey::Integer(i) = key_name else {
                    continue;
                };

                if let Some(known_elements) = known_elements.as_mut().map(Arc::make_mut) {
                    if let Some(known_element) = known_elements.get_mut(&(i as usize)) {
                        let nonnull = subtract_null(context, assertion, &known_element.1, None, negated, None);

                        if known_element.0 {
                            *known_element = (false, nonnull);
                        } else if known_element.1 != nonnull {
                            known_element.1 = nonnull;
                        }
                    } else if !element_type.is_never() {
                        let nonnull = subtract_null(context, assertion, element_type, None, negated, None);
                        known_elements.insert(i as usize, (false, nonnull));
                    } else {
                        continue;
                    }

                    require_list_elements_before(known_elements, i as usize);
                } else if !element_type.is_never() {
                    let nonnull = subtract_null(context, assertion, element_type, None, negated, None);
                    *known_elements = Some(BTreeMap::from([(i as usize, (false, nonnull))]).into());
                }

                acceptable_types.push(atomic);
            }
            TAtomic::GenericParameter(generic_parameter) => {
                if let Some(atomic) = map_concrete_generic_constraint(generic_parameter, |constraint| {
                    reconcile_has_nonnull_entry_for_key(context, assertion, constraint, None, &key_name, negated, None)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Variable { .. } => {
                acceptable_types.push(atomic);
            }
            TAtomic::Mixed(_) => {
                // Narrow mixed to a keyed array with the specific key having a non-null value
                let mut keyed_array = get_mixed_keyed_array();
                keyed_array.types.to_mut()[0] = TAtomic::Array(TArray::Keyed(TKeyedArray {
                    known_items: Some(
                        BTreeMap::from([(
                            key_name,
                            (false, subtract_null(context, assertion, &get_mixed(), None, negated, None)),
                        )])
                        .into(),
                    ),
                    parameters: Some((Arc::new(get_arraykey()), Arc::new(get_mixed()))),
                    non_empty: false,
                    known_non_list: false,
                }));
                acceptable_types.extend(keyed_array.types.into_owned());
                acceptable_types.push(TAtomic::Object(TObject::Named(TNamedObject::new(word("ArrayAccess")))));
                if matches!(key_name, ArrayKey::Integer(_)) {
                    acceptable_types.push(TAtomic::Scalar(TScalar::non_empty_string()));
                }
            }
            TAtomic::Object(TObject::Any) => {
                acceptable_types.push(TAtomic::Object(TObject::Named(TNamedObject::new(word("ArrayAccess")))));
            }
            TAtomic::Object(TObject::Named(_)) => {
                acceptable_types.push(atomic);
            }
            TAtomic::Iterable(iterable) => {
                let key_param = iterable.get_key_type().clone();
                let value_param = iterable.get_value_type().clone();
                if union_comparator::can_expression_types_be_identical(
                    context.codebase,
                    &key_name.to_general_union(),
                    &key_param,
                    false,
                    false,
                ) {
                    let nonnull = subtract_null(context, assertion, &value_param, None, negated, None);
                    acceptable_types.push(TAtomic::Array(TArray::Keyed(TKeyedArray {
                        known_items: Some(BTreeMap::from([(key_name, (false, nonnull))]).into()),
                        parameters: Some((Arc::new(key_param.clone()), Arc::new(value_param.clone()))),
                        non_empty: true,
                        known_non_list: false,
                    })));
                }

                acceptable_types.push(TAtomic::Object(TObject::Named(
                    TNamedObject::new(word("Traversable")).with_type_parameters(Some(vec![key_param, value_param])),
                )));
            }
            TAtomic::Scalar(TScalar::String(s)) => {
                if let ArrayKey::Integer(offset) = key_name {
                    let min_length = if offset < 0 { offset.unsigned_abs() } else { offset.unsigned_abs() + 1 };
                    let keep = match s.get_known_literal_value() {
                        Some(value) => value.len() as u64 >= min_length,
                        None => {
                            s.is_non_empty = true;
                            s.is_truthy |= min_length > 1;
                            true
                        }
                    };

                    if keep {
                        acceptable_types.push(atomic);
                    }
                }
            }
            TAtomic::Scalar(TScalar::Generic | TScalar::ArrayKey) if matches!(key_name, ArrayKey::Integer(_)) => {
                acceptable_types.push(TAtomic::Scalar(TScalar::non_empty_string()));
            }
            // Only the string and array forms of a callable have offsets.
            TAtomic::Callable(callable) if !callable.is_closure() && matches!(key_name, ArrayKey::Integer(0 | 1)) => {
                acceptable_types.push(get_callable_string().get_single_owned());
                acceptable_types.push(get_callable_array_shape());
            }
            TAtomic::Scalar(TScalar::Numeric) if matches!(key_name, ArrayKey::Integer(_)) => {
                acceptable_types.push(TAtomic::Scalar(TScalar::numeric_string()));
            }
            _ => {}
        }
    }

    // Only report issues if all types became incompatible (truly impossible)
    // Don't report redundancy just because the type already satisfied the assertion,
    // as the check might be part of a more specific condition (e.g., is_string after isset)
    if let Some(key) = key
        && let Some(span) = span
        && acceptable_types.is_empty()
    {
        let old_var_type_atom = existing_var_type.get_id();

        trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, false, negated, span);
    }

    if acceptable_types.is_empty() {
        return get_never();
    }

    new_var_type.types = Cow::Owned(acceptable_types);
    new_var_type
}

/// Reconciles a `HasMethod` assertion.
///
/// When `method_exists($obj, 'methodName')` returns true, we know the object has that method.
/// This creates a `HasMethod` type that tracks the known method.
fn reconcile_has_method<A>(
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
    if existing_var_type.is_mixed() {
        return wrap_atomic(TAtomic::Object(TObject::new_has_method(method_name)));
    }

    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        match atomic {
            TAtomic::Object(TObject::Any | TObject::WithProperties(_)) => {
                acceptable_types.push(TAtomic::Object(TObject::new_has_method(method_name)));
                did_remove_type = true;
            }
            TAtomic::Object(TObject::Named(named_object)) => {
                let class_name = named_object.get_name();
                let method_id = MethodIdentifier::new(class_name, method_name);
                if context.codebase.method_identifier_exists(&method_id)
                    || context.codebase.get_declaring_method_identifier(&method_id) != method_id
                {
                    acceptable_types.push(atomic.clone());
                } else if context.codebase.get_class_like(class_name.as_bytes()).is_some_and(|m| m.flags.is_final()) {
                    did_remove_type = true;
                } else {
                    let mut new_named = named_object.clone();
                    new_named.add_intersection_type(TAtomic::Object(TObject::new_has_method(method_name)));
                    acceptable_types.push(TAtomic::Object(TObject::Named(new_named)));
                    did_remove_type = true;
                }
            }
            TAtomic::Object(TObject::Enum(_)) => {
                acceptable_types.push(atomic.clone());
            }
            TAtomic::Object(TObject::HasMethod(has_method)) => {
                let mut new_has_method = has_method.clone();
                new_has_method.add_intersection_type(TAtomic::Object(TObject::new_has_method(method_name)));
                acceptable_types.push(TAtomic::Object(TObject::HasMethod(new_has_method)));
            }
            TAtomic::Object(TObject::HasProperty(has_property)) => {
                let mut new_has_property = has_property.clone();
                new_has_property.add_intersection_type(TAtomic::Object(TObject::new_has_method(method_name)));
                acceptable_types.push(TAtomic::Object(TObject::HasProperty(new_has_property)));
            }
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;
                if let Some(atomic) = map_concrete_generic_constraint(generic_parameter, |constraint| {
                    reconcile_has_method(context, assertion, constraint, None, method_name, negated, None)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Scalar(TScalar::ClassLikeString(_)) => {
                acceptable_types.push(atomic.clone());
            }
            TAtomic::Scalar(TScalar::String(_) | TScalar::ArrayKey | TScalar::Generic) => {
                acceptable_types.push(TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Any {
                    kind: TClassLikeStringKind::Class,
                })));

                did_remove_type = true;
            }
            TAtomic::Variable { .. } => {
                acceptable_types.push(atomic.clone());
                did_remove_type = true;
            }
            TAtomic::Mixed(_) => {
                acceptable_types.push(TAtomic::Object(TObject::new_has_method(method_name)));
                did_remove_type = true;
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
        existing_var_type.clone(),
    )
}

/// Reconciles a `HasProperty` assertion.
///
/// When `property_exists($obj, 'propertyName')` returns true, we know the object has that property.
/// This creates a `HasProperty` type that tracks the known property.
fn reconcile_has_property<A>(
    context: &mut Context<'_, '_, A>,
    assertion: &Assertion,
    existing_var_type: &TUnion,
    key: Option<&[u8]>,
    property_name: Word,
    negated: bool,
    span: Option<&Span>,
) -> TUnion
where
    A: Arena,
{
    if existing_var_type.is_mixed() {
        return wrap_atomic(TAtomic::Object(TObject::new_has_property(property_name)));
    }

    let mut acceptable_types = Vec::new();
    let mut did_remove_type = false;

    for atomic in existing_var_type.types.as_ref() {
        match atomic {
            TAtomic::Object(TObject::Enum(_)) => {
                did_remove_type = true;
            }
            TAtomic::Object(TObject::Any) => {
                acceptable_types.push(TAtomic::Object(TObject::new_has_property(property_name)));
                did_remove_type = true;
            }
            TAtomic::Object(TObject::WithProperties(shape)) => match shape.known_properties.get(&property_name) {
                Some((false, _)) => {
                    acceptable_types.push(atomic.clone());
                }
                Some((true, property_type)) => {
                    let mut shape = shape.clone();
                    shape.known_properties.insert(property_name, (false, property_type.clone()));
                    acceptable_types.push(TAtomic::Object(TObject::WithProperties(shape)));
                    did_remove_type = true;
                }
                None if shape.sealed => {
                    did_remove_type = true;
                }
                None => {
                    let mut shape = shape.clone();
                    shape.known_properties.insert(property_name, (false, get_mixed()));
                    acceptable_types.push(TAtomic::Object(TObject::WithProperties(shape)));
                    did_remove_type = true;
                }
            },
            TAtomic::Object(TObject::Named(named_object)) => {
                let mut new_named = named_object.clone();
                new_named.add_intersection_type(TAtomic::Object(TObject::new_has_property(property_name)));
                acceptable_types.push(TAtomic::Object(TObject::Named(new_named)));
            }
            TAtomic::Object(TObject::HasMethod(has_method)) => {
                let mut new_has_method = has_method.clone();
                new_has_method.add_intersection_type(TAtomic::Object(TObject::new_has_property(property_name)));
                acceptable_types.push(TAtomic::Object(TObject::HasMethod(new_has_method)));
            }
            TAtomic::Object(TObject::HasProperty(has_property)) => {
                let mut new_has_property = has_property.clone();
                new_has_property.add_intersection_type(TAtomic::Object(TObject::new_has_property(property_name)));
                acceptable_types.push(TAtomic::Object(TObject::HasProperty(new_has_property)));
            }
            TAtomic::GenericParameter(generic_parameter) => {
                did_remove_type = true;
                if let Some(atomic) = map_concrete_generic_constraint(generic_parameter, |constraint| {
                    reconcile_has_property(context, assertion, constraint, None, property_name, negated, None)
                }) {
                    acceptable_types.push(atomic);
                }
            }
            TAtomic::Scalar(TScalar::ClassLikeString(_)) => {
                acceptable_types.push(atomic.clone());
            }
            TAtomic::Scalar(TScalar::String(_) | TScalar::ArrayKey | TScalar::Generic) => {
                acceptable_types.push(TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Any {
                    kind: TClassLikeStringKind::Class,
                })));

                did_remove_type = true;
            }
            TAtomic::Variable { .. } => {
                acceptable_types.push(atomic.clone());
                did_remove_type = true;
            }
            TAtomic::Mixed(_) => {
                acceptable_types.push(TAtomic::Object(TObject::new_has_property(property_name)));
                did_remove_type = true;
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
        existing_var_type.clone(),
    )
}

pub(crate) fn get_acceptable_type<A>(
    context: &mut Context<'_, '_, A>,
    acceptable_types: Vec<TAtomic>,
    did_remove_type: bool,
    key: Option<&[u8]>,
    span: Option<&Span>,
    existing_var_type: &TUnion,
    assertion: &Assertion,
    negated: bool,
    trigger_issue: bool,
    mut new_var_type: TUnion,
) -> TUnion
where
    A: Arena,
{
    if trigger_issue
        && (acceptable_types.is_empty() || !did_remove_type)
        && let Some(key) = key
        && let Some(span) = span
    {
        let old_var_type_atom = existing_var_type.get_id();

        trigger_issue_for_impossible(context, old_var_type_atom, key, assertion, !did_remove_type, negated, span);
    }

    if acceptable_types.is_empty() {
        return get_never();
    }

    new_var_type.types = Cow::Owned(acceptable_types);
    if new_var_type.has_nullsafe_null() && !new_var_type.is_nullable() {
        new_var_type.set_nullsafe_null(false);
    }

    new_var_type
}

fn callables_as_callable_strings(union: &TUnion) -> TUnion {
    if !union.types.iter().any(|atomic| {
        matches!(atomic, TAtomic::Callable(_))
            || matches!(atomic, TAtomic::GenericParameter(parameter) if parameter.constraint.types.iter().any(|bound| matches!(bound, TAtomic::Callable(_))))
    }) {
        return union.clone();
    }

    TUnion::from_vec(
        union
            .types
            .iter()
            .flat_map(|atomic| match atomic {
                TAtomic::Callable(TCallable::Signature(signature)) if signature.is_closure() => vec![],
                TAtomic::Callable(_) => {
                    let mut intersection = TDerivedIntersection::new(get_callable_string());
                    intersection.add_intersection_type(atomic.clone());
                    vec![TAtomic::Derived(TDerived::Intersection(intersection))]
                }
                TAtomic::GenericParameter(parameter) => {
                    let constraint = TUnion::from_vec(
                        parameter
                            .constraint
                            .types
                            .iter()
                            .flat_map(|bound| match bound {
                                TAtomic::Callable(TCallable::Signature(signature)) if signature.is_closure() => vec![],
                                TAtomic::Callable(_) => get_callable_string().types.into_owned(),
                                other => vec![other.clone()],
                            })
                            .collect(),
                    );

                    vec![TAtomic::GenericParameter(parameter.with_constraint(constraint))]
                }
                other => vec![other.clone()],
            })
            .collect(),
    )
}
