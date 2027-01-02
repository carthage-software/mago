use foldhash::HashSet;
use mago_allocator::Arena;
use std::sync::Arc;

use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_word::Word;
use mago_word::word;

use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::metadata::ttype::TypeMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::r#enum::TEnum;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::get_specialized_template_type;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::wrap_atomic;
use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;

use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::resolver::class_name::ResolutionOrigin;
use crate::resolver::class_name::ResolvedClassname;
use crate::resolver::class_name::report_deprecated_class_reference;
use crate::resolver::class_name::resolve_classnames_from_expression;
use crate::resolver::method::MethodResolutionResult;
use crate::resolver::method::ResolvedMethod;
use crate::resolver::method::UndocumentedMethod;
use crate::resolver::method::UnresolvedMethod;
use crate::resolver::method::bind_templates_of_static_method;
use crate::resolver::method::collect_asserted_descendant_method_references;
use crate::resolver::method::report_magic_call_without_call_method;
use crate::resolver::method::report_non_existent_method;
use crate::resolver::method::report_possibly_missing_magic_call;
use crate::resolver::method::specialize_mixin_object;
use crate::resolver::method::type_has_method_assertion;
use crate::resolver::selector::resolve_nullsafe_member_selector;
use crate::utils::names::display_class_like_name;
use crate::utils::names::display_method_name;
use crate::utils::symbol_existence::is_static_method_proven;
use crate::visibility::check_method_visibility_by_id;
use crate::visibility::is_method_visible_by_id;
use crate::visibility::private_member_scope;

/// Resolves all possible static method targets from a class expression and a member selector.
///
/// This utility handles the logic for `ClassName::method` by:
/// 1. Resolving the `ClassName` expression to get all possible class types.
/// 2. Resolving the `method` selector to get potential method names.
/// 3. Finding matching methods and validating them against static access rules.
/// 4. Reporting issues like calling a non-static method, or calling a method on an interface.
pub fn resolve_static_method_targets<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    class_expr: &'ast Expression<'arena>,
    method_selector: &'ast ClassLikeMemberSelector<'arena>,
    access_span: Span,
) -> Result<MethodResolutionResult, AnalysisError>
where
    A: Arena,
{
    let mut result = MethodResolutionResult::default();

    let class_resolutions = resolve_classnames_from_expression(context, block_context, artifacts, class_expr, false)?;
    report_deprecated_class_reference(context, block_context, class_expr);
    if let Some(class_type) = artifacts.get_expression_type(class_expr)
        && class_type.is_nullable()
        && !class_type.ignore_nullable_issues()
    {
        result.encountered_null = true;
    }
    let selector_resolutions =
        resolve_nullsafe_member_selector(context, block_context, artifacts, class_expr, method_selector, false, false)?;

    let mut asserted_descendant_method_references = Vec::new();
    let mut method_names = vec![];
    for selector in &selector_resolutions {
        if selector.is_dynamic() {
            result.has_dynamic_selector = true;
        }
        if let Some(name) = selector.name() {
            method_names.push(name);
        } else {
            result.has_invalid_target = true;
        }
    }

    let receiver_type = artifacts
        .get_expression_type(class_expr)
        .filter(|receiver_type| receiver_type.types.iter().any(|atomic| matches!(atomic, TAtomic::Object(_))))
        .cloned();

    for resolved_classname in &class_resolutions {
        if resolved_classname.is_possibly_invalid() {
            result.has_ambiguous_target = true;
            if resolved_classname.origin == ResolutionOrigin::Invalid {
                result.has_invalid_target = true;
            }

            continue;
        }

        for method_name in &method_names {
            let receiver_objects_with_method = || {
                receiver_type.iter().flat_map(|receiver_type| receiver_type.types.iter()).filter_map(|atomic| {
                    match atomic {
                        TAtomic::Object(object) if type_has_method_assertion(object, method_name.as_bytes()) => {
                            Some(object)
                        }
                        _ => None,
                    }
                })
            };

            let proven_by_receiver = receiver_objects_with_method().next().is_some();
            let resolved_methods = resolve_method_from_classname(
                context,
                block_context,
                block_context.scope.get_class_like(),
                *method_name,
                class_expr.span(),
                method_selector.span(),
                resolved_classname,
                &mut result,
                method_selector,
                access_span,
                proven_by_receiver,
            );

            if resolved_methods.is_empty() && proven_by_receiver {
                for object in receiver_objects_with_method() {
                    collect_asserted_descendant_method_references(
                        context,
                        block_context,
                        object,
                        *method_name,
                        &mut asserted_descendant_method_references,
                    );
                }
            }

            if resolved_methods.is_empty()
                && resolved_classname.is_static()
                && let Some(class_name) = resolved_classname.fqcn
            {
                collect_asserted_descendant_method_references(
                    context,
                    block_context,
                    &TObject::Named(TNamedObject::new_static(class_name)),
                    *method_name,
                    &mut asserted_descendant_method_references,
                );
            }

            result.resolved_methods.extend(resolved_methods);
        }
    }

    for method_id in asserted_descendant_method_references {
        artifacts.symbol_references.add_reference_for_method_call(&block_context.scope, &method_id);
    }

    if let Some(editor) = &mut artifacts.editor {
        editor.record_methods(
            context.codebase,
            block_context.scope.get_reference_origin(),
            class_expr.span(),
            method_selector,
            access_span,
            true,
            &result,
        );
    }

    Ok(result)
}

fn resolve_method_from_classname<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    current_class_metadata: Option<&'ctx ClassLikeMetadata>,
    method_name: Word,
    class_span: Span,
    method_span: Span,
    classname: &ResolvedClassname,
    result: &mut MethodResolutionResult,
    selector: &ClassLikeMemberSelector<'arena>,
    access_span: Span,
    proven_by_receiver: bool,
) -> Vec<ResolvedMethod>
where
    A: Arena,
{
    let names_a_class = std::iter::once(classname)
        .chain(&classname.intersections)
        .filter_map(|part| part.fqcn)
        .any(|name| context.codebase.get_class_like_by_name(name).is_some_and(|metadata| metadata.kind.is_class()));

    let mut resolve_method_from_class_id =
        |fq_class_id: Word,
         is_relative: bool,
         from_instance: bool,
         from_class_string: bool,
         method_name: Word,
         has_magic_static_call: bool,
         result: Option<&mut MethodResolutionResult>| {
            let Some(defining_class_metadata) = context.codebase.get_class_like_by_name(fq_class_id) else {
                return (false, None);
            };

            let from_class_or_enum_string = classname.is_from_class_or_enum_string();

            if !from_instance
                && !is_relative
                && !from_class_or_enum_string
                && !names_a_class
                && defining_class_metadata.kind.is_interface()
                && !has_magic_static_call
            {
                report_static_call_on_interface(
                    context,
                    defining_class_metadata.original_name,
                    class_span,
                    from_class_string,
                );

                if !from_class_string {
                    if let Some(result) = result {
                        result.has_invalid_target = true;
                    }
                    return (true, None);
                }
            }

            let Some(method) = resolve_method_from_metadata(
                context,
                block_context,
                current_class_metadata,
                method_name,
                fq_class_id,
                defining_class_metadata,
                classname,
                result,
                selector,
                access_span,
                class_span,
                has_magic_static_call,
            ) else {
                return (false, None);
            };

            if !method.is_static
                && (block_context.scope.is_static()
                    || (!is_relative
                        && !current_class_metadata.is_some_and(|current_class_metadata| {
                            current_class_metadata.name == defining_class_metadata.name
                                || current_class_metadata.has_parent(defining_class_metadata.name)
                        })))
            {
                report_non_static_access(context, &method.method_identifier, method_span);
                return (true, None);
            }

            if !from_instance
                && !is_relative
                && method.is_static
                && defining_class_metadata.kind.is_trait()
                && !is_deferred_trait_binding(classname, current_class_metadata)
                && context.settings.version.is_deprecated(Feature::CallStaticMethodOnTrait)
            {
                report_deprecated_static_access_on_trait(context, defining_class_metadata.original_name, class_span);
            }

            (true, Some(method))
        };

    let mut resolved_methods = vec![];
    let mut could_method_ever_exist = false;
    let mut first_class_id = None;
    let mut magic_call_methods = Vec::new();

    let in_object_context = classname.is_relative() && !block_context.scope.is_static();
    let magic_method_to_check = if in_object_context { word("__call") } else { word("__callStatic") };
    if let Some(fq_class_id) = classname.fqcn {
        let (_, mut resolved_magic_call_method) = resolve_method_from_class_id(
            fq_class_id,
            classname.is_relative(),
            classname.is_object_instance(),
            classname.is_from_class_string(),
            magic_method_to_check,
            true,
            None,
        );

        if resolved_magic_call_method.is_none() && in_object_context {
            resolved_magic_call_method = resolve_method_from_class_id(
                fq_class_id,
                true,
                classname.is_object_instance(),
                classname.is_from_class_string(),
                word("__callStatic"),
                true,
                None,
            )
            .1;
        }

        let has_magic_static_call = resolved_magic_call_method.is_some();
        magic_call_methods.extend(resolved_magic_call_method);

        let (could_method_exist, resolved_method) = resolve_method_from_class_id(
            fq_class_id,
            classname.is_relative(),
            classname.is_object_instance(),
            classname.is_from_class_string(),
            method_name,
            has_magic_static_call,
            Some(result),
        );

        if let Some(resolved_method) = resolved_method {
            resolved_methods.push(resolved_method);
        }

        could_method_ever_exist |= could_method_exist;
        first_class_id = Some(fq_class_id);
    }

    for intersection in &classname.intersections {
        let Some(fq_class_id) = intersection.fqcn else {
            continue;
        };

        let (_, resolved_magic_call_method) = resolve_method_from_class_id(
            fq_class_id,
            intersection.is_relative() || classname.is_relative(),
            intersection.is_object_instance() || classname.is_object_instance(),
            intersection.is_from_class_string(),
            magic_method_to_check,
            true,
            None,
        );

        let has_magic_static_call = resolved_magic_call_method.is_some();
        magic_call_methods.extend(resolved_magic_call_method);

        let (could_method_exist, resolved_method) = resolve_method_from_class_id(
            fq_class_id,
            intersection.is_relative() || classname.is_relative(),
            intersection.is_object_instance() || classname.is_object_instance(),
            intersection.is_from_class_string(),
            method_name,
            has_magic_static_call,
            Some(result),
        );

        if let Some(resolved_method) = resolved_method {
            resolved_methods.push(resolved_method);
        }

        could_method_ever_exist |= could_method_exist;
        if first_class_id.is_none() {
            first_class_id = Some(fq_class_id);
        }
    }

    // If method not found, try to find in the mixins of the class or of a member of its intersection
    if resolved_methods.is_empty()
        && let Some((fq_class_id, class_metadata)) = classname
            .fqcn
            .into_iter()
            .chain(classname.intersections.iter().filter_map(|intersection| intersection.fqcn))
            .filter_map(|id| context.codebase.get_class_like_by_name(id).map(|metadata| (id, metadata)))
            .find(|(_, metadata)| !metadata.mixins.is_empty())
    {
        // A `class-string<T>` names the class of `T`'s bound, with its type arguments.
        let host = get_named_receiver(context, classname, fq_class_id)
            .unwrap_or_else(|| TObject::Named(TNamedObject::new(class_metadata.original_name)));
        let mixin_methods = find_static_method_in_mixins(
            context,
            block_context,
            &host,
            Some(class_metadata),
            &class_metadata.mixins,
            method_name,
            selector,
            access_span,
            &mut HashSet::from_iter([class_metadata.name]),
        );

        if let Some(mixin_classname) = mixin_methods.first().map(|resolved_method| resolved_method.classname)
            && magic_call_methods.is_empty()
        {
            if class_metadata.flags.is_final() {
                report_non_existent_mixin_static_method(
                    context,
                    class_span,
                    method_span,
                    fq_class_id,
                    method_name,
                    mixin_classname,
                );

                result.has_invalid_target = true;
            } else {
                report_possibly_non_existent_mixin_static_method(
                    context,
                    class_span,
                    method_span,
                    fq_class_id,
                    method_name,
                    mixin_classname,
                );
            }
        }

        resolved_methods.extend(mixin_methods);
    }

    if resolved_methods.is_empty() {
        if let Some(fq_class_id) = first_class_id {
            if !could_method_ever_exist {
                if magic_call_methods.is_empty() {
                    let identifier = FunctionLikeIdentifier::Method(fq_class_id, method_name);
                    let has_incomplete_hierarchy = context
                        .codebase
                        .get_class_like_by_name(fq_class_id)
                        .or(current_class_metadata)
                        .is_some_and(ClassLikeMetadata::has_incomplete_hierarchy);

                    if context.external_analysis_session.is_some()
                        && context.plugin_registry.may_have_callable_signature_provider(&identifier)
                        && let Some(class_metadata) = context.codebase.get_class_like_by_name(fq_class_id)
                    {
                        result.unresolved_methods.push(UnresolvedMethod {
                            classname: class_metadata.original_name,
                            method_name,
                            target_span: class_span,
                            selector_span: method_span,
                            class_type: get_static_class_type(
                                context,
                                current_class_metadata,
                                classname,
                                fq_class_id,
                                class_metadata,
                                false,
                            ),
                        });
                        result.encountered_mixed |= has_incomplete_hierarchy;
                    } else if has_incomplete_hierarchy {
                        result.encountered_mixed = true;
                    } else if !proven_by_receiver
                        && (!classname.is_static() || !is_static_method_proven(block_context, method_name))
                    {
                        result.has_invalid_target = true;
                        report_non_existent_method(context, class_span, method_span, fq_class_id, method_name);
                    }
                } else {
                    result.undocumented_methods.extend(magic_call_methods.into_iter().map(|magic_method| {
                        UndocumentedMethod {
                            classname: magic_method.classname,
                            method_name,
                            target_span: class_span,
                            selector_span: method_span,
                            magic_method,
                        }
                    }));
                }
            } else {
                result.has_invalid_target = true;
            }
        } else {
            result.has_ambiguous_target = true;
        }
    }

    resolved_methods
}

fn resolve_method_from_metadata<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    current_class_metadata: Option<&'ctx ClassLikeMetadata>,
    method_name: Word,
    fq_class_id: Word,
    defining_class_metadata: &'ctx ClassLikeMetadata,
    classname: &ResolvedClassname,
    result: Option<&mut MethodResolutionResult>,
    selector: &ClassLikeMemberSelector<'arena>,
    access_span: Span,
    class_span: Span,
    has_magic_static_call: bool,
) -> Option<ResolvedMethod>
where
    A: Arena,
{
    let mut method_id = MethodIdentifier::new(defining_class_metadata.original_name, method_name);
    let declaring_method_id = context.codebase.get_declaring_method_identifier(&method_id);
    let scope_private_method = || {
        let scope_metadata = private_member_scope(
            context.codebase,
            defining_class_metadata.name,
            block_context.scope.get_class_like_name(),
        )?;
        let scope_method_id = MethodIdentifier::new(scope_metadata.original_name, method_name);
        let scope_method = context.codebase.get_method_by_id(&scope_method_id)?;

        scope_method
            .method_metadata
            .as_ref()
            .is_some_and(|metadata| metadata.visibility.is_private())
            .then_some((scope_method_id, scope_method))
    };

    let (declaring_method_id, function_like) = match context.codebase.get_method_by_id(&declaring_method_id) {
        Some(fl) => (declaring_method_id, fl),
        None if let Some((scope_method_id, scope_method)) = scope_private_method() => {
            method_id = scope_method_id;
            (scope_method_id, scope_method)
        }
        None => {
            let mut found = None;
            for required_class in
                defining_class_metadata.require_extends.iter().chain(defining_class_metadata.require_implements.iter())
            {
                let Some(required_metadata) = context.codebase.get_class_like_by_name(*required_class) else {
                    continue;
                };
                let req_method_id = MethodIdentifier::new(required_metadata.original_name, method_name);
                let req_declaring_id = context.codebase.get_declaring_method_identifier(&req_method_id);
                if let Some(fl) = context.codebase.get_method_by_id(&req_declaring_id) {
                    found = Some((req_declaring_id, fl));
                    break;
                }
            }

            found?
        }
    };

    let falls_back_to_magic = has_magic_static_call && !function_like.flags.is_magic_method();
    if falls_back_to_magic && !is_method_visible_by_id(context, block_context, &method_id) {
        return None;
    }

    if let Some(result) = result {
        let is_visible = falls_back_to_magic
            || check_method_visibility_by_id(
                context,
                Some(block_context),
                &method_id,
                access_span,
                Some(selector.span()),
            );
        if !is_visible {
            result.has_invalid_target = true;
        }

        // Ordinary literal strings retain a class name, unlike unconstrained runtime strings.
        let is_exact_class = classname.is_named()
            || classname.is_from_literal_class_string()
            || (matches!(classname.origin, ResolutionOrigin::AnyString) && classname.fqcn.is_some());

        if let Some(method_metadata) = function_like.method_metadata.as_ref()
            && is_visible
            && method_metadata.is_abstract
            && is_exact_class
            && !defining_class_metadata.kind.is_interface()
            && !is_deferred_trait_binding(classname, current_class_metadata)
            && (method_metadata.is_static
                || classname.is_relative()
                || current_class_metadata.is_some_and(|metadata| {
                    metadata.name == defining_class_metadata.name || metadata.has_parent(defining_class_metadata.name)
                }))
        {
            report_abstract_method_call(context, &declaring_method_id, selector.span());
            result.has_invalid_target = true;
        }
    }

    if function_like.flags.is_magic_method()
        && !has_magic_static_call
        && !defining_class_metadata.kind.is_interface()
        && !has_real_ancestor_method(context, block_context, defining_class_metadata, method_name)
    {
        let is_static = !classname.is_parent();

        if defining_class_metadata.flags.is_final() && !defining_class_metadata.flags.is_abstract() {
            report_magic_call_without_call_method(
                context,
                class_span,
                selector.span(),
                method_id.get_class_name(),
                method_name,
                is_static,
            );
        } else {
            report_possibly_missing_magic_call(
                context,
                class_span,
                selector.span(),
                method_id.get_class_name(),
                method_name,
                is_static,
            );
        }
    }

    // Get the class it was called on - need original name for callable creation
    let called_on_class_metadata = context.codebase.get_class_like_by_name(fq_class_id)?;

    let static_class_type = match current_class_metadata {
        Some(current)
            if classname.is_named()
                && !block_context.scope.is_static()
                && !function_like.method_metadata.as_ref().is_some_and(|method| method.is_static)
                && (current.name == called_on_class_metadata.name
                    || current.has_parent(called_on_class_metadata.name)) =>
        {
            StaticClassType::Object(get_metadata_object(context, current, current, &mut Vec::new()))
        }
        _ => get_static_class_type(
            context,
            current_class_metadata,
            classname,
            fq_class_id,
            defining_class_metadata,
            function_like.method_metadata.as_ref().is_some_and(|method| method.is_static),
        ),
    };

    Some(ResolvedMethod {
        // Use the original name of the class it was called on
        // This is important for first-class callables with static return types
        classname: called_on_class_metadata.original_name,
        method_identifier: declaring_method_id,
        static_class_type,
        declaring_object: None,
        is_static: function_like.method_metadata.as_ref().is_some_and(|m| m.is_static),
        mixin_without_magic_method: None,
        template_result: get_receiver_template_result(
            context,
            classname,
            called_on_class_metadata,
            declaring_method_id.get_class_name(),
            function_like,
        ),
    })
}

fn get_receiver_template_result<A>(
    context: &Context<'_, '_, A>,
    classname: &ResolvedClassname,
    called_on_class_metadata: &ClassLikeMetadata,
    declaring_class_name: Word,
    method: &FunctionLikeMetadata,
) -> TemplateResult
where
    A: Arena,
{
    let mut template_result = TemplateResult::default();
    if !called_on_class_metadata.template_types.is_empty()
        && matches!(classname.origin, ResolutionOrigin::Object { .. } | ResolutionOrigin::SpecificClassLikeString(_))
        && let Some(declaring_class_metadata) = context.codebase.get_class_like_by_name(declaring_class_name)
        && let Some(receiver) = get_named_receiver(context, classname, called_on_class_metadata.name)
    {
        bind_templates_of_static_method(
            context.codebase,
            &receiver,
            called_on_class_metadata,
            declaring_class_metadata,
            method,
            &mut template_result,
        );
    }

    template_result
}

fn get_named_receiver<A>(context: &Context<'_, '_, A>, classname: &ResolvedClassname, name: Word) -> Option<TObject>
where
    A: Arena,
{
    let find = |atomic: &TAtomic| {
        std::iter::once(atomic).chain(atomic.get_intersection_types().into_iter().flatten()).find_map(|atomic| {
            match atomic {
                TAtomic::Object(object @ TObject::Named(named))
                    if named.name.as_bytes().eq_ignore_ascii_case(name.as_bytes()) =>
                {
                    Some(object.clone())
                }
                _ => None,
            }
        })
    };

    match classname.get_object_type(context.codebase) {
        TAtomic::GenericParameter(parameter) => parameter.constraint.types.iter().find_map(find),
        atomic => find(&atomic),
    }
}

fn is_deferred_trait_binding(
    classname: &ResolvedClassname,
    current_class_metadata: Option<&ClassLikeMetadata>,
) -> bool {
    current_class_metadata.is_some_and(|metadata| {
        metadata.kind.is_trait()
            && (classname.is_relative()
                // Literal class strings do not retain `self::class` or `parent::class` provenance.
                // The consuming class and its actual parent can implement the abstract method.
                || (classname.is_from_class_string()
                    && classname.fqcn.is_some_and(|name| {
                        name == metadata.original_name || metadata.require_extends.contains(&name.to_ascii_lowercase())
                    })))
    })
}

fn get_static_class_type<A>(
    context: &Context<'_, '_, A>,
    current_class_metadata: Option<&ClassLikeMetadata>,
    classname: &ResolvedClassname,
    fq_class_id: Word,
    defining_class_metadata: &ClassLikeMetadata,
    is_static_method: bool,
) -> StaticClassType
where
    A: Arena,
{
    if let Some(current_class_metadata) = current_class_metadata
        && classname.is_relative()
    {
        let object = get_metadata_object(context, current_class_metadata, current_class_metadata, &mut Vec::new());

        StaticClassType::Object(object)
    } else if let ResolutionOrigin::SpecificClassLikeString(class_string) = &classname.origin {
        match class_string.get_object_type(context.codebase) {
            TAtomic::GenericParameter(parameter) => StaticClassType::Generic(parameter),
            TAtomic::Object(TObject::Named(named)) if is_static_method => {
                StaticClassType::Object(TObject::Named(named.with_type_parameters(None)))
            }
            TAtomic::Object(object) => StaticClassType::Object(object),
            _ => StaticClassType::Name(fq_class_id),
        }
    } else if let ResolutionOrigin::Object { template: Some(parameter), .. } = &classname.origin {
        StaticClassType::Generic((**parameter).clone())
    } else if defining_class_metadata.kind.is_enum() {
        StaticClassType::Object(TObject::Enum(TEnum { name: defining_class_metadata.original_name, case: None }))
    } else if !classname.intersections.is_empty() || classname.is_object_instance() {
        match classname.get_object_type(context.codebase) {
            TAtomic::Object(TObject::Named(named)) if is_static_method => {
                StaticClassType::Object(TObject::Named(named.with_type_parameters(None)))
            }
            TAtomic::Object(object) => StaticClassType::Object(object),
            _ => StaticClassType::Name(fq_class_id),
        }
    } else if classname.is_named() || classname.is_from_literal_class_string() {
        StaticClassType::Exact(fq_class_id)
    } else {
        StaticClassType::Name(fq_class_id)
    }
}

fn get_metadata_object<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    current_class_metadata: &'ctx ClassLikeMetadata,
    requiring: &mut Vec<Word>,
) -> TObject
where
    A: Arena,
{
    if class_like_metadata.kind.is_enum() {
        return TObject::Enum(TEnum { name: class_like_metadata.original_name, case: None });
    }

    let mut intersections = vec![];
    requiring.push(class_like_metadata.name);
    for required_interface in &class_like_metadata.require_implements {
        let Some(interface_metadata) = context.codebase.get_interface(required_interface.as_bytes()) else {
            continue;
        };

        if requiring.contains(&interface_metadata.name) {
            continue;
        }

        let TObject::Named(mut interface_type) =
            get_metadata_object(context, interface_metadata, current_class_metadata, requiring)
        else {
            continue;
        };

        let interface_intersactions = std::mem::take(&mut interface_type.intersection_types);

        interface_type.is_static = false;
        interface_type.is_this = false;
        intersections.push(TAtomic::Object(TObject::Named(interface_type)));
        if let Some(interface_intersactions) = interface_intersactions {
            intersections.extend(*interface_intersactions);
        }
    }

    for required_class in &class_like_metadata.require_extends {
        let Some(parent_class_metadata) = context.codebase.get_class_like_by_name(*required_class) else {
            continue;
        };

        if requiring.contains(&parent_class_metadata.name) {
            continue;
        }

        let TObject::Named(mut parent_type) =
            get_metadata_object(context, parent_class_metadata, current_class_metadata, requiring)
        else {
            continue;
        };

        let parent_intersections = std::mem::take(&mut parent_type.intersection_types);

        parent_type.is_static = false;
        parent_type.is_this = false;
        intersections.push(TAtomic::Object(TObject::Named(parent_type)));
        if let Some(parent_intersections) = parent_intersections {
            intersections.extend(*parent_intersections);
        }
    }
    requiring.pop();

    TObject::Named(TNamedObject {
        name: class_like_metadata.original_name,
        type_parameters: if class_like_metadata.template_types.is_empty() {
            None
        } else {
            Some(
                class_like_metadata
                    .template_types
                    .iter()
                    .map(|(&parameter_name, template)| {
                        if class_like_metadata.name != current_class_metadata.name
                            && let Some(parameter) = get_specialized_template_type(
                                context.codebase,
                                parameter_name,
                                class_like_metadata.name,
                                current_class_metadata,
                                None,
                            )
                        {
                            parameter
                        } else {
                            let defining_entity = &template.defining_entity;
                            let constraint = &template.constraint;

                            wrap_atomic(TAtomic::GenericParameter(TGenericParameter {
                                parameter_name,
                                constraint: Arc::new(constraint.clone()),
                                defining_entity: *defining_entity,
                                intersection_types: None,
                            }))
                        }
                    })
                    .collect::<Box<[_]>>(),
            )
        },
        variances: None,
        is_static: true,
        is_this: true,
        intersection_types: if intersections.is_empty() { None } else { Some(Box::new(intersections)) },
        remapped_parameters: false,
    })
}

/// Returns `true` if any ancestor class or used trait provides a real, non-magic implementation
/// of `method_name` that is accessible from the current scope.
///
/// An `@method` tag may shadow such an inherited method (e.g. to refine its return type); the
/// call is then backed by a real implementation, so no `__callStatic` is required. Traits are
/// consulted directly because an ancestor's method slot may itself hold a pseudo-method even
/// though a used trait provides the real one. Inaccessible methods don't count: PHP routes those
/// calls through `__callStatic`, so the magic handler is still required.
fn has_real_ancestor_method<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    class_metadata: &ClassLikeMetadata,
    method_name: Word,
) -> bool
where
    A: Arena,
{
    let method_name_lc = method_name.to_ascii_lowercase();

    class_metadata.all_parent_classes.iter().chain(class_metadata.used_traits.iter()).any(|ancestor_name| {
        context.codebase.get_class_like_by_name(*ancestor_name).is_some_and(|ancestor| {
            ancestor.declaring_method_ids.get(&method_name_lc).is_some_and(|declaring_id| {
                context.codebase.get_method_by_id(declaring_id).is_some_and(|m| !m.flags.is_magic_method())
                    && is_method_visible_by_id(
                        context,
                        block_context,
                        &MethodIdentifier::new(*ancestor_name, method_name_lc),
                    )
            })
        })
    })
}

fn report_abstract_method_call<A>(context: &mut Context<'_, '_, A>, method_id: &MethodIdentifier, span: Span)
where
    A: Arena,
{
    let class_name = display_class_like_name(context, method_id.get_class_name());
    let method_name = display_method_name(context, method_id.get_class_name(), method_id.get_method_name());

    context.collector.report_with_code(
        IssueCode::InvalidStaticMethodCall,
        Issue::error(format!("Cannot call abstract method `{class_name}::{method_name}` directly."))
            .with_annotation(Annotation::primary(span).with_message("This call selects an abstract method"))
            .with_note("Abstract methods declare a contract but do not provide an implementation.")
            .with_help("Call a concrete implementation instead, or use `static::` for late static binding."),
    );
}

pub(crate) fn report_non_static_access<A>(context: &mut Context<'_, '_, A>, method_id: &MethodIdentifier, span: Span)
where
    A: Arena,
{
    let class_lower = method_id.get_class_name();
    let method_lower = method_id.get_method_name();
    let class_name = display_class_like_name(context, class_lower);
    let method_name = display_method_name(context, class_lower, method_lower);

    context.collector.report_with_code(
        IssueCode::InvalidStaticMethodAccess,
        Issue::error(format!("Cannot call non-static method `{class_name}::{method_name}` statically."))
            .with_annotation(Annotation::primary(span).with_message("This is a non-static method"))
            .with_help("To call this method, you must first create an instance of the class (e.g., `$obj = new MyClass(); $obj->method();`)."),
    );
}

fn report_static_call_on_interface<A>(context: &mut Context<'_, '_, A>, name: Word, span: Span, from_class_string: bool)
where
    A: Arena,
{
    let name = display_class_like_name(context, name);
    if from_class_string {
        context.collector.report_with_code(
            IssueCode::PossiblyStaticAccessOnInterface,
            Issue::warning(format!("Potential static method call on interface `{name}` via `class-string`."))
                .with_annotation(
                    Annotation::primary(span)
                        .with_message("This `class-string` could resolve to an interface name at runtime"),
                )
                .with_note(
                    format!("While a `class-string<{name}>` can hold a concrete class name (which is valid), it can also hold the interface name itself, which would cause a fatal error.")
                )
                .with_help("Ensure the variable or expression always holds the name of a concrete class, not an interface."),
        );
    } else {
        context.collector.report_with_code(
            IssueCode::StaticAccessOnInterface,
            Issue::error(format!("Cannot call a static method directly on an interface (`{name}`)."))
                .with_annotation(Annotation::primary(span).with_message("This is a direct static call on an interface"))
                .with_note(
                    "Static methods belong to classes that implement behavior, not interfaces that only define contracts.",
                )
                .with_help("Call this method on a concrete class that implements this interface instead."),
        );
    }
}

fn report_deprecated_static_access_on_trait<A>(context: &mut Context<'_, '_, A>, name: Word, span: Span)
where
    A: Arena,
{
    let name = display_class_like_name(context, name);
    context.collector.report_with_code(
        IssueCode::DeprecatedFeature,
        Issue::warning(format!("Calling static methods directly on traits (`{name}`) is deprecated."))
            .with_annotation(Annotation::primary(span).with_message("This is a trait"))
            .with_help("Static methods should be called on a class that uses the trait."),
    );
}

/// Reports a warning when a static method is found in a mixin but the target class lacks __callStatic.
/// This is a warning because a subclass might implement __callStatic.
fn report_possibly_non_existent_mixin_static_method<A>(
    context: &mut Context<'_, '_, A>,
    class_span: Span,
    selector_span: Span,
    classname: Word,
    method_name: Word,
    mixin_classname: Word,
) where
    A: Arena,
{
    let mixin_classname = display_class_like_name(context, mixin_classname);
    let method_name = display_method_name(context, classname, method_name);
    let classname = display_class_like_name(context, classname);
    context.collector.report_with_code(
        IssueCode::PossiblyNonExistentMethod,
        Issue::warning(format!(
            "Static method `{method_name}` might not exist on type `{classname}` at runtime."
        ))
        .with_annotation(
            Annotation::primary(selector_span).with_message("Method might not exist"),
        )
        .with_annotation(
            Annotation::secondary(class_span).with_message(format!("On class `{classname}`")),
        )
        .with_note(format!(
            "The method `{method_name}` is defined in mixin class `{mixin_classname}`, but `{classname}` does not have a `__callStatic` method to forward the call."
        ))
        .with_note(
            "A subclass of this class could implement `__callStatic` to handle this, so the call might succeed at runtime."
        )
        .with_help(format!(
            "Add a `__callStatic` method to `{classname}`, or make `{classname}` final if this should be an error."
        )),
    );
}

/// Reports an error when a static method is found in a mixin but the target final class lacks __callStatic.
/// This is an error because no subclass can exist to implement __callStatic.
fn report_non_existent_mixin_static_method<A>(
    context: &mut Context<'_, '_, A>,
    class_span: Span,
    selector_span: Span,
    classname: Word,
    method_name: Word,
    mixin_classname: Word,
) where
    A: Arena,
{
    let mixin_classname = display_class_like_name(context, mixin_classname);
    let method_name = display_method_name(context, classname, method_name);
    let classname = display_class_like_name(context, classname);
    context.collector.report_with_code(
        IssueCode::NonExistentMethod,
        Issue::error(format!(
            "Static method `{method_name}` does not exist on final type `{classname}`."
        ))
        .with_annotation(
            Annotation::primary(selector_span).with_message("Method does not exist"),
        )
        .with_annotation(
            Annotation::secondary(class_span).with_message(format!("On final class `{classname}`")),
        )
        .with_note(format!(
            "The method `{method_name}` is defined in mixin class `{mixin_classname}`, but `{classname}` is final and does not have a `__callStatic` method to forward the call."
        ))
        .with_help(format!(
            "Add a `__callStatic` method to `{classname}` to handle mixin method calls."
        )),
    );
}

/// Searches for a static method in mixin types, binding `static` to the host class like an
/// instance call does. A generic parameter mixin falls back to its constraint.
fn find_static_method_in_mixins<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    host: &TObject,
    carrier: Option<&ClassLikeMetadata>,
    mixins: &[TypeMetadata],
    method_name: Word,
    selector: &ClassLikeMemberSelector<'arena>,
    access_span: Span,
    visited: &mut HashSet<Word>,
) -> Vec<ResolvedMethod>
where
    A: Arena,
{
    let mut resolved_methods = vec![];
    for mixin_type in mixins {
        for mixin_atomic in mixin_type.type_union.types.as_ref() {
            let candidates = match mixin_atomic {
                TAtomic::GenericParameter(TGenericParameter {
                    parameter_name, constraint, defining_entity, ..
                }) => {
                    if let (Some(carrier), TObject::Named(named), GenericParent::ClassLike(defining_class)) =
                        (carrier, host, defining_entity)
                        && named.name.as_bytes().eq_ignore_ascii_case(defining_class.as_bytes())
                        && let Some(index) = carrier.get_template_index_for_name(*parameter_name)
                        && let Some(argument) = named.get_type_parameters().and_then(|arguments| arguments.get(index))
                    {
                        argument.types.as_ref()
                    } else {
                        constraint.types.as_ref()
                    }
                }
                atomic => std::slice::from_ref(atomic),
            };

            for candidate in candidates {
                let TAtomic::Object(mixin_object @ (TObject::Named(_) | TObject::Enum(_))) = candidate else {
                    continue;
                };

                let specialized =
                    carrier.and_then(|carrier| specialize_mixin_object(context.codebase, carrier, host, mixin_object));
                let mixin_object = specialized.as_ref().unwrap_or(mixin_object);

                resolved_methods.extend(find_static_method_in_single_mixin(
                    context,
                    block_context,
                    host,
                    mixin_object,
                    method_name,
                    selector,
                    access_span,
                    visited,
                ));
            }
        }
    }

    resolved_methods
}

/// Searches for a static method in a single mixin class.
fn find_static_method_in_single_mixin<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    host: &TObject,
    mixin_object: &TObject,
    method_name: Word,
    selector: &ClassLikeMemberSelector<'arena>,
    access_span: Span,
    visited: &mut HashSet<Word>,
) -> Vec<ResolvedMethod>
where
    A: Arena,
{
    let Some(mixin_metadata) = mixin_object.get_name().and_then(|name| context.codebase.get_class_like_by_name(name))
    else {
        return vec![];
    };

    if !visited.insert(mixin_metadata.name) {
        return vec![];
    }

    let method_id = MethodIdentifier::new(mixin_metadata.original_name, method_name);
    let declaring_method_id = context.codebase.get_declaring_method_identifier(&method_id);
    let Some(function_like) = context.codebase.get_method_by_id(&declaring_method_id) else {
        return find_static_method_in_mixins(
            context,
            block_context,
            host,
            None,
            &mixin_metadata.mixins,
            method_name,
            selector,
            access_span,
            visited,
        );
    };

    // Mixin methods should only be accessible if public
    if let Some(method_metadata) = &function_like.method_metadata
        && !method_metadata.visibility.is_public()
    {
        return vec![];
    }

    // Check visibility
    if !check_method_visibility_by_id(context, Some(block_context), &method_id, access_span, Some(selector.span())) {
        return vec![];
    }

    let is_static = function_like.method_metadata.as_ref().is_some_and(|m| m.is_static);
    let (static_class_type, declaring_object) = match mixin_object {
        TObject::Named(named) if !is_static => (StaticClassType::Object(host.clone()), Some(named.clone())),
        TObject::Enum(_) if !is_static => {
            (StaticClassType::Object(host.clone()), Some(TNamedObject::new(mixin_metadata.original_name)))
        }
        TObject::Enum(_) => {
            (StaticClassType::Object(TObject::Enum(TEnum { name: mixin_metadata.original_name, case: None })), None)
        }
        _ => (StaticClassType::Name(mixin_metadata.original_name), None),
    };

    vec![ResolvedMethod {
        classname: mixin_metadata.original_name,
        method_identifier: declaring_method_id,
        static_class_type,
        declaring_object,
        is_static,
        mixin_without_magic_method: None,
        template_result: TemplateResult::default(),
    }]
}
