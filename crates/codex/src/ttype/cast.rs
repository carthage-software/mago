use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use foldhash::HashMap;
use indexmap::IndexMap;

use mago_word::Word;
use mago_word::word;

use crate::identifier::function_like::FunctionLikeIdentifier;
use crate::identifier::method::MethodIdentifier;
use crate::metadata::CodebaseMetadata;
use crate::misc::GenericParent;
use crate::ttype::TType;
use crate::ttype::atomic::TAtomic;
use crate::ttype::atomic::array::TArray;
use crate::ttype::atomic::array::is_certain_item;
use crate::ttype::atomic::array::key::ArrayKey;
use crate::ttype::atomic::array::keyed::TKeyedArray;
use crate::ttype::atomic::array::list::TList;
use crate::ttype::atomic::callable::TCallable;
use crate::ttype::atomic::callable::TCallableSignature;
use crate::ttype::atomic::derived::TDerived;
use crate::ttype::atomic::generic::TGenericParameter;
use crate::ttype::atomic::object::TObject;
use crate::ttype::atomic::object::named::TNamedObject;
use crate::ttype::atomic::reference::TReference;
use crate::ttype::atomic::scalar::TScalar;
use crate::ttype::expander::StaticClassType;
use crate::ttype::expander::TypeExpansionOptions;
use crate::ttype::expander::get_signature_of_function_like_identifier;
use crate::ttype::expander::get_signature_of_function_like_metadata;
use crate::ttype::template::GenericTemplate;
use crate::ttype::template::TemplateResult;
use crate::ttype::template::inferred_type_replacer;
use crate::ttype::union::TUnion;

#[must_use]
pub fn cast_atomic_to_callable<'atomic>(
    atomic: &'atomic TAtomic,
    codebase: &CodebaseMetadata,
    mut template_result: Option<&mut TemplateResult>,
) -> Option<Cow<'atomic, TCallable>> {
    let intersected = atomic
        .get_intersection_types()
        .into_iter()
        .flatten()
        .find_map(|intersection| cast_atomic_to_callable(intersection, codebase, template_result.as_deref_mut()));

    // A bare `callable` beside a class says nothing the class's own `__invoke` does not.
    match intersected.as_deref() {
        Some(TCallable::Signature(signature)) if is_bare_callable(signature) => {
            cast_own_atomic_to_callable(atomic, codebase, template_result).or(intersected)
        }
        Some(TCallable::Signature(signature))
            if !signature.is_closure
                && matches!(atomic, TAtomic::Object(TObject::Named(named)) if named.get_name().as_bytes().eq_ignore_ascii_case(b"Closure")) =>
        {
            Some(Cow::Owned(TCallable::Signature(TCallableSignature { is_closure: true, ..signature.clone() })))
        }
        Some(_) => intersected,
        None => cast_own_atomic_to_callable(atomic, codebase, template_result),
    }
}

fn is_bare_callable(signature: &TCallableSignature) -> bool {
    !signature.is_pure
        && !signature.is_closure
        && signature.source.is_none()
        && signature.get_return_type().is_none_or(TUnion::is_vanilla_mixed)
        && signature.get_parameters().iter().all(|parameter| {
            parameter.is_variadic() && parameter.get_type_signature().is_none_or(TUnion::is_vanilla_mixed)
        })
}

fn cast_own_atomic_to_callable<'atomic>(
    atomic: &'atomic TAtomic,
    codebase: &CodebaseMetadata,
    mut template_result: Option<&mut TemplateResult>,
) -> Option<Cow<'atomic, TCallable>> {
    if let TAtomic::GenericParameter(generic_parameter) = atomic
        && generic_parameter.constraint.is_single()
    {
        return cast_atomic_to_callable(generic_parameter.constraint.get_single(), codebase, template_result);
    }

    if let TAtomic::Callable(callable) = atomic {
        return Some(Cow::Borrowed(callable));
    }

    if let Some(literal_string) = atomic.get_literal_string_value() {
        let literal_string = strip_root_separator(literal_string);

        // Check if this is a static method callable in the format "ClassName::methodName"
        if let Some(idx) = memchr::memmem::find(literal_string, b"::") {
            let (class_part, rest) = literal_string.split_at(idx);
            return Some(Cow::Owned(get_named_method_callable(codebase, word(class_part), word(&rest[2..]))));
        }

        return Some(Cow::Owned(TCallable::Alias(FunctionLikeIdentifier::Function(word(literal_string)))));
    }

    if let TAtomic::Scalar(TScalar::String(string_scalar)) = atomic
        && string_scalar.is_callable
    {
        return Some(Cow::Owned(TCallable::Signature(TCallableSignature::mixed(false))));
    }

    if let TAtomic::Object(TObject::Named(named_object)) = atomic {
        if named_object.get_name().as_bytes().eq_ignore_ascii_case(b"Closure") {
            return Some(Cow::Owned(TCallable::Signature(TCallableSignature::mixed(true))));
        }

        let method_identifier = MethodIdentifier::new(named_object.get_name(), word("__invoke"));
        let method_identifier = codebase.get_declaring_method_identifier(&method_identifier);
        if codebase.method_exists(
            method_identifier.get_class_name().as_bytes(),
            method_identifier.get_method_name().as_bytes(),
        ) {
            if let Some(signature) = get_generic_invokable_signature(codebase, named_object, method_identifier) {
                return Some(Cow::Owned(TCallable::Signature(signature)));
            }

            populate_template_result(
                template_result.as_deref_mut(),
                codebase,
                named_object.get_name(),
                named_object.get_type_parameters(),
            );

            return Some(Cow::Owned(TCallable::Alias(method_identifier.into())));
        }
    }

    if let TAtomic::Object(TObject::Enum(enum_object)) = atomic {
        let method_identifier = MethodIdentifier::new(enum_object.get_name(), word("__invoke"));
        if codebase.method_exists(method_identifier.get_class_name().as_bytes(), b"__invoke") {
            return Some(Cow::Owned(TCallable::Alias(method_identifier.into())));
        }
    }

    if let TAtomic::Object(TObject::HasMethod(has_method)) = atomic
        && has_method.has_method(b"__invoke")
    {
        return Some(Cow::Owned(TCallable::Signature(TCallableSignature::mixed(false))));
    }

    if let TAtomic::Array(TArray::List(TList { known_elements: Some(known_elements), .. })) = atomic {
        return handle_array_callable(known_elements, codebase, template_result);
    }

    if let TAtomic::Array(TArray::Keyed(TKeyedArray { known_items: Some(known_items), .. })) = atomic {
        let key_0 = ArrayKey::Integer(0);
        let key_1 = ArrayKey::Integer(1);

        if let (Some(class_item), Some(method_item)) = (known_items.get(&key_0), known_items.get(&key_1)) {
            let known_elements = BTreeMap::from([(0, class_item.clone()), (1, method_item.clone())]);
            return handle_array_callable(&known_elements, codebase, template_result);
        }
    }

    None
}

fn get_splittable_array_callable(atomic: &TAtomic) -> Option<(&TUnion, &TUnion)> {
    let ((_, receiver), (_, method)) = match atomic {
        TAtomic::Array(TArray::List(TList { known_elements: Some(elements), .. })) => {
            (elements.get(&0)?, elements.get(&1)?)
        }
        TAtomic::Array(TArray::Keyed(TKeyedArray { known_items: Some(items), .. })) => {
            (items.get(&ArrayKey::Integer(0))?, items.get(&ArrayKey::Integer(1))?)
        }
        _ => return None,
    };

    let has_one_receiver = match receiver.types.as_ref() {
        [TAtomic::GenericParameter(parameter)] => parameter.constraint.is_single(),
        types => types.len() == 1,
    };

    ((!has_one_receiver || !method.is_single())
        && method.types.iter().all(|name| name.get_literal_string_value().is_some()))
    .then_some((receiver, method))
}

fn split_receiver(receiver: &TAtomic) -> Vec<TAtomic> {
    let TAtomic::GenericParameter(parameter) = receiver else {
        return vec![receiver.clone()];
    };

    parameter
        .constraint
        .types
        .iter()
        .map(|constraint| {
            TAtomic::GenericParameter(TGenericParameter {
                constraint: Arc::new(TUnion::from_atomic(constraint.clone())),
                ..parameter.clone()
            })
        })
        .collect()
}

#[must_use]
pub fn split_array_callable(atomic: &TAtomic) -> Option<Vec<TAtomic>> {
    let (receiver, method) = get_splittable_array_callable(atomic)?;

    let mut parts = vec![];
    for receiver in receiver.types.iter().flat_map(split_receiver) {
        for name in method.types.iter() {
            let (receiver, name) = (TUnion::from_atomic(receiver.clone()), TUnion::from_atomic(name.clone()));
            let mut part = atomic.clone();
            match &mut part {
                TAtomic::Array(TArray::List(TList { known_elements: Some(elements), .. })) => {
                    let elements = Arc::make_mut(elements);
                    elements.entry(0).and_modify(|item| item.1 = receiver);
                    elements.entry(1).and_modify(|item| item.1 = name);
                }
                TAtomic::Array(TArray::Keyed(TKeyedArray { known_items: Some(items), .. })) => {
                    let items = Arc::make_mut(items);
                    items.entry(ArrayKey::Integer(0)).and_modify(|item| item.1 = receiver);
                    items.entry(ArrayKey::Integer(1)).and_modify(|item| item.1 = name);
                }
                _ => {}
            }

            parts.push(part);
        }
    }

    Some(parts)
}

#[must_use]
pub fn split_array_callables(types: &[TAtomic]) -> Cow<'_, [TAtomic]> {
    if !types.iter().any(|atomic| get_splittable_array_callable(atomic).is_some()) {
        return Cow::Borrowed(types);
    }

    Cow::Owned(
        types.iter().flat_map(|atomic| split_array_callable(atomic).unwrap_or_else(|| vec![atomic.clone()])).collect(),
    )
}

#[must_use]
pub fn get_instance_method_named_by_class(atomic: &TAtomic, codebase: &CodebaseMetadata) -> Option<MethodIdentifier> {
    let names_a_class = match atomic {
        TAtomic::Array(TArray::List(TList { known_elements: Some(elements), .. })) => {
            matches!(elements.get(&0)?.1.types.as_ref(), [TAtomic::Scalar(_)])
        }
        TAtomic::Array(TArray::Keyed(TKeyedArray { known_items: Some(items), .. })) => {
            matches!(items.get(&ArrayKey::Integer(0))?.1.types.as_ref(), [TAtomic::Scalar(_)])
        }
        _ => atomic.get_literal_string_value().is_some(),
    };

    if !names_a_class {
        return None;
    }

    let function_like = match cast_atomic_to_callable(atomic, codebase, None)?.as_ref() {
        TCallable::Alias(function_like) => *function_like,
        TCallable::Signature(signature) => signature.get_source()?,
    };

    let method = codebase.get_declaring_method_identifier(&function_like.as_method_identifier()?);
    let is_static = codebase.get_method_by_id(&method)?.method_metadata.as_ref()?.is_static;

    (!is_static).then_some(method)
}

#[must_use]
pub fn can_atomic_be_callable(atomic: &TAtomic, codebase: &CodebaseMetadata) -> bool {
    if cast_atomic_to_callable(atomic, codebase, None).is_some() {
        return true;
    }

    match atomic {
        TAtomic::Object(TObject::Any) | TAtomic::Scalar(TScalar::String(_) | TScalar::Generic | TScalar::ArrayKey) => {
            true
        }
        TAtomic::Array(array) => can_array_be_callable(array),
        TAtomic::Object(TObject::Named(named_object)) => codebase.is_inheritable(named_object.get_name().as_bytes()),
        TAtomic::Reference(TReference::Symbol { .. }) => true,
        TAtomic::GenericParameter(generic_parameter) => {
            generic_parameter.constraint.types.iter().any(|atomic| can_atomic_be_callable(atomic, codebase))
        }
        TAtomic::Derived(TDerived::Intersection(intersection)) => {
            intersection.get_base_type().types.iter().any(|atomic| can_atomic_be_callable(atomic, codebase))
        }
        _ => false,
    }
}

/// Whether an array can be `[class-or-object, method]`: exactly the keys 0 and 1, an object or
/// string at 0 and a string at 1.
fn can_array_be_callable(array: &TArray) -> bool {
    let (class_or_object, method) = match array {
        TArray::List(list) => {
            if list.known_count.is_some_and(|count| count != 2)
                || list
                    .known_elements
                    .as_ref()
                    .is_some_and(|elements| elements.range(2..).any(|(_, item)| is_certain_item(item)))
            {
                return false;
            }

            let item = |index: usize| {
                list.known_elements
                    .as_ref()
                    .and_then(|elements| elements.get(&index))
                    .map(|(_, item)| item)
                    .or_else(|| (!list.element_type.is_never()).then_some(list.element_type.as_ref()))
            };

            (item(0), item(1))
        }
        TArray::Keyed(keyed) => {
            if keyed.known_items.as_ref().is_some_and(|items| {
                items.iter().any(|(key, item)| is_certain_item(item) && !matches!(key, ArrayKey::Integer(0 | 1)))
            }) {
                return false;
            }

            let value = keyed
                .parameters
                .as_ref()
                .filter(|(key, _)| {
                    !key.types
                        .iter()
                        .all(|key| matches!(key, TAtomic::Scalar(TScalar::String(_) | TScalar::ClassLikeString(_))))
                })
                .map(|(_, value)| value.as_ref());

            let item = |index: i64| {
                keyed
                    .known_items
                    .as_ref()
                    .and_then(|items| items.get(&ArrayKey::Integer(index)))
                    .map(|(_, item)| item)
                    .or(value)
            };

            (item(0), item(1))
        }
    };

    let can_hold = |item: Option<&TUnion>, object: bool| {
        item.is_some_and(|item| {
            item.types.iter().any(|atomic| {
                !matches!(
                    atomic,
                    TAtomic::Null
                        | TAtomic::Void
                        | TAtomic::Never
                        | TAtomic::Array(_)
                        | TAtomic::Resource(_)
                        | TAtomic::Scalar(TScalar::Bool(_) | TScalar::Integer(_) | TScalar::Float(_))
                ) && (object || !matches!(atomic, TAtomic::Object(_)))
            })
        })
    };

    can_hold(class_or_object, true) && can_hold(method, false)
}

/// Strips the leading root namespace separator PHP allows in callable strings,
/// which always name a fully qualified function-like or class.
fn strip_root_separator(name: &[u8]) -> &[u8] {
    name.trim_prefix(b"\\")
}

fn handle_array_callable(
    known_elements: &BTreeMap<usize, (bool, TUnion)>,
    codebase: &CodebaseMetadata,
    mut template_result: Option<&mut TemplateResult>,
) -> Option<Cow<'static, TCallable>> {
    let (optional, class_or_object) = known_elements.get(&0)?;
    if *optional || !class_or_object.is_single() {
        return None;
    }

    let (optional, method) = known_elements.get(&1)?;
    if *optional {
        return None;
    }

    let class_or_object = match class_or_object.get_single() {
        TAtomic::GenericParameter(parameter) if matches!(parameter.constraint.types.as_ref(), [TAtomic::Scalar(_)]) => {
            parameter.constraint.get_single()
        }
        atomic => atomic,
    };
    let method_name = word(method.get_single_literal_string_value()?);
    let magic_method: &[u8] = if matches!(class_or_object, TAtomic::Scalar(_)) { b"__callStatic" } else { b"__call" };

    // Check if the first element is a literal string (e.g., 'ClassName')
    if let Some(class_name) = class_or_object.get_literal_string_value() {
        return Some(Cow::Owned(get_named_method_callable(
            codebase,
            word(strip_root_separator(class_name)),
            method_name,
        )));
    }

    // Check if the first element is a class-string literal (e.g., ClassName::class)
    if let Some(class_name) = class_or_object.get_class_string_value() {
        return Some(Cow::Owned(get_named_method_callable(codebase, class_name, method_name)));
    }

    let class_object;
    let class_or_object = if let TAtomic::Scalar(TScalar::ClassLikeString(class_string)) = class_or_object {
        class_object = class_string.get_object_type(codebase);
        &class_object
    } else {
        class_or_object
    };

    // Collect all atomics to check - handle intersections and generic parameters
    let atomics_to_check = collect_atomics_to_check(class_or_object);

    for atomic in &atomics_to_check {
        if let Some(callable) = try_object_method(atomic, method_name, codebase, template_result.as_deref_mut()) {
            return Some(callable);
        }
    }

    atomics_to_check
        .iter()
        .filter_map(|atomic| atomic.get_object_or_enum_name())
        .any(|name| codebase.method_exists(name.as_bytes(), magic_method))
        .then(|| Cow::Owned(TCallable::Signature(TCallableSignature::mixed(false))))
}

fn collect_atomics_to_check(atomic: &TAtomic) -> Vec<&TAtomic> {
    let mut atomics = vec![atomic];

    if let Some(intersections) = atomic.get_intersection_types() {
        atomics.extend(intersections.iter().flat_map(|intersection| collect_atomics_to_check(intersection)));
    }

    if let TAtomic::GenericParameter(generic_parameter) = atomic
        && generic_parameter.constraint.is_single()
    {
        atomics.extend(collect_atomics_to_check(generic_parameter.constraint.get_single()));
    }

    atomics
}

fn try_object_method(
    atomic: &TAtomic,
    method_name: Word,
    codebase: &CodebaseMetadata,
    template_result: Option<&mut TemplateResult>,
) -> Option<Cow<'static, TCallable>> {
    let (object_name, type_parameters) = match atomic {
        TAtomic::Object(TObject::Named(named_object)) => (named_object.get_name(), named_object.get_type_parameters()),
        TAtomic::Object(TObject::Enum(enum_object)) => (enum_object.get_name(), None),
        TAtomic::Object(TObject::HasMethod(has_method)) if has_method.has_method(method_name.as_bytes()) => {
            return Some(Cow::Owned(TCallable::Signature(TCallableSignature::mixed(false))));
        }
        _ => return None,
    };

    let method_identifier = MethodIdentifier::new(object_name, method_name);
    let method_identifier = codebase.get_declaring_method_identifier(&method_identifier);

    if codebase
        .method_exists(method_identifier.get_class_name().as_bytes(), method_identifier.get_method_name().as_bytes())
    {
        if let TAtomic::Object(TObject::Named(named_object)) = atomic
            && let Some(signature) = get_generic_invokable_signature(codebase, named_object, method_identifier)
        {
            return Some(Cow::Owned(TCallable::Signature(signature)));
        }

        populate_template_result(template_result, codebase, object_name, type_parameters);

        if let Some(type_parameters) = type_parameters
            && let Some(class_metadata) = codebase.get_class_like(object_name.as_bytes())
            && let Some(mut signature) = get_signature_of_function_like_identifier(
                &FunctionLikeIdentifier::Method(object_name, method_name),
                codebase,
            )
        {
            let mut bounds = TemplateResult::default();
            for (index, parameter) in type_parameters.iter().enumerate() {
                if let Some(template_name) = class_metadata.get_template_name_for_index(index) {
                    bounds.add_lower_bound(
                        template_name,
                        GenericParent::ClassLike(class_metadata.name),
                        parameter.clone(),
                    );
                }
            }

            for parameter in signature.get_parameters_mut() {
                if let Some(parameter_type) = parameter.get_type_signature_mut() {
                    *parameter_type = inferred_type_replacer::replace(parameter_type, &bounds, codebase);
                }
            }

            if let Some(return_type) = signature.get_return_type_mut() {
                *return_type = inferred_type_replacer::replace(return_type, &bounds, codebase);
            }

            return Some(Cow::Owned(TCallable::Signature(signature)));
        }

        if codebase.get_class_like_by_name(method_identifier.get_class_name()).is_some_and(|c| c.kind.is_trait()) {
            return Some(Cow::Owned(TCallable::Alias(FunctionLikeIdentifier::Method(object_name, method_name))));
        }

        return Some(Cow::Owned(TCallable::Alias(method_identifier.into())));
    }

    None
}

/// The callable a class name and a method name give, with the templates of a generic ancestor that declares
/// the method bound to what the class passes them.
fn get_named_method_callable(codebase: &CodebaseMetadata, class_name: Word, method_name: Word) -> TCallable {
    let method_identifier = codebase.get_declaring_method_identifier(&MethodIdentifier::new(class_name, method_name));

    if let Some(signature) =
        get_generic_invokable_signature(codebase, &TNamedObject::new(class_name), method_identifier)
    {
        return TCallable::Signature(signature);
    }

    if !codebase.method_exists(class_name.as_bytes(), method_name.as_bytes())
        && codebase.method_exists(class_name.as_bytes(), b"__callStatic")
    {
        return TCallable::Signature(TCallableSignature::mixed(false));
    }

    TCallable::Alias(FunctionLikeIdentifier::Method(class_name, method_name))
}

/// The signature of `__invoke` on a generic class, with the class templates bound to what the object
/// passes them, directly or through `@extends`. `None` when there is nothing to bind or when
/// `__invoke` has templates of its own.
fn get_generic_invokable_signature(
    codebase: &CodebaseMetadata,
    object: &TNamedObject,
    method_identifier: MethodIdentifier,
) -> Option<TCallableSignature> {
    let declaring_class = codebase.get_class_like(method_identifier.get_class_name().as_bytes())?;
    if declaring_class.template_types.is_empty() {
        return None;
    }

    let method = codebase.get_method_by_id(&method_identifier)?;
    if !method.template_types.is_empty() {
        return None;
    }

    let object_class = codebase.get_class_like(object.get_name().as_bytes())?;
    let object_parameters = object.get_type_parameters().unwrap_or_default();
    let own_parameters: HashMap<Word, HashMap<GenericParent, TUnion>> = object_class
        .template_types
        .iter()
        .zip(object_parameters)
        .map(|((name, _), parameter)| {
            (*name, HashMap::from_iter([(GenericParent::ClassLike(object_class.name), parameter.clone())]))
        })
        .collect();

    let bindings: HashMap<Word, HashMap<GenericParent, TUnion>> = if object_class.name == declaring_class.name {
        own_parameters
    } else {
        let own_parameters = TemplateResult::new(IndexMap::default(), own_parameters);
        let extended_parameters = object_class.template_extended_parameters.get(&declaring_class.name)?;

        declaring_class
            .template_types
            .keys()
            .filter_map(|name| {
                let bound = inferred_type_replacer::replace(extended_parameters.get(name)?, &own_parameters, codebase);

                Some((*name, HashMap::from_iter([(GenericParent::ClassLike(declaring_class.name), bound)])))
            })
            .collect()
    };

    if bindings.is_empty() {
        return None;
    }

    let signature = get_signature_of_function_like_metadata(
        &method_identifier.into(),
        method,
        codebase,
        &TypeExpansionOptions {
            self_class: Some(declaring_class.original_name),
            static_class_type: StaticClassType::Object(TObject::Named(object.clone())),
            ..Default::default()
        },
    );

    match inferred_type_replacer::replace(
        &TUnion::from_atomic(TAtomic::Callable(TCallable::Signature(signature))),
        &TemplateResult::new(IndexMap::default(), bindings),
        codebase,
    )
    .get_single_owned()
    {
        TAtomic::Callable(TCallable::Signature(signature)) => Some(signature),
        _ => None,
    }
}

fn populate_template_result(
    template_result: Option<&mut TemplateResult>,
    codebase: &CodebaseMetadata,
    object_name: Word,
    type_parameters: Option<&[TUnion]>,
) {
    let Some(template_result) = template_result else {
        return;
    };

    let Some(class_metadata) = codebase.get_class_like(object_name.as_bytes()) else {
        return;
    };

    let Some(type_parameters) = type_parameters else {
        return;
    };

    for (index, parameter) in type_parameters.iter().enumerate() {
        let Some(template_name) = class_metadata.get_template_name_for_index(index) else {
            continue;
        };

        template_result
            .template_types
            .entry(template_name)
            .or_default()
            .push(GenericTemplate::new(GenericParent::ClassLike(object_name), parameter.clone()));
    }
}
