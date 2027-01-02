use std::borrow::Cow;
use std::sync::Arc;

use mago_allocator::Arena;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::misc::GenericParent;
use mago_codex::ttype::TType;
use mago_codex::ttype::TypeRef;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::conditional::TConditional;
use mago_codex::ttype::atomic::derived::TDerived;
use mago_codex::ttype::atomic::derived::intersection::TDerivedIntersection;
use mago_codex::ttype::atomic::mixed::TMixed;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::reference::TReference;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::expander;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::get_never;
use mago_codex::ttype::template::TemplateBound;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::template::variance::Variance;
use mago_codex::ttype::union::TUnion;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::empty_word;

use crate::context::Context;
use crate::invocation::Invocation;
use crate::invocation::template_inference::infer_templates_from_condition;

/// Resolves a type resulting from an invocation.
pub fn resolve_invocation_type<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    template_result: &TemplateResult,
    parameters: &WordMap<TUnion>,
    invocation_type: TUnion,
) -> TUnion
where
    A: Arena,
{
    let mut template_result = Cow::Borrowed(template_result);

    'populate_templates: {
        if let Some(function_like_identifier) = invocation.target.get_function_like_identifier() {
            let generic_parent = match function_like_identifier {
                FunctionLikeIdentifier::Method(class, method) => GenericParent::FunctionLike((*class, *method)),
                FunctionLikeIdentifier::Function(function) => GenericParent::FunctionLike((empty_word(), *function)),
                _ => {
                    break 'populate_templates;
                }
            };

            let method_templates = invocation.target.get_template_types();

            let all_template_names: Vec<_> = method_templates
                .map(|m| m.keys().copied().collect::<Vec<_>>())
                .unwrap_or_default()
                .into_iter()
                .chain(template_result.template_types.keys().copied())
                .collect();

            for template_name in all_template_names {
                let has_bound_for_method = template_result
                    .lower_bounds
                    .get(&template_name)
                    .and_then(|bounds| bounds.get(&generic_parent))
                    .is_some_and(|bounds| !bounds.is_empty());

                let method_parents: Vec<_> = method_templates
                    .and_then(|m| m.get(&template_name))
                    .map(|t| vec![&t.defining_entity])
                    .unwrap_or_default();

                let result_parents: Vec<_> = template_result
                    .template_types
                    .get(&template_name)
                    .map(|v| v.iter().map(|t| &t.defining_entity).collect())
                    .unwrap_or_default();

                let has_bound_for_template_parent =
                    method_parents.iter().chain(result_parents.iter()).any(|constraint_parent| {
                        template_result
                            .lower_bounds
                            .get(&template_name)
                            .and_then(|bounds| bounds.get(*constraint_parent))
                            .is_some_and(|bounds| !bounds.is_empty())
                    });

                if !has_bound_for_method && !has_bound_for_template_parent {
                    let mut owned_template_result = template_result.into_owned();

                    owned_template_result
                        .lower_bounds
                        .entry(template_name)
                        .or_default()
                        .insert(generic_parent, vec![TemplateBound::new(get_never(), 1, None)]);

                    template_result = Cow::Owned(owned_template_result);
                }
            }
        }
    }

    resolve_union(context, invocation, &template_result, parameters, invocation_type)
}

fn resolve_union<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    template_result: &TemplateResult,
    parameters: &WordMap<TUnion>,
    union_to_resolve: TUnion,
) -> TUnion
where
    A: Arena,
{
    let mut resulting_union = union_to_resolve;
    if resulting_union.types.iter().any(needs_invocation_resolution) {
        let mut resulting_atomics = Vec::with_capacity(resulting_union.types.len());
        for atomic_to_resolve in resulting_union.types.into_owned() {
            let return_atomics = resolve_atomic(context, invocation, template_result, parameters, atomic_to_resolve);
            resulting_atomics.extend(return_atomics);
        }

        resulting_union.types = Cow::Owned(resulting_atomics);
    }

    // A `static` or `$this` that only a template argument brings in names the caller's class, not the receiver.
    let declares_static = resulting_union.any_child_node(|node| match node {
        TypeRef::Atomic(TAtomic::Object(TObject::Named(named))) => named.is_static || named.is_this,
        TypeRef::Atomic(TAtomic::Reference(TReference::Member { class_like_name, .. })) => {
            class_like_name.as_bytes().eq_ignore_ascii_case(b"static")
        }
        TypeRef::Atomic(TAtomic::GenericParameter(parameter)) => {
            inherits_static_argument(invocation, parameter.defining_entity, parameter.parameter_name)
        }
        _ => false,
    });

    if !template_result.lower_bounds.is_empty() || resulting_union.has_template_types() {
        // Replace templates first so derived types (e.g. `template-type<T, ...>`)
        // see concrete object/target types before expansion runs their resolution logic.
        // Running expansion first would eagerly walk the abstract `T`'s constraint and lose the substitution site.
        let upper_only = with_upper_bounds_for_input_only_templates(context, &resulting_union, template_result);
        resulting_union = inferred_type_replacer::replace(
            &resulting_union,
            upper_only.as_ref().unwrap_or(template_result),
            context.codebase,
        );

        expander::expand_union(context.codebase, &mut resulting_union, &TypeExpansionOptions::default());
    }

    let static_class_type;
    let mut self_class;
    let allow_mixin_static_rebind;

    if let Some(method_context) = invocation.target.get_method_context() {
        allow_mixin_static_rebind = method_context.declaring_object_type.is_some();
        static_class_type = if declares_static || allow_mixin_static_rebind {
            method_context.class_type.clone()
        } else {
            StaticClassType::default()
        };
        self_class = Some(method_context.class_like_metadata.name);

        if let Some(declaring_method_id) = &method_context.declaring_method_id {
            let declaring_class_name = declaring_method_id.get_class_name();
            if declaring_class_name != method_context.class_like_metadata.name
                && let Some(declaring_class_meta) = context.codebase.get_class_like(declaring_class_name.as_bytes())
                && declaring_class_meta.kind.is_trait()
            {
                let mut trait_user = Some(method_context.class_like_metadata);
                while let Some(candidate) = trait_user
                    && !candidate.direct_trait_names().any(|name| name == declaring_class_meta.name)
                {
                    trait_user = candidate
                        .direct_parent_class
                        .and_then(|parent| context.codebase.get_class_like_by_name(parent));
                }

                let trait_user_name =
                    trait_user.map_or(method_context.class_like_metadata.name, |user| user.original_name);
                self_class = Some(trait_user_name);

                let mut new_atomics = Vec::with_capacity(resulting_union.types.len());
                for atomic in resulting_union.types.as_ref() {
                    match atomic {
                        TAtomic::Object(TObject::Named(named_object))
                            if named_object.name.as_bytes().eq_ignore_ascii_case(declaring_class_name.as_bytes()) =>
                        {
                            let mut new_object = named_object.clone();
                            new_object.name = trait_user_name;
                            new_atomics.push(TAtomic::Object(TObject::Named(new_object)));
                        }
                        _ => new_atomics.push(atomic.clone()),
                    }
                }

                resulting_union.types = Cow::Owned(new_atomics);
            }
        }
    } else {
        static_class_type = StaticClassType::default();
        self_class = None;
        allow_mixin_static_rebind = false;
    }

    let has_lexically_bound_parameter =
        resulting_union.any_child_node(|node| matches!(node, TypeRef::Atomic(TAtomic::Variable(_))));
    if !has_lexically_bound_parameter {
        expander::expand_union(
            context.codebase,
            &mut resulting_union,
            &TypeExpansionOptions { self_class, static_class_type, allow_mixin_static_rebind, ..Default::default() },
        );
    }

    resulting_union
}

fn inherits_static_argument(invocation: &Invocation<'_, '_, '_>, defining_entity: GenericParent, name: Word) -> bool {
    let GenericParent::ClassLike(class) = defining_entity else {
        return false;
    };

    invocation
        .target
        .get_method_context()
        .and_then(|context| context.class_like_metadata.template_extended_parameters.get(&class)?.get(&name))
        .is_some_and(|argument| {
            argument.any_child_node(
                |node| matches!(node, TypeRef::Atomic(TAtomic::Object(TObject::Named(named))) if named.is_static),
            )
        })
}

fn needs_invocation_resolution(atomic: &TAtomic) -> bool {
    matches!(atomic, TAtomic::Variable(_) | TAtomic::Conditional(_) | TAtomic::Derived(_))
        || atomic.any_child_node(|node| matches!(node, TypeRef::Atomic(TAtomic::Variable(_))))
}

fn resolve_atomic<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    template_result: &TemplateResult,
    parameters: &WordMap<TUnion>,
    atomic_to_resolve: TAtomic,
) -> Vec<TAtomic>
where
    A: Arena,
{
    if !needs_invocation_resolution(&atomic_to_resolve) {
        return vec![atomic_to_resolve];
    }

    match atomic_to_resolve {
        TAtomic::Variable(variable) => {
            if variable.as_bytes().eq_ignore_ascii_case(b"$this")
                && let Some(method_context) = invocation.target.get_method_context()
                && let StaticClassType::Object(this_type) = &method_context.class_type
            {
                return vec![TAtomic::Object(this_type.clone())];
            }

            parameters
                .get(&variable)
                .map(|argument_type| {
                    inferred_type_replacer::replace(argument_type, template_result, context.codebase).types.into_owned()
                })
                .unwrap_or_else(|| vec![TAtomic::Mixed(TMixed::new())])
        }
        TAtomic::Conditional(conditional) => {
            resolve_conditional(context, invocation, template_result, parameters, conditional)
        }
        TAtomic::Derived(mut derived) => {
            resolve_derived(context, invocation, template_result, parameters, &mut derived);

            vec![TAtomic::Derived(derived)]
        }
        TAtomic::Array(mut array) => {
            match &mut array {
                TArray::List(list) => {
                    *std::sync::Arc::make_mut(&mut list.element_type) =
                        resolve_union(context, invocation, template_result, parameters, (*list.element_type).clone());

                    if let Some(known_elements) = list.known_elements.as_mut().map(Arc::make_mut) {
                        for (_, element_type) in known_elements.values_mut() {
                            *element_type =
                                resolve_union(context, invocation, template_result, parameters, element_type.clone());
                        }
                    }
                }
                TArray::Keyed(keyed) => {
                    if let Some((key_type, value_type)) = &mut keyed.parameters {
                        *std::sync::Arc::make_mut(key_type) =
                            resolve_union(context, invocation, template_result, parameters, (**key_type).clone());
                        *std::sync::Arc::make_mut(value_type) =
                            resolve_union(context, invocation, template_result, parameters, (**value_type).clone());
                    }

                    if let Some(known_items) = &mut keyed.known_items {
                        for (_, item_type) in Arc::make_mut(known_items).values_mut() {
                            *item_type =
                                resolve_union(context, invocation, template_result, parameters, item_type.clone());
                        }
                    }
                }
            }

            vec![TAtomic::Array(array)]
        }
        TAtomic::Iterable(mut iterable) => {
            *iterable.get_key_type_mut() =
                resolve_union(context, invocation, template_result, parameters, iterable.get_key_type().clone());
            *iterable.get_value_type_mut() =
                resolve_union(context, invocation, template_result, parameters, iterable.get_value_type().clone());
            resolve_intersection_types(
                context,
                invocation,
                template_result,
                parameters,
                iterable.get_intersection_types_mut(),
            );

            vec![TAtomic::Iterable(iterable)]
        }
        TAtomic::Object(mut object) => {
            match &mut object {
                TObject::Named(named) => {
                    if let Some(type_parameters) = named.get_type_parameters_mut() {
                        for type_parameter in type_parameters {
                            *type_parameter =
                                resolve_union(context, invocation, template_result, parameters, type_parameter.clone());
                        }
                    }
                }
                TObject::WithProperties(shape) => {
                    for (_, property_type) in shape.known_properties.values_mut() {
                        *property_type =
                            resolve_union(context, invocation, template_result, parameters, property_type.clone());
                    }
                }
                _ => {}
            }

            resolve_intersection_types(
                context,
                invocation,
                template_result,
                parameters,
                object.get_intersection_types_mut(),
            );

            vec![TAtomic::Object(object)]
        }
        TAtomic::Callable(mut callable) => {
            if let TCallable::Signature(signature) = &mut callable {
                let mut scoped_parameters = parameters.clone();
                for parameter in signature.get_parameters() {
                    if let Some(parameter_name) = parameter.get_name() {
                        scoped_parameters
                            .insert(parameter_name.0, TUnion::from_atomic(TAtomic::Variable(parameter_name.0)));
                    }
                }

                for parameter in signature.get_parameters_mut() {
                    if let Some(parameter_type) = parameter.get_type_signature_mut() {
                        *parameter_type = resolve_union(
                            context,
                            invocation,
                            template_result,
                            &scoped_parameters,
                            parameter_type.clone(),
                        );
                    }

                    if let Some(out_type) = parameter.get_out_type_mut() {
                        *out_type =
                            resolve_union(context, invocation, template_result, &scoped_parameters, out_type.clone());
                    }

                    if let Some(closure_this_type) = parameter.get_closure_this_type_mut() {
                        *closure_this_type = resolve_union(
                            context,
                            invocation,
                            template_result,
                            &scoped_parameters,
                            closure_this_type.clone(),
                        );
                    }
                }

                if let Some(return_type) = signature.get_return_type_mut() {
                    *return_type =
                        resolve_union(context, invocation, template_result, &scoped_parameters, return_type.clone());
                }

                for constraint in Arc::make_mut(&mut signature.constraints).iter_mut() {
                    constraint.input_type = Arc::new(resolve_union(
                        context,
                        invocation,
                        template_result,
                        &scoped_parameters,
                        (*constraint.input_type).clone(),
                    ));
                    constraint.parameter_type = Arc::new(resolve_union(
                        context,
                        invocation,
                        template_result,
                        &scoped_parameters,
                        (*constraint.parameter_type).clone(),
                    ));
                }
            }

            vec![TAtomic::Callable(callable)]
        }
        TAtomic::GenericParameter(mut generic) => {
            generic.constraint = std::sync::Arc::new(resolve_union(
                context,
                invocation,
                template_result,
                parameters,
                (*generic.constraint).clone(),
            ));
            resolve_intersection_types(
                context,
                invocation,
                template_result,
                parameters,
                generic.intersection_types.as_mut(),
            );

            vec![TAtomic::GenericParameter(generic)]
        }
        TAtomic::Reference(mut reference) => {
            if let TReference::Symbol { parameters: type_parameters, intersection_types, .. } = &mut reference {
                if let Some(type_parameters) = type_parameters {
                    for type_parameter in type_parameters {
                        *type_parameter =
                            resolve_union(context, invocation, template_result, parameters, type_parameter.clone());
                    }
                }

                resolve_intersection_types(
                    context,
                    invocation,
                    template_result,
                    parameters,
                    intersection_types.as_deref_mut(),
                );
            }

            vec![TAtomic::Reference(reference)]
        }
        TAtomic::Scalar(TScalar::ClassLikeString(class_string)) => {
            resolve_class_like_string(context, invocation, template_result, parameters, class_string)
        }
        atomic => vec![atomic],
    }
}

fn resolve_intersection_types<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    template_result: &TemplateResult,
    parameters: &WordMap<TUnion>,
    intersection_types: Option<&mut Vec<TAtomic>>,
) where
    A: Arena,
{
    let Some(intersection_types) = intersection_types else {
        return;
    };

    *intersection_types = resolve_union(
        context,
        invocation,
        template_result,
        parameters,
        TUnion::from_vec(std::mem::take(intersection_types)),
    )
    .types
    .into_owned();
}

fn resolve_class_like_string<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    template_result: &TemplateResult,
    parameters: &WordMap<TUnion>,
    class_string: TClassLikeString,
) -> Vec<TAtomic>
where
    A: Arena,
{
    let (kind, constraint, generic) = match class_string {
        TClassLikeString::OfType { kind, constraint } => (kind, constraint, None),
        TClassLikeString::Generic { kind, parameter_name, defining_entity, constraint } => {
            (kind, constraint, Some((parameter_name, defining_entity)))
        }
        class_string => return vec![TAtomic::Scalar(TScalar::ClassLikeString(class_string))],
    };

    resolve_union(
        context,
        invocation,
        template_result,
        parameters,
        TUnion::from_vec(vec![Arc::unwrap_or_clone(constraint)]),
    )
    .types
    .into_owned()
    .into_iter()
    .map(|constraint| {
        let class_string = if let Some((parameter_name, defining_entity)) = generic {
            TClassLikeString::generic(kind, parameter_name, defining_entity, constraint)
        } else {
            TClassLikeString::of_type(kind, constraint)
        };

        TAtomic::Scalar(TScalar::ClassLikeString(class_string))
    })
    .collect()
}

fn resolve_derived<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    template_result: &TemplateResult,
    parameters: &WordMap<TUnion>,
    derived: &mut TDerived,
) where
    A: Arena,
{
    match derived {
        TDerived::KeyOf(key_of) => {
            *key_of.get_target_type_mut() =
                resolve_union(context, invocation, template_result, parameters, key_of.get_target_type().clone());
        }
        TDerived::ValueOf(value_of) => {
            *value_of.get_target_type_mut() =
                resolve_union(context, invocation, template_result, parameters, value_of.get_target_type().clone());
        }
        TDerived::IntMask(int_mask) => {
            for value in int_mask.get_values_mut() {
                *value = resolve_union(context, invocation, template_result, parameters, value.clone());
            }
        }
        TDerived::IntMaskOf(int_mask_of) => {
            *int_mask_of.get_target_type_mut() =
                resolve_union(context, invocation, template_result, parameters, int_mask_of.get_target_type().clone());
        }
        TDerived::PropertiesOf(properties_of) => {
            *properties_of.get_target_type_mut() = resolve_union(
                context,
                invocation,
                template_result,
                parameters,
                properties_of.get_target_type().clone(),
            );
        }
        TDerived::IndexAccess(index_access) => {
            *index_access.get_target_type_mut() =
                resolve_union(context, invocation, template_result, parameters, index_access.get_target_type().clone());
            *index_access.get_index_type_mut() =
                resolve_union(context, invocation, template_result, parameters, index_access.get_index_type().clone());
        }
        TDerived::New(new_type) => {
            *new_type.get_target_type_mut() =
                resolve_union(context, invocation, template_result, parameters, new_type.get_target_type().clone());
        }
        TDerived::TemplateType(template_type) => {
            *template_type.get_object_mut() =
                resolve_union(context, invocation, template_result, parameters, template_type.get_object().clone());
            *template_type.get_class_name_mut() =
                resolve_union(context, invocation, template_result, parameters, template_type.get_class_name().clone());
            *template_type.get_template_name_mut() = resolve_union(
                context,
                invocation,
                template_result,
                parameters,
                template_type.get_template_name().clone(),
            );
        }
        TDerived::Intersection(intersection) => {
            let resolved_base =
                resolve_union(context, invocation, template_result, parameters, intersection.get_base_type().clone());
            *intersection.get_base_type_mut() = resolved_base;
            for member in intersection.get_intersection_types_mut().into_iter().flatten() {
                let resolved = resolve_union(
                    context,
                    invocation,
                    template_result,
                    parameters,
                    TUnion::from_atomic(member.clone()),
                );
                *member = if resolved.is_single() {
                    resolved.get_single_owned()
                } else {
                    TAtomic::Derived(TDerived::Intersection(TDerivedIntersection::new(resolved)))
                };
            }
        }
    }
}

fn mentions_static(union: &TUnion) -> bool {
    union.types.iter().any(|atomic| match atomic {
        TAtomic::Object(TObject::Named(named)) => named.is_static,
        TAtomic::Reference(TReference::Member { class_like_name, .. }) => {
            class_like_name.as_bytes().eq_ignore_ascii_case(b"static")
        }
        _ => false,
    })
}

fn has_exact_static_class<A>(context: &Context<'_, '_, A>, invocation: &Invocation<'_, '_, '_>) -> bool
where
    A: Arena,
{
    let Some(method_context) = invocation.target.get_method_context() else {
        return true;
    };

    let class_name = match &method_context.class_type {
        StaticClassType::Exact(_) | StaticClassType::Object(TObject::Enum(_)) => return true,
        StaticClassType::Object(TObject::Named(named)) if !named.is_static => named.name,
        StaticClassType::Name(name) => *name,
        _ => return false,
    };

    context.codebase.get_class_like_by_name(class_name).is_some_and(|metadata| metadata.flags.is_final())
}

fn resolve_conditional<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    template_result: &TemplateResult,
    parameters: &WordMap<TUnion>,
    conditional: TConditional,
) -> Vec<TAtomic>
where
    A: Arena,
{
    let target_is_late_static = mentions_static(&conditional.target)
        && !mentions_static(&conditional.subject)
        && !has_exact_static_class(context, invocation);

    let subject = resolve_union(context, invocation, template_result, parameters, (*conditional.subject).clone());
    let with_condition =
        infer_templates_from_condition(context, invocation, &conditional.target, &subject, template_result);
    let template_result = with_condition.as_ref().unwrap_or(template_result);
    let target = resolve_union(context, invocation, template_result, parameters, (*conditional.target).clone());
    let then_type = resolve_union(context, invocation, template_result, parameters, (*conditional.then).clone());
    let otherwise_type =
        resolve_union(context, invocation, template_result, parameters, (*conditional.otherwise).clone());
    let negated = conditional.negated;

    if target_is_late_static {
        let subject_is_receiver = invocation.target.get_method_context().is_some_and(|method_context| {
            matches!(&method_context.class_type, StaticClassType::Object(TObject::Named(receiver)) if receiver.is_this
                && subject.types.iter().all(|atomic| matches!(atomic, TAtomic::Object(TObject::Named(object))
                    if object.is_this && object.name.as_bytes().eq_ignore_ascii_case(receiver.name.as_bytes()))))
        });

        if subject_is_receiver {
            return if negated { otherwise_type.types.into_owned() } else { then_type.types.into_owned() };
        }

        return then_type.types.iter().chain(otherwise_type.types.iter()).cloned().collect();
    }

    let mut subject = inferred_type_replacer::replace(&subject, template_result, context.codebase);
    let target = inferred_type_replacer::replace(&target, template_result, context.codebase);

    if let [TAtomic::Variable(parameter_name)] = conditional.subject.types.as_ref() {
        drop_rejected_arguments(context, invocation, *parameter_name, &mut subject);
    }

    if [&subject, &target]
        .iter()
        .any(|union| union.any_child_node(|node| matches!(node, TypeRef::Atomic(TAtomic::Variable(_)))))
    {
        return vec![TAtomic::Conditional(TConditional::new(
            Arc::new(subject),
            Arc::new(target),
            Arc::new(then_type),
            Arc::new(otherwise_type),
            negated,
        ))];
    }

    if !subject.is_never() && target.is_never() {
        return if negated { then_type.types.into_owned() } else { otherwise_type.types.into_owned() };
    }

    // `is non-empty-mixed` asks whether the value is truthy, which containment in `mixed` cannot answer.
    if !subject.is_never()
        && target.types.iter().all(|atomic| matches!(atomic, TAtomic::Mixed(mixed) if mixed.is_truthy()))
    {
        let holds = if subject.is_always_truthy() {
            Some(true)
        } else if subject.is_always_falsy() {
            Some(false)
        } else {
            None
        };

        return match holds.map(|holds| holds != negated) {
            Some(true) => then_type.types.into_owned(),
            Some(false) => otherwise_type.types.into_owned(),
            None => add_union_type(then_type, &otherwise_type, context.codebase, CombinerOptions::default())
                .types
                .into_owned(),
        };
    }

    if !subject.is_never() {
        let mut comparison_result = ComparisonResult::new();
        let subject_is_contained = union_comparator::is_contained_by(
            context.codebase,
            &subject,
            &target,
            false,
            false,
            true,
            &mut comparison_result,
        );

        // `NAN` is identical to nothing, yet it is a float: a contained subject is never disjoint.
        if subject_is_contained && !may_name_no_class(context, &subject, &target) {
            return if negated { otherwise_type.types.into_owned() } else { then_type.types.into_owned() };
        }

        let target_int_or_float = if target.is_single() { target.effective_int_or_float() } else { None };
        let target_is_null = target.is_null();
        let are_parts_disjoint = subject.types.iter().all(|subject_part| {
            if target_is_null && matches!(subject_part, TAtomic::Mixed(mixed) if mixed.is_non_null()) {
                return true;
            }

            let subject_part = TUnion::from_atomic(subject_part.clone());

            matches!(
                (subject_part.effective_int_or_float(), target_int_or_float),
                (Some(true), Some(false)) | (Some(false), Some(true))
            ) || !union_comparator::can_be_identical(context.codebase, &subject_part, &target)
                || !union_comparator::can_expression_types_be_identical(
                    context.codebase,
                    &subject_part,
                    &target,
                    true,
                    false,
                )
        });

        let are_disjoint = are_parts_disjoint
            || (subject.is_always_truthy() && target.is_always_falsy())
            || shapes_are_disjoint(context, &subject, &target);

        if are_disjoint {
            return if negated { then_type.types.into_owned() } else { otherwise_type.types.into_owned() };
        }

        let parts: Vec<TAtomic> = subject
            .types
            .iter()
            .flat_map(|atomic| match atomic {
                TAtomic::Scalar(scalar) if scalar.is_general_bool() => {
                    vec![TAtomic::Scalar(TScalar::r#true()), TAtomic::Scalar(TScalar::r#false())]
                }
                _ => vec![atomic.clone()],
            })
            .collect();

        if parts.len() > 1
            && let [TAtomic::GenericParameter(parameter)] = conditional.subject.types.as_ref()
        {
            let mut resolved = get_never();
            for part in parts {
                let mut part_result = template_result.clone();
                part_result
                    .lower_bounds
                    .entry(parameter.parameter_name)
                    .or_default()
                    .insert(parameter.defining_entity, vec![TemplateBound::new(TUnion::from_atomic(part), 0, None)]);

                let part_type = TUnion::from_vec(resolve_conditional(
                    context,
                    invocation,
                    &part_result,
                    parameters,
                    conditional.clone(),
                ));

                resolved = add_union_type(resolved, &part_type, context.codebase, CombinerOptions::default());
            }

            return resolved.types.into_owned();
        }

        // `$value is X` where `$value` is declared as a bare template: each part of the argument binds both.
        if parts.len() > 1
            && let [TAtomic::Variable(parameter_name)] = conditional.subject.types.as_ref()
            && let Some(TAtomic::GenericParameter(parameter)) = invocation
                .target
                .get_function_like_metadata()
                .and_then(|metadata| metadata.parameters.iter().find(|candidate| candidate.name.0 == *parameter_name))
                .and_then(|candidate| candidate.type_metadata.as_ref())
                .filter(|type_metadata| type_metadata.type_union.is_single())
                .map(|type_metadata| type_metadata.type_union.get_single())
        {
            let mut resolved = get_never();
            for part in parts {
                let mut part_result = template_result.clone();
                part_result.lower_bounds.entry(parameter.parameter_name).or_default().insert(
                    parameter.defining_entity,
                    vec![TemplateBound::new(TUnion::from_atomic(part.clone()), 0, None)],
                );

                let mut part_parameters = parameters.clone();
                part_parameters.insert(*parameter_name, TUnion::from_atomic(part));

                let part_type = TUnion::from_vec(resolve_conditional(
                    context,
                    invocation,
                    &part_result,
                    &part_parameters,
                    conditional.clone(),
                ));

                resolved = add_union_type(resolved, &part_type, context.codebase, CombinerOptions::default());
            }

            return resolved.types.into_owned();
        }
    }

    add_union_type(then_type, &otherwise_type, context.codebase, CombinerOptions::default()).types.into_owned()
}

fn may_name_no_class<A>(context: &Context<'_, '_, A>, subject: &TUnion, target: &TUnion) -> bool
where
    A: Arena,
{
    target.types.iter().all(|atomic| matches!(atomic, TAtomic::Scalar(TScalar::ClassLikeString(_))))
        && subject.types.iter().any(|atomic| {
            matches!(atomic, TAtomic::Scalar(TScalar::String(string))
                if string.get_known_literal_value().is_some_and(|name| !context.codebase.class_like_exists(name)))
        })
}

/// A call that returns was given an argument its parameter accepts. Only a native type of arrays,
/// objects and callables is trusted here: a scalar type may coerce what it is given.
fn drop_rejected_arguments<A>(
    context: &Context<'_, '_, A>,
    invocation: &Invocation<'_, '_, '_>,
    parameter_name: Word,
    subject: &mut TUnion,
) where
    A: Arena,
{
    let Some(native) = invocation
        .target
        .get_function_like_metadata()
        .and_then(|metadata| metadata.parameters.iter().find(|parameter| parameter.name.0 == parameter_name))
        .and_then(|parameter| parameter.type_declaration_metadata.as_ref())
        .filter(|declaration| !declaration.from_docblock)
        .map(|declaration| &declaration.type_union)
    else {
        return;
    };

    if !native.types.iter().all(|atomic| {
        matches!(atomic, TAtomic::Array(_) | TAtomic::Iterable(_) | TAtomic::Object(_) | TAtomic::Callable(_))
    }) {
        return;
    }

    let accepted: Vec<TAtomic> = subject
        .types
        .iter()
        .filter(|atomic| {
            union_comparator::can_be_identical(context.codebase, &TUnion::from_atomic((*atomic).clone()), native)
        })
        .cloned()
        .collect();

    if !accepted.is_empty() && accepted.len() < subject.types.len() {
        *subject = TUnion::from_vec(accepted);
    }
}

fn shapes_are_disjoint<A>(context: &Context<'_, '_, A>, subject: &TUnion, target: &TUnion) -> bool
where
    A: Arena,
{
    subject.types.iter().all(|subject_part| {
        target.types.iter().all(|target_part| {
            let (TAtomic::Array(TArray::Keyed(subject_shape)), TAtomic::Array(TArray::Keyed(target_shape))) =
                (subject_part, target_part)
            else {
                return false;
            };

            let (Some(subject_items), Some(target_items)) = (&subject_shape.known_items, &target_shape.known_items)
            else {
                return false;
            };

            subject_items.iter().any(|(key, (subject_optional, subject_value))| {
                !subject_optional
                    && target_items.get(key).is_some_and(|(target_optional, target_value)| {
                        !target_optional
                            && !union_comparator::can_be_identical(context.codebase, subject_value, target_value)
                    })
            })
        })
    })
}

/// A template the result only takes as input, like `T` in `callable(T): void`, accepts what its
/// upper bound allows, so it resolves to that bound and not to the narrower argument it was given.
fn with_upper_bounds_for_input_only_templates<A>(
    context: &Context<'_, '_, A>,
    return_type: &TUnion,
    template_result: &TemplateResult,
) -> Option<TemplateResult>
where
    A: Arena,
{
    let has_upper_bound = |bounds: &Vec<TemplateBound>| bounds.iter().any(|bound| bound.is_upper);
    if !template_result.lower_bounds.values().flat_map(|bounds| bounds.values()).any(has_upper_bound) {
        return None;
    }

    let mut positions: Vec<((Word, GenericParent), bool, bool)> = Vec::new();
    collect_template_positions(context, return_type, Variance::Covariant, 0, &mut positions);

    let mut adjusted: Option<TemplateResult> = None;
    for ((name, entity), covariant, contravariant) in positions {
        if covariant || !contravariant {
            continue;
        }

        let Some(bounds) = template_result.lower_bounds.get(&name).and_then(|bounds| bounds.get(&entity)) else {
            continue;
        };

        if !has_upper_bound(bounds) || bounds.iter().all(|bound| bound.is_upper) {
            continue;
        }

        let adjusted = adjusted.get_or_insert_with(|| template_result.clone());
        if let Some(bounds) = adjusted.lower_bounds.get_mut(&name).and_then(|bounds| bounds.get_mut(&entity)) {
            bounds.retain(|bound| bound.is_upper);
        }
    }

    adjusted
}

fn collect_template_positions<A>(
    context: &Context<'_, '_, A>,
    union: &TUnion,
    polarity: Variance,
    depth: usize,
    positions: &mut Vec<((Word, GenericParent), bool, bool)>,
) where
    A: Arena,
{
    if depth > 16 {
        return;
    }

    for atomic in union.types.as_ref() {
        match atomic {
            TAtomic::GenericParameter(parameter) => {
                let key = (parameter.parameter_name, parameter.defining_entity);
                let index = positions.iter().position(|(existing, _, _)| *existing == key).unwrap_or_else(|| {
                    positions.push((key, false, false));
                    positions.len() - 1
                });

                let (_, covariant, contravariant) = &mut positions[index];
                *covariant |= !matches!(polarity, Variance::Contravariant);
                *contravariant |= !matches!(polarity, Variance::Covariant);
            }
            TAtomic::Array(array) => {
                let (key, value) = mago_codex::ttype::get_array_parameters(array, context.codebase);
                collect_template_positions(context, &key, polarity, depth + 1, positions);
                collect_template_positions(context, &value, polarity, depth + 1, positions);
            }
            TAtomic::Iterable(iterable) => {
                collect_template_positions(context, &iterable.key_type, polarity, depth + 1, positions);
                collect_template_positions(context, &iterable.value_type, polarity, depth + 1, positions);
            }
            TAtomic::Callable(TCallable::Signature(signature)) => {
                for parameter in signature.get_parameters() {
                    if let Some(parameter_type) = parameter.get_type_signature() {
                        collect_template_positions(context, parameter_type, polarity.flip(), depth + 1, positions);
                    }
                }

                if let Some(return_type) = signature.get_return_type() {
                    collect_template_positions(context, return_type, polarity, depth + 1, positions);
                }
            }
            TAtomic::Object(TObject::Named(named)) => {
                let Some(type_parameters) = named.get_type_parameters() else {
                    continue;
                };

                let metadata = context.codebase.get_class_like_by_name(named.name);
                for (index, type_parameter) in type_parameters.iter().enumerate() {
                    let slot = metadata
                        .and_then(|metadata| metadata.template_variance.get(index).copied())
                        .unwrap_or(Variance::Invariant);

                    let slot_polarity = match slot {
                        Variance::Covariant | Variance::Bivariant => polarity,
                        Variance::Contravariant => polarity.flip(),
                        Variance::Invariant => Variance::Invariant,
                    };

                    collect_template_positions(context, type_parameter, slot_polarity, depth + 1, positions);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::test_analysis;

    test_analysis! {
        name = unchanged_invocation_atoms_still_expand_templates_and_static,
        code = indoc! {"
            <?php

            /** @template T */
            interface Box {
                /** @return T */
                public function get(): mixed;
            }

            /** @param Box<string> $box */
            function read(Box $box): string {
                return $box->get();
            }

            class Factory {
                final public function __construct() {}

                public static function make(): static {
                    return new static();
                }
            }

            final class ChildFactory extends Factory {}

            function make_child(): ChildFactory {
                return ChildFactory::make();
            }

            function number(): int {
                return 42;
            }

            function read_number(): int {
                return number();
            }
        "},
    }
}
