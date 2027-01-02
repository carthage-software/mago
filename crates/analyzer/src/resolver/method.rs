use foldhash::HashMap;
use foldhash::HashSet;
use indexmap::IndexMap;
use mago_allocator::Arena;
use mago_bytes::BytesDisplay;

use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::metadata::ttype::TypeMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::mixed::TMixed;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator::is_contained_by;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_specialized_template_type;
use mago_codex::ttype::template::GenericTemplate;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::template::variance::Variance;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;
use mago_word::Word;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::resolver::class_name::report_non_existent_class_like;
use crate::resolver::property::report_redundant_nullsafe;
use crate::resolver::selector::resolve_nullsafe_member_selector;
use crate::statement::class_like::type_contains_template_param;
use crate::utils::names::display_class_like_name;
use crate::utils::names::display_method_name;
use crate::utils::symbol_existence::is_static_method_proven;
use crate::visibility::check_method_visibility_by_id;
use crate::visibility::is_method_visible_by_id;
use crate::visibility::private_member_scope;

#[derive(Debug, Clone)]
pub struct ResolvedMethod {
    /// The name of the class this method is called on, not necessarily the same
    /// as the class of the method itself, especially in cases of inheritance.
    pub classname: Word,
    /// The method identifiers that were successfully resolved.
    pub method_identifier: MethodIdentifier,
    /// The type of `$this` or the static class type if it's a static method.
    pub static_class_type: StaticClassType,
    /// The object the method was found on when it was reached through a `@mixin`.
    /// `Some` marks the method as mixin-resolved, which lets its `static` return
    /// type rebind to the receiver; template inference reads the mixin class's
    /// template arguments from it.
    pub declaring_object: Option<TNamedObject>,
    /// True if this method is static, meaning it can be called without an instance.
    pub is_static: bool,
    /// If Some, this method was found in a mixin but the target class lacks the magic method
    /// needed to forward the call. Contains the mixin class name and whether the target is final.
    pub mixin_without_magic_method: Option<MixinWithoutMagicMethod>,
    /// The template result containing the class template bounds of the object the method was found on.
    pub template_result: TemplateResult,
}

/// An otherwise undocumented method call that can be handled by a magic method.
///
/// Reporting is deferred until return-type providers have had an opportunity to
/// describe the requested method.
#[derive(Debug, Clone)]
pub struct UndocumentedMethod {
    /// The class on which the undocumented method was requested.
    pub classname: Word,
    /// The requested method name, rather than `__call` or `__callStatic`.
    pub method_name: Word,
    /// The span of the receiver or class expression.
    pub target_span: Span,
    /// The span of the requested method selector.
    pub selector_span: Span,
    /// The magic method which handles the call at runtime.
    pub magic_method: ResolvedMethod,
}

/// An otherwise non-existent method whose diagnostic is deferred until an
/// external callable-signature provider has had an opportunity to establish it.
#[derive(Debug, Clone)]
pub struct UnresolvedMethod {
    /// The class on which the method was requested.
    pub classname: Word,
    /// The requested method name.
    pub method_name: Word,
    /// The span of the receiver or class expression.
    pub target_span: Span,
    /// The span of the requested method selector.
    pub selector_span: Span,
    /// The receiver used by external signature and return-type providers.
    pub class_type: StaticClassType,
}

/// Represents a method found in a mixin where the calling class lacks the required magic method.
#[derive(Debug, Clone)]
pub struct MixinWithoutMagicMethod {
    /// The name of the mixin class where the method was found.
    pub mixin_class_name: Word,
    /// Whether the target class (that has the mixin) is final.
    pub target_is_final: bool,
}

/// A method found on an object, before being turned into a [`ResolvedMethod`].
pub struct MethodCandidate<'ctx> {
    /// Metadata of the class the method was found on.
    pub metadata: &'ctx ClassLikeMetadata,
    /// The identifier of the declaring method.
    pub method_identifier: MethodIdentifier,
    /// The object type the method was found on (the mixin object for
    /// `@mixin`-resolved methods, otherwise the receiver).
    pub object: TObject,
    /// The name of the class the method was resolved against: the receiver's
    /// class, or the mixin / require-extends class the method was found on.
    pub classname: Word,
    /// See [`ResolvedMethod::mixin_without_magic_method`].
    pub mixin_without_magic_method: Option<MixinWithoutMagicMethod>,
    /// The receiver object when the method was reached through `@mixin`, so
    /// `$this`/`static` bind to the calling object instead of the mixin class.
    pub receiver_object: Option<TObject>,
    /// Whether the method was found through `@mixin`.
    pub from_mixin: bool,
}

/// Holds the results of resolving a method call, including valid targets and summary flags.
#[derive(Default, Debug)]
pub struct MethodResolutionResult {
    /// A list of resolved methods, each with its template result and identifiers.
    pub resolved_methods: Vec<ResolvedMethod>,
    /// Undocumented calls handled by `__call` or `__callStatic` whose diagnostics
    /// must wait until return-type providers have had an opportunity to resolve them.
    pub undocumented_methods: Vec<UndocumentedMethod>,
    /// Missing methods that may be established by an external callable provider.
    pub unresolved_methods: Vec<UnresolvedMethod>,
    /// True if any selector was dynamic (e.g., from a generic string), making the method name unknown.
    pub has_dynamic_selector: bool,
    /// True if any resolution path involved an object with an ambiguous type (e.g., `mixed`, generic `object`).
    pub has_ambiguous_target: bool,
    /// True if any resolution path was definitively invalid (e.g., method not found, call on non-object).
    pub has_invalid_target: bool,
    /// True if an access on a `mixed` type was encountered.
    pub encountered_mixed: bool,
    /// True if an access on a `null` type was encountered.
    pub encountered_null: bool,
}

/// Resolves all possible method targets from an object expression and a member selector.
///
/// This utility handles the logic for `$object->selector` by:
///
/// 1. Analyzing the `$object` expression to find its type.
/// 2. Resolving the `selector` to get potential method names.
/// 3. Finding all matching methods on the object's possible types.
/// 4. Reporting any issues found, such as "method not found" or "call on mixed".
pub fn resolve_method_targets<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    object: &'ast Expression<'arena>,
    selector: &'ast ClassLikeMemberSelector<'arena>,
    is_null_safe: bool,
    operator_span: Span,
    access_span: Span,
) -> Result<MethodResolutionResult, AnalysisError>
where
    A: Arena,
{
    let mut result = MethodResolutionResult::default();
    let mut asserted_descendant_method_references = Vec::new();

    let was_inside_general_use = block_context.flags.inside_general_use();
    let was_inside_isset = block_context.flags.inside_isset();
    block_context.flags.set_inside_general_use(true);
    block_context.flags.set_inside_isset(was_inside_isset && is_null_safe);
    object.analyze(context, block_context, artifacts)?;
    block_context.flags.set_inside_general_use(was_inside_general_use);
    block_context.flags.set_inside_isset(was_inside_isset);

    let resolved_selectors =
        resolve_nullsafe_member_selector(context, block_context, artifacts, object, selector, is_null_safe, false)?;
    let mut method_names = Vec::new();

    for resolved_selector in resolved_selectors {
        if resolved_selector.is_dynamic() {
            result.has_dynamic_selector = true;
        }

        if let Some(name) = resolved_selector.name() {
            method_names.push(name);
        } else {
            result.has_invalid_target = true;
        }
    }

    if let Some(object_type) = artifacts.get_expression_type(object) {
        let is_nullable =
            object_type.can_be_null() || object_type.possibly_undefined() || object_type.possibly_undefined_from_try();
        if is_null_safe && (object_type.possibly_undefined() || object_type.possibly_undefined_from_try()) {
            result.encountered_null = true;
        }
        let is_all_null = object_type.is_null() || object_type.is_void();

        if is_null_safe && !is_nullable && !is_all_null && !object_type.has_nullsafe_null() {
            report_redundant_nullsafe(context, operator_span, object, object_type, true);
        }

        let mut object_atomics = object_type.types.iter().map(|atomic| (atomic, None)).collect::<Vec<_>>();

        while let Some((object_atomic, generic_receiver)) = object_atomics.pop() {
            if let TAtomic::GenericParameter(parameter) = object_atomic {
                let receiver = generic_receiver.or(Some(parameter));
                let intersected_objects = parameter
                    .intersection_types
                    .iter()
                    .flatten()
                    .filter(|atomic| matches!(atomic, TAtomic::Object(TObject::Named(_) | TObject::Enum(_))));

                if intersected_objects.clone().next().is_some()
                    && parameter.constraint.types.iter().all(|atomic| {
                        atomic.is_mixed()
                            || matches!(atomic, TAtomic::Object(TObject::Any) | TAtomic::GenericParameter(_))
                    })
                {
                    object_atomics.extend(intersected_objects.map(|atomic| (atomic, receiver)));
                } else {
                    object_atomics.extend(parameter.get_bound_types().map(|atomic| (atomic, receiver)));
                }

                continue;
            }

            if object_atomic.is_never() {
                continue;
            }

            if object_atomic.is_null() {
                result.encountered_null = true;
                if !object_type.ignore_nullable_issues() && !is_null_safe && !object_type.has_nullsafe_null() {
                    if object_type.is_null() {
                        result.has_invalid_target = true;
                    }

                    context.collector.report_with_code(
                        if object_type.is_null() {
                            IssueCode::MethodAccessOnNull
                        } else {
                            IssueCode::PossibleMethodAccessOnNull
                        },
                        Issue::error("Attempting to call a method on `null`.")
                            .with_annotation(
                                Annotation::primary(object.span()).with_message("This expression can be `null`"),
                            )
                            .with_help("Use the nullsafe operator (`?->`) if `null` is an expected value."),
                    );
                }

                continue;
            }

            if object_atomic.is_false() && object_type.ignore_falsable_issues() {
                continue;
            }

            let closure_object;
            let obj_type = match object_atomic {
                TAtomic::Object(obj_type) => obj_type,
                TAtomic::Callable(callable) if callable.is_closure() => {
                    closure_object = TObject::new_named(word("Closure"));
                    &closure_object
                }
                _ => {
                    if object_atomic.is_mixed() {
                        result.encountered_mixed = true;
                    } else {
                        result.has_invalid_target = true;
                    }

                    report_call_on_non_object(context, object_type, object_atomic, object.span(), selector);
                    continue;
                }
            };

            let resolved_magic_call_method = resolve_method_from_object(
                context,
                block_context,
                object,
                selector,
                obj_type,
                word(b"__call"),
                access_span,
                true,
                &mut result,
            );

            for &method_name in &method_names {
                let mut resolved_methods = resolve_method_from_object(
                    context,
                    block_context,
                    object,
                    selector,
                    obj_type,
                    method_name.to_ascii_lowercase(),
                    access_span,
                    !resolved_magic_call_method.is_empty(),
                    &mut result,
                );

                if let Some(parameter) = generic_receiver {
                    for resolved_method in &mut resolved_methods {
                        if matches!(resolved_method.static_class_type, StaticClassType::Object(_)) {
                            resolved_method.static_class_type = StaticClassType::Generic(parameter.clone());
                        }
                    }
                }

                if resolved_methods.is_empty() {
                    collect_asserted_descendant_method_references(
                        context,
                        block_context,
                        obj_type,
                        method_name,
                        &mut asserted_descendant_method_references,
                    );
                }

                if resolved_methods.is_empty() {
                    if let Some(classname) = obj_type.get_name() {
                        let has_method_assertion = has_proven_method(block_context, obj_type, method_name);

                        if !has_method_assertion {
                            let has_incomplete_hierarchy = has_incomplete_hierarchy(context.codebase, obj_type);

                            if resolved_magic_call_method.is_empty() {
                                let identifier = FunctionLikeIdentifier::Method(classname, method_name);
                                if context.external_analysis_session.is_some()
                                    && context.plugin_registry.may_have_callable_signature_provider(&identifier)
                                {
                                    result.unresolved_methods.push(UnresolvedMethod {
                                        classname,
                                        method_name,
                                        target_span: object.span(),
                                        selector_span: selector.span(),
                                        class_type: StaticClassType::Object(obj_type.clone()),
                                    });
                                    result.encountered_mixed |= has_incomplete_hierarchy;
                                } else if has_incomplete_hierarchy {
                                    result.encountered_mixed = true;
                                } else {
                                    report_non_existent_method(
                                        context,
                                        object.span(),
                                        selector.span(),
                                        classname,
                                        method_name,
                                    );

                                    result.has_invalid_target = true;
                                }
                            } else {
                                result.undocumented_methods.extend(resolved_magic_call_method.iter().cloned().map(
                                    |magic_method| UndocumentedMethod {
                                        classname,
                                        method_name,
                                        target_span: object.span(),
                                        selector_span: selector.span(),
                                        magic_method,
                                    },
                                ));
                            }
                        }
                    }
                } else {
                    // Check if any resolved method was found in a mixin without magic method support
                    for resolved_method in &resolved_methods {
                        if let Some(mixin_info) = &resolved_method.mixin_without_magic_method
                            && let Some(classname) = obj_type.get_name()
                        {
                            if mixin_info.target_is_final {
                                // Final class - error, method can never work at runtime
                                report_non_existent_mixin_method(
                                    context,
                                    object.span(),
                                    selector.span(),
                                    classname,
                                    method_name,
                                    mixin_info.mixin_class_name,
                                );
                                result.has_invalid_target = true;
                            } else {
                                // Non-final class - warning, subclass might implement __call
                                report_possibly_non_existent_mixin_method(
                                    context,
                                    object.span(),
                                    selector.span(),
                                    classname,
                                    method_name,
                                    mixin_info.mixin_class_name,
                                );
                            }
                        }
                    }
                }

                result.resolved_methods.extend(resolved_methods);
            }
        }
    } else {
        result.has_invalid_target = true;
        result.encountered_mixed = true;
        report_call_on_non_object(context, &get_mixed(), &TAtomic::Mixed(TMixed::new()), object.span(), selector);
    }

    for method_id in asserted_descendant_method_references {
        artifacts.symbol_references.add_reference_for_method_call(&block_context.scope, &method_id);
    }

    if let Some(editor) = &mut artifacts.editor {
        editor.record_methods(
            context.codebase,
            block_context.scope.get_reference_origin(),
            object.span(),
            selector,
            access_span,
            false,
            &result,
        );
    }

    Ok(result)
}

/// Records references to child methods that can satisfy a `method_exists()` assertion.
pub(crate) fn collect_asserted_descendant_method_references<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    object_type: &TObject,
    method_name: Word,
    references: &mut Vec<MethodIdentifier>,
) where
    A: Arena,
{
    if !has_proven_method(block_context, object_type, method_name) {
        return;
    }

    let Some(class_name) = object_type.get_name() else {
        return;
    };

    // Trait code runs as each class that uses it, which reaches all of its methods and the non-private ones of its
    // descendants: the classes that use the trait, directly or through a parent.
    let used_trait = context.codebase.get_class_like(class_name.as_bytes()).filter(|metadata| metadata.kind.is_trait());
    let descendants = match used_trait {
        Some(used_trait) => {
            context.codebase.all_class_like_descendants.get(&used_trait.name).cloned().unwrap_or_default()
        }
        None => context.codebase.get_all_descendants(class_name.as_bytes()),
    };

    for descendant in descendants {
        if !context.codebase.method_exists(descendant.as_bytes(), method_name.as_bytes()) {
            continue;
        }

        let method_id =
            context.codebase.get_declaring_method_identifier(&MethodIdentifier::new(descendant, method_name));
        let visible = match used_trait {
            Some(used_trait) => {
                context.codebase.get_class_like(descendant.as_bytes()).is_some_and(|metadata| {
                    metadata
                        .direct_trait_names()
                        .any(|name| name.as_bytes().eq_ignore_ascii_case(used_trait.name.as_bytes()))
                }) || context
                    .codebase
                    .get_method_by_id(&method_id)
                    .and_then(|method| method.method_metadata.as_ref())
                    .is_some_and(|method| !method.visibility.is_private())
            }
            None => is_method_visible_by_id(context, block_context, &MethodIdentifier::new(descendant, method_name)),
        };

        if !visible {
            continue;
        }

        if !references.contains(&method_id) {
            references.push(method_id);
        }
    }
}

pub fn resolve_method_from_object<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    object: &'ast Expression<'arena>,
    selector: &'ast ClassLikeMemberSelector<'arena>,
    object_type: &TObject,
    method_name: Word,
    access_span: Span,
    has_magic_call: bool,
    result: &mut MethodResolutionResult,
) -> Vec<ResolvedMethod>
where
    A: Arena,
{
    let mut resolved_methods = vec![];

    let candidates = get_method_candidates_from_object(
        context,
        block_context,
        object,
        selector,
        object_type,
        object_type,
        method_name,
        access_span,
        has_magic_call,
        result,
    );

    for candidate in candidates {
        let MethodCandidate {
            metadata,
            method_identifier: declaring_method_id,
            object,
            classname,
            mixin_without_magic_method,
            receiver_object,
            from_mixin: _,
        } = candidate;
        let declaring_class_metadata =
            context.codebase.get_class_like_by_name(declaring_method_id.get_class_name()).unwrap_or(metadata);

        // Collect class-template bounds from the object the method was found on:
        // for `@mixin`-resolved methods that is the mixin object, whose parameters
        // instantiate `metadata`'s templates; the receiver's parameters do not.
        let class_template_parameters = super::class_template_type_collector::collect(
            context.codebase,
            metadata,
            declaring_class_metadata,
            Some(&object),
        );

        let mut template_result = TemplateResult::default();
        if let Some(class_template_parameters) = class_template_parameters {
            template_result.add_lower_bounds(class_template_parameters);
        }

        for (index, parameter) in object.get_type_parameters().unwrap_or_default().iter().enumerate() {
            let Some(template_name) = metadata.get_template_name_for_index(index) else {
                continue;
            };

            template_result
                .template_types
                .entry(template_name)
                .or_default()
                .push(GenericTemplate::new(GenericParent::ClassLike(metadata.name), parameter.clone()));
        }

        let static_method = object
            .get_type_parameters()
            .and_then(|_| context.codebase.get_method_by_id(&declaring_method_id))
            .filter(|method| method.method_metadata.as_ref().is_some_and(|method| method.is_static));

        if let Some(static_method) = static_method
            && declaring_class_metadata.name != metadata.name
        {
            bind_templates_of_static_method(
                context.codebase,
                &object,
                metadata,
                declaring_class_metadata,
                static_method,
                &mut template_result,
            );
        }

        let (static_class_type, declaring_object) = match receiver_object {
            Some(receiver) => {
                let declaring_object = match object {
                    TObject::Named(named) => Some(named),
                    // A non-named mixin object (an enum) carries no type parameters;
                    // a bare named object keeps template inference from falling back
                    // to the receiver's parameters.
                    other => other.get_name().map(TNamedObject::new),
                };
                (StaticClassType::Object(receiver), declaring_object)
            }
            None => match object {
                TObject::Named(named) if static_method.is_some() => {
                    (StaticClassType::Object(TObject::Named(named.with_type_parameters(None))), None)
                }
                object => (StaticClassType::Object(object), None),
            },
        };

        resolved_methods.push(ResolvedMethod {
            method_identifier: declaring_method_id,
            static_class_type,
            declaring_object,
            classname,
            is_static: false,
            mixin_without_magic_method,
            template_result,
        });
    }

    resolved_methods
}

pub(super) fn bind_templates_of_static_method(
    codebase: &CodebaseMetadata,
    receiver: &TObject,
    receiver_metadata: &ClassLikeMetadata,
    declaring_class_metadata: &ClassLikeMetadata,
    method: &FunctionLikeMetadata,
    template_result: &mut TemplateResult,
) {
    for template_name in declaring_class_metadata.template_types.keys() {
        let is_bound_by_arguments = method.parameters.iter().any(|parameter| {
            parameter.type_metadata.as_ref().is_some_and(|metadata| {
                type_contains_template_param(&metadata.type_union, *template_name, declaring_class_metadata.name)
            })
        });

        if !is_bound_by_arguments
            && let Some(template_type) = get_specialized_template_type(
                codebase,
                *template_name,
                declaring_class_metadata.name,
                receiver_metadata,
                receiver.get_type_parameters(),
            )
        {
            template_result.add_lower_bound(
                *template_name,
                GenericParent::ClassLike(declaring_class_metadata.name),
                template_type,
            );
        }
    }
}

pub fn get_method_candidates_from_object<'ctx, 'ast, 'arena, 'object, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
    object: &'ast Expression<'arena>,
    selector: &'ast ClassLikeMemberSelector<'arena>,
    object_type: &'object TObject,
    outer_object: &'object TObject,
    method_name: Word,
    access_span: Span,
    has_magic_call: bool,
    result: &mut MethodResolutionResult,
) -> Vec<MethodCandidate<'ctx>>
where
    A: Arena,
{
    let mut candidates = vec![];

    let Some(name) = object_type.get_name() else {
        if std::ptr::eq(object_type, outer_object) {
            result.has_ambiguous_target = true;

            if !has_magic_call {
                let method_name_bytes: &[u8] = method_name.as_ref();
                let has_method_assertion = type_has_method_assertion(object_type, method_name_bytes);
                if !has_method_assertion {
                    report_call_on_ambiguous_object(context, object.span(), selector.span());
                }
            }
        }

        return candidates;
    };

    let Some(class_metadata) = context.codebase.get_class_like_by_name(name) else {
        result.has_invalid_target = true;
        report_non_existent_class_like(context, object.span(), name);
        return candidates;
    };

    let mut visibility_id = MethodIdentifier::new(class_metadata.original_name, method_name);
    let mut method_id = visibility_id;
    // From inside a class, a private method of that class wins over any method of the same name on a subclass object.
    let function_like_metadata =
        private_member_scope(context.codebase, class_metadata.name, block_context.scope.get_class_like_name())
            .and_then(|scope_metadata| {
                let scope_method_id = MethodIdentifier::new(scope_metadata.original_name, method_name);
                let scope_method = context.codebase.get_method_by_id(&scope_method_id)?;
                if !scope_method.method_metadata.as_ref().is_some_and(|metadata| metadata.visibility.is_private()) {
                    return None;
                }

                method_id = scope_method_id;
                visibility_id = scope_method_id;

                Some(scope_method)
            })
            .or_else(|| context.codebase.get_method_by_id(&method_id))
            .or_else(|| {
                method_id = context.codebase.get_declaring_method_identifier(&method_id);
                context.codebase.get_method_by_id(&method_id)
            })
            .filter(|metadata| {
                !has_magic_call
                    || metadata.flags.is_magic_method()
                    || is_method_visible_by_id(context, block_context, &visibility_id)
            });

    if let Some(function_like_metadata) = function_like_metadata {
        if (!has_magic_call || function_like_metadata.flags.is_magic_method())
            && !check_method_visibility_by_id(
                context,
                Some(block_context),
                &visibility_id,
                access_span,
                Some(selector.span()),
            )
        {
            result.has_invalid_target = true;
        }

        if !check_where_method_constraints(
            context,
            object_type,
            object,
            selector,
            class_metadata,
            function_like_metadata,
            class_metadata.original_name,
        ) {
            result.has_invalid_target = true;
        }

        if function_like_metadata.flags.is_magic_method() {
            let lowercase_method = method_name.to_ascii_lowercase();
            let is_pseudo = class_metadata.pseudo_methods.contains(&lowercase_method)
                || class_metadata.all_parent_classes.iter().any(|parent_name| {
                    context
                        .codebase
                        .get_class_like_by_name(*parent_name)
                        .is_some_and(|parent| parent.pseudo_methods.contains(&lowercase_method))
                });

            let mut is_inherited = false;

            if is_pseudo {
                for parent_class_name in &class_metadata.all_parent_classes {
                    if let Some(parent_metadata) = context.codebase.get_class_like_by_name(*parent_class_name)
                        && parent_metadata.methods.contains(&lowercase_method)
                        && !parent_metadata.pseudo_methods.contains(&lowercase_method)
                    {
                        is_inherited = true;
                        break;
                    }
                }
            }

            if function_like_metadata.flags.is_static() {
                result.has_invalid_target = true;

                report_dynamic_static_method_call(
                    context,
                    object.span(),
                    selector.span(),
                    class_metadata.original_name,
                    method_name,
                    has_magic_call,
                );
            } else if !has_magic_call && !is_inherited && !class_metadata.kind.is_interface() {
                if class_metadata.flags.is_final() && !class_metadata.flags.is_abstract() {
                    report_magic_call_without_call_method(
                        context,
                        object.span(),
                        selector.span(),
                        class_metadata.original_name,
                        method_name,
                        false,
                    );
                } else {
                    report_possibly_missing_magic_call(
                        context,
                        object.span(),
                        selector.span(),
                        class_metadata.original_name,
                        method_name,
                        false,
                    );
                }
            }
        }

        let is_intersection_member = !std::ptr::eq(object_type, outer_object);
        candidates.push(MethodCandidate {
            metadata: class_metadata,
            method_identifier: method_id,
            object: if is_intersection_member { object_type.clone() } else { outer_object.clone() },
            classname: name,
            mixin_without_magic_method: None,
            receiver_object: is_intersection_member.then(|| outer_object.clone()),
            from_mixin: false,
        });
    } else if !class_metadata.require_extends.is_empty() || !class_metadata.require_implements.is_empty() {
        for required_class in class_metadata.require_extends.iter().chain(class_metadata.require_implements.iter()) {
            let Some(required_metadata) = context.codebase.get_class_like_by_name(*required_class) else {
                continue;
            };

            let mut required_method_id = MethodIdentifier::new(required_metadata.original_name, method_name);
            let method_metadata = context.codebase.get_method_by_id(&required_method_id).or_else(|| {
                required_method_id = context.codebase.get_declaring_method_identifier(&required_method_id);
                context.codebase.get_method_by_id(&required_method_id)
            });

            if method_metadata.is_some() {
                candidates.push(MethodCandidate {
                    metadata: required_metadata,
                    method_identifier: required_method_id,
                    object: outer_object.clone(),
                    classname: *required_class,
                    mixin_without_magic_method: None,
                    receiver_object: None,
                    from_mixin: false,
                });
                break;
            }
        }
    } else if !class_metadata.mixins.is_empty() {
        // Search mixins for the method. If has_magic_call is false, we track that
        // the method was found in a mixin without the required magic method.
        let mixin_types = collect_mixin_types(context.codebase, class_metadata, outer_object, &class_metadata.mixins);

        let mut found_at_depth = None;
        for (mixin_class_name, mixin_object, depth) in mixin_types {
            if found_at_depth.is_some_and(|found_at_depth| depth > found_at_depth) {
                break;
            }

            let Some(mixin_metadata) = context.codebase.get_class_like_by_name(mixin_class_name) else {
                continue;
            };

            let mut mixin_method_id = MethodIdentifier::new(mixin_metadata.original_name, method_name);
            let function_like_metadata = context.codebase.get_method_by_id(&mixin_method_id).or_else(|| {
                mixin_method_id = context.codebase.get_declaring_method_identifier(&mixin_method_id);
                context.codebase.get_method_by_id(&mixin_method_id)
            });

            if let Some(function_like_metadata) = function_like_metadata {
                if !check_method_visibility_by_id(
                    context,
                    Some(block_context),
                    &MethodIdentifier::new(mixin_metadata.original_name, method_name),
                    access_span,
                    Some(selector.span()),
                ) {
                    result.has_invalid_target = true;
                    continue;
                }

                if let Some(method_metadata) = &function_like_metadata.method_metadata
                    && !method_metadata.visibility.is_public()
                {
                    continue;
                }

                // Track if this method was found without magic call support
                let mixin_info = if has_magic_call {
                    None
                } else {
                    Some(MixinWithoutMagicMethod { mixin_class_name, target_is_final: class_metadata.flags.is_final() })
                };

                // Bind `$this`/`static` in the mixin method's return type to the
                // receiver, not the mixin class: `@mixin` methods behave as if
                // declared on the class carrying the tag.
                found_at_depth = Some(depth);
                candidates.push(MethodCandidate {
                    metadata: mixin_metadata,
                    method_identifier: mixin_method_id,
                    object: mixin_object,
                    classname: mixin_class_name,
                    mixin_without_magic_method: mixin_info,
                    receiver_object: Some(outer_object.clone()),
                    from_mixin: true,
                });
            }
        }
    }

    if let Some(intersection_types) = object_type.get_intersection_types() {
        for intersected_atomic in intersection_types {
            match intersected_atomic {
                TAtomic::Object(intersected_object) => {
                    // Recursively search in the intersection types
                    candidates.extend(get_method_candidates_from_object(
                        context,
                        block_context,
                        object,
                        selector,
                        intersected_object,
                        object_type,
                        method_name,
                        access_span,
                        has_magic_call,
                        result,
                    ));
                }
                TAtomic::GenericParameter(generic_parameter) => {
                    // If the intersection type is a generic parameter, we need to check its constraint
                    for constraint_atomic in generic_parameter.constraint.types.as_ref() {
                        if let TAtomic::Object(intersected_object) = constraint_atomic {
                            // Recursively search in the intersection types
                            candidates.extend(get_method_candidates_from_object(
                                context,
                                block_context,
                                object,
                                selector,
                                intersected_object,
                                object_type,
                                method_name,
                                access_span,
                                has_magic_call,
                                result,
                            ));
                        }
                    }
                }
                _ => {
                    // For other atomic types, we do not need to do anything special
                }
            }
        }
    }

    if candidates.len() > 1 {
        // PHP calls a method another member of the intersection declares without reaching `__call()`.
        if candidates.iter().any(|candidate| !candidate.from_mixin) {
            candidates.retain(|candidate| !candidate.from_mixin);
        }

        let mut seen = HashSet::default();
        candidates.retain(|candidate| seen.insert(candidate.method_identifier));

        if object_type.get_intersection_types().is_some() {
            retain_narrowest_returns(context.codebase, &mut candidates, |candidate| &candidate.method_identifier);
        }
    }

    candidates
}

/// Keeps the methods of an intersection whose declared return type no other
/// method narrows: the value is all of the types at once, so the narrowest
/// declaration holds.
pub(crate) fn retain_narrowest_returns<T>(
    codebase: &CodebaseMetadata,
    methods: &mut Vec<T>,
    method_identifier: impl Fn(&T) -> &MethodIdentifier,
) {
    let return_types: Vec<Option<&TUnion>> = methods
        .iter()
        .map(|method| {
            codebase
                .get_method_by_id(method_identifier(method))
                .and_then(|metadata| metadata.return_type_metadata.as_ref())
                .map(|return_type| &return_type.type_union)
        })
        .collect();

    if return_types.iter().flatten().any(|return_type| return_type.has_template_or_static()) {
        return;
    }

    let is_narrower = |narrow: Option<&TUnion>, wide: Option<&TUnion>| match (narrow, wide) {
        (Some(_), None) => true,
        (Some(narrow), Some(wide)) => {
            is_contained_by(codebase, narrow, wide, false, false, false, &mut ComparisonResult::new())
                && !is_contained_by(codebase, wide, narrow, false, false, false, &mut ComparisonResult::new())
        }
        _ => false,
    };

    let mut index = 0;
    methods.retain(|_| {
        let current = return_types[index];
        index += 1;

        !return_types.iter().any(|other| is_narrower(*other, current))
    });
}

fn check_where_method_constraints<A>(
    context: &mut Context<'_, '_, A>,
    object_type: &TObject,
    object: &Expression,
    selector: &ClassLikeMemberSelector,
    class_like_metadata: &ClassLikeMetadata,
    function_like_metadata: &FunctionLikeMetadata,
    defining_class_id: Word,
) -> bool
where
    A: Arena,
{
    let Some(method_metadata) = function_like_metadata.method_metadata.as_ref() else {
        return true;
    };

    if method_metadata.where_constraints.is_empty() {
        return true;
    }

    for (&template_name, constraint) in &method_metadata.where_constraints {
        let actual_template_type = get_specialized_template_type(
            context.codebase,
            template_name,
            defining_class_id,
            class_like_metadata,
            object_type.get_type_parameters(),
        )
        .unwrap_or_else(get_mixed);

        if is_contained_by(
            context.codebase,
            &actual_template_type,
            &constraint.type_union,
            false,
            false,
            false,
            &mut ComparisonResult::default(),
        ) {
            continue;
        }

        let required_constraint_str = constraint.type_union.get_id();
        let actual_template_type_str = actual_template_type.get_id();

        context.collector.report_with_code(
            IssueCode::WhereConstraintViolation,
            Issue::error(format!(
                "Method call violates `@where` constraint for template `{template_name}`.",
            ))
            .with_annotation(
                Annotation::primary(selector.span())
                    .with_message("This method cannot be called here..."),
            )
            .with_annotation(
                Annotation::secondary(object.span())
                    .with_message(format!(
                        "...because this object's template parameter `{template_name}` is type `{actual_template_type_str}`...",
                    )),
            )
            .with_annotation(
                Annotation::secondary(constraint.span)
                    .with_message(format!(
                        "...but this `@where` clause requires it to be `{required_constraint_str}`.",
                    )),
            )
            .with_note(
                "The `@where` tag on a method adds a constraint that must be satisfied by the object's generic types at the time of the call."
            )
            .with_help(
                format!("Ensure the object's template parameter `{template_name}` satisfies the `{required_constraint_str}` constraint before calling this method.")
            ),
        );

        return false;
    }

    true
}

fn report_call_on_non_object<A>(
    context: &mut Context<'_, '_, A>,
    object_type: &TUnion,
    atomic_type: &TAtomic,
    obj_span: Span,
    selector: &ClassLikeMemberSelector,
) where
    A: Arena,
{
    let type_str = atomic_type.get_id();
    let object_type_str = object_type.get_id();
    let target = if type_str == object_type_str {
        format!("a non-object type (`{type_str}`)")
    } else {
        format!("type `{object_type_str}`, which can be `{type_str}`")
    };

    let issue_msg = match selector {
        ClassLikeMemberSelector::Identifier(id) => {
            format!("Attempting to call method `{}()` on {target}.", BytesDisplay(id.value))
        }
        _ => format!("Attempting to access a method on {target}."),
    };

    context.collector.report_with_code(
        if atomic_type.is_mixed() { IssueCode::MixedMethodAccess } else { IssueCode::InvalidMethodAccess },
        Issue::error(issue_msg)
            .with_annotation(Annotation::primary(selector.span()).with_message("Cannot call method here"))
            .with_annotation(
                Annotation::secondary(obj_span).with_message(format!("This expression has type `{object_type_str}`")),
            ),
    );
}

fn report_call_on_ambiguous_object<A>(context: &mut Context<'_, '_, A>, obj_span: Span, selector_span: Span)
where
    A: Arena,
{
    context.collector.report_with_code(
        IssueCode::AmbiguousObjectMethodAccess,
        Issue::warning("Cannot statically verify method call on a generic `object` type.")
            .with_annotation(Annotation::primary(selector_span).with_message("Cannot verify this method call"))
            .with_annotation(
                Annotation::secondary(obj_span).with_message("This expression has the general type `object`"),
            )
            .with_help("Provide a more specific type hint for the object for robust analysis."),
    );
}

pub(crate) fn report_non_existent_method<A>(
    context: &mut Context<'_, '_, A>,
    obj_span: Span,
    selector_span: Span,
    classname: Word,
    method_name: Word,
) where
    A: Arena,
{
    let classname = display_class_like_name(context, classname);
    let method_name = display_method_name(context, classname, method_name);
    context.collector.report_with_code(
        IssueCode::NonExistentMethod,
        Issue::error(format!("Method `{method_name}` does not exist on type `{classname}`."))
            .with_annotation(Annotation::primary(selector_span).with_message("This method selection is invalid"))
            .with_annotation(
                Annotation::secondary(obj_span).with_message(format!("This expression has type `{classname}`")),
            )
            .with_help(format!("Ensure the `{method_name}` method is defined in the `{classname}` class-like.")),
    );
}

pub(crate) fn report_non_documented_method<A>(
    context: &mut Context<'_, '_, A>,
    obj_span: Span,
    selector_span: Span,
    classname: Word,
    method_name: Word,
) where
    A: Arena,
{
    let classname = display_class_like_name(context, classname);
    let method_name = display_method_name(context, classname, method_name);
    context.collector.report_with_code(
        IssueCode::NonDocumentedMethod,
        Issue::warning(format!(
            "Ambiguous method call to `{method_name}` on class `{classname}`."
        ))
        .with_annotation(
            Annotation::primary(selector_span).with_message("This method is not explicitly defined"),
        )
        .with_annotation(
            Annotation::secondary(obj_span).with_message(format!("On an object of type `{classname}`")),
        )
        .with_note(
            "While this call might be handled by `__call()` or `__callStatic()`, Mago cannot verify its arguments or return type without a corresponding `@method` docblock tag.",
        )
        .with_help(format!(
            "To enable full analysis, add a `@method` tag to the docblock of the `{classname}` class. For example: `/** @method returnType {method_name}(argType $argName) */`"
        )),
    );
}

/// Reports a warning when a method is found in a mixin but the target class lacks __call.
/// This is a warning because a subclass might implement __call.
fn report_possibly_non_existent_mixin_method<A>(
    context: &mut Context<'_, '_, A>,
    obj_span: Span,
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
            "Method `{method_name}` might not exist on type `{classname}` at runtime."
        ))
        .with_annotation(
            Annotation::primary(selector_span).with_message("Method might not exist"),
        )
        .with_annotation(
            Annotation::secondary(obj_span).with_message(format!("On an instance of `{classname}`")),
        )
        .with_note(format!(
            "The method `{method_name}` is defined in mixin class `{mixin_classname}`, but `{classname}` does not have a `__call` method to forward the call."
        ))
        .with_note(
            "A subclass of this class could implement `__call` to handle this, so the call might succeed at runtime."
        )
        .with_help(format!(
            "Add a `__call` method to `{classname}`, or make `{classname}` final if this should be an error."
        )),
    );
}

/// Reports an error when a method is found in a mixin but the target final class lacks __call.
/// This is an error because no subclass can exist to implement __call.
fn report_non_existent_mixin_method<A>(
    context: &mut Context<'_, '_, A>,
    obj_span: Span,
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
            "Method `{method_name}` does not exist on final type `{classname}`."
        ))
        .with_annotation(
            Annotation::primary(selector_span).with_message("Method does not exist"),
        )
        .with_annotation(
            Annotation::secondary(obj_span).with_message(format!("On an instance of final class `{classname}`")),
        )
        .with_note(format!(
            "The method `{method_name}` is defined in mixin class `{mixin_classname}`, but `{classname}` is final and does not have a `__call` method to forward the call."
        ))
        .with_help(format!(
            "Add a `__call` method to `{classname}` to handle mixin method calls."
        )),
    );
}

pub(super) fn report_possibly_missing_magic_call<A>(
    context: &mut Context<'_, '_, A>,
    obj_span: Span,
    selector_span: Span,
    classname: Word,
    method_name: Word,
    is_static: bool,
) where
    A: Arena,
{
    let magic_method_name = if is_static { "__callStatic" } else { "__call" };
    let classname = display_class_like_name(context, classname);
    let method_name = display_method_name(context, classname, method_name);

    context.collector.report_with_code(
        IssueCode::PossiblyNonExistentMethod,
        Issue::warning(format!(
            "Call to documented magic method `{method_name}()` on a class that may not handle it."
        ))
        .with_annotation(
            Annotation::primary(selector_span).with_message("This magic method is documented but may not be callable"),
        )
        .with_annotation(
            Annotation::secondary(obj_span)
                .with_message(format!("Class `{classname}` is missing the `{magic_method_name}` method")),
        )
        .with_note(format!(
            "The class `{classname}` has a `@method` tag for `{method_name}` but does not have a `{magic_method_name}` method to handle the call. A subclass could provide `{magic_method_name}` at runtime, so this is only a warning; if `{classname}` were final, this would be a hard error."
        ))
        .with_help(format!(
            "Add a `{magic_method_name}` method to `{classname}`, or make `{classname}` final if calls to `{method_name}` should be rejected outright."
        )),
    );
}

pub(super) fn report_magic_call_without_call_method<A>(
    context: &mut Context<'_, '_, A>,
    obj_span: Span,
    selector_span: Span,
    classname: Word,
    method_name: Word,
    is_static: bool,
) where
    A: Arena,
{
    let magic_method_name = if is_static { "__callStatic" } else { "__call" };
    let classname = display_class_like_name(context, classname);
    let method_name = display_method_name(context, classname, method_name);

    context.collector.report_with_code(
        IssueCode::MissingMagicMethod,
        Issue::error(format!(
            "Call to documented magic method `{method_name}()` on a class that cannot handle it."
        ))
        .with_annotation(
            Annotation::primary(selector_span)
                .with_message("This magic method is documented but cannot be called"),
        )
        .with_annotation(
            Annotation::secondary(obj_span).with_message(format!("Class `{classname}` is missing the `{magic_method_name}` method")),
        )
        .with_note(
            format!("The class `{classname}` has a `@method` tag for `{method_name}` but does not have a `{magic_method_name}` method to handle the call. This will cause a fatal `Error` at runtime.")
        )
        .with_help(
            format!("Add a `{magic_method_name}` method to the `{classname}` class to handle calls to magic methods.")
        ),
    );
}

pub(super) fn report_dynamic_static_method_call<A>(
    context: &mut Context<'_, '_, A>,
    obj_span: Span,
    selector_span: Span,
    classname: Word,
    method_name: Word,
    has_magic_call: bool,
) where
    A: Arena,
{
    let classname = display_class_like_name(context, classname);
    let method_name = display_method_name(context, classname, method_name);
    let mut issue =
        Issue::error(format!("Cannot call magic static method `{classname}::{method_name}` on an instance."))
            .with_annotation(
                Annotation::primary(selector_span)
                    .with_message("This magic method is static and must be called statically"),
            )
            .with_annotation(
                Annotation::secondary(obj_span).with_message(format!("Called on an instance of `{classname}`")),
            );

    if has_magic_call {
        issue = issue
            .with_note(format!(
                "The magic method `{method_name}` is documented as `static` and is intended to be handled by `__callStatic()`."
            ))
            .with_note(
                "However, because it's being called on an instance (`->`), the call will be routed to the existing `__call()` method instead."
            )
            .with_note(
                "This is likely not the intended behavior and may lead to unexpected errors."
            );
    } else {
        issue = issue
            .with_note(
                "Magic methods defined with `@method static` are handled by `__callStatic()`."
            )
            .with_note(
                "When called on an instance (`->`), PHP attempts to route the call to a `__call()` method."
            )
            .with_note(format!(
                "Since the class `{classname}` is missing a `__call()` method, this will cause a fatal `Error` at runtime."
            ));
    }

    context.collector.report_with_code(
        IssueCode::DynamicStaticMethodCall,
        issue.with_help(format!("Call this method statically instead: `{classname}::{method_name}`.")),
    );
}

fn has_proven_method(block_context: &BlockContext<'_>, object_type: &TObject, method_name: Word) -> bool {
    type_has_method_assertion(object_type, method_name.as_bytes())
        || (matches!(object_type, TObject::Named(named) if named.is_static)
            && is_static_method_proven(block_context, method_name))
}

/// Checks if a type has a known method assertion for the given method name.
///
/// This checks for `HasMethod` types or intersection types containing them.
/// Comparison is case-insensitive since PHP method names are case-insensitive.
pub(crate) fn type_has_method_assertion(object_type: &TObject, method_name: &[u8]) -> bool {
    match object_type {
        TObject::HasMethod(has_method) => {
            if has_method.has_method(method_name) {
                return true;
            }

            has_method.intersection_types.as_ref().is_some_and(|types| {
                types.iter().any(|atomic| {
                    if let TAtomic::Object(obj) = atomic { type_has_method_assertion(obj, method_name) } else { false }
                })
            })
        }
        TObject::HasProperty(has_property) => has_property.intersection_types.as_ref().is_some_and(|types| {
            types.iter().any(|atomic| {
                if let TAtomic::Object(obj) = atomic { type_has_method_assertion(obj, method_name) } else { false }
            })
        }),
        TObject::Named(named_object) => named_object.get_intersection_types().is_some_and(|intersection_types| {
            intersection_types.iter().any(|atomic| {
                if let TAtomic::Object(obj) = atomic { type_has_method_assertion(obj, method_name) } else { false }
            })
        }),
        _ => false,
    }
}

pub(crate) fn has_incomplete_hierarchy(codebase: &CodebaseMetadata, object_type: &TObject) -> bool {
    object_type.get_name().is_some_and(|name| {
        codebase.get_class_like_by_name(name).is_none_or(ClassLikeMetadata::has_incomplete_hierarchy)
    }) || object_type.get_intersection_types().is_some_and(|types| {
        types.iter().any(|atomic| match atomic {
            TAtomic::Object(object) => has_incomplete_hierarchy(codebase, object),
            TAtomic::GenericParameter(parameter) => {
                parameter.constraint.types.iter().any(
                    |atomic| matches!(atomic, TAtomic::Object(object) if has_incomplete_hierarchy(codebase, object)),
                )
            }
            TAtomic::Reference(_) => true,
            _ => false,
        })
    })
}

pub(crate) fn collect_mixin_types(
    codebase: &CodebaseMetadata,
    class_metadata: &ClassLikeMetadata,
    outer_object: &TObject,
    mixins: &[TypeMetadata],
) -> Vec<(Word, TObject, usize)> {
    let mut results = Vec::new();
    let mut visited = HashSet::default();
    collect_mixin_types_into(codebase, class_metadata, outer_object, mixins, &mut results, &mut visited, 0);
    results.sort_by_key(|(_, _, depth)| *depth);

    results
}

fn collect_mixin_types_into(
    codebase: &CodebaseMetadata,
    class_metadata: &ClassLikeMetadata,
    outer_object: &TObject,
    mixins: &[TypeMetadata],
    results: &mut Vec<(Word, TObject, usize)>,
    visited: &mut HashSet<Word>,
    depth: usize,
) {
    let mut direct: Vec<(Word, &TObject)> = Vec::new();

    for mixin_type in mixins {
        for mixin_atomic in mixin_type.type_union.types.as_ref() {
            match mixin_atomic {
                TAtomic::Object(obj @ TObject::Named(named)) => {
                    direct.push((named.name.to_ascii_lowercase(), obj));
                }
                TAtomic::Object(obj @ TObject::Enum(enum_type)) => {
                    direct.push((enum_type.name.to_ascii_lowercase(), obj));
                }
                TAtomic::GenericParameter(TGenericParameter {
                    parameter_name, constraint, defining_entity, ..
                }) => {
                    let mut resolved = false;

                    if let TObject::Named(named_object) = outer_object
                        && let Some(type_params) = named_object.get_type_parameters()
                        && let GenericParent::ClassLike(defining_class) = defining_entity
                        && named_object.name.as_bytes().eq_ignore_ascii_case(defining_class.as_bytes())
                        && let Some(index) = class_metadata.get_template_index_for_name(*parameter_name)
                        && let Some(concrete_type) = type_params.get(index)
                    {
                        for atomic in concrete_type.types.as_ref() {
                            match atomic {
                                TAtomic::Object(obj @ TObject::Named(named)) => {
                                    direct.push((named.name.to_ascii_lowercase(), obj));
                                    resolved = true;
                                }
                                TAtomic::Object(obj @ TObject::Enum(enum_type)) => {
                                    direct.push((enum_type.name.to_ascii_lowercase(), obj));
                                    resolved = true;
                                }
                                _ => {}
                            }
                        }
                    }

                    if !resolved {
                        for constraint_atomic in constraint.types.as_ref() {
                            match constraint_atomic {
                                TAtomic::Object(obj @ TObject::Named(named)) => {
                                    direct.push((named.name.to_ascii_lowercase(), obj));
                                }
                                TAtomic::Object(obj @ TObject::Enum(enum_type)) => {
                                    direct.push((enum_type.name.to_ascii_lowercase(), obj));
                                }
                                _ => {}
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    for (name, obj) in direct {
        if !visited.insert(name) {
            continue;
        }

        let specialized_obj = specialize_mixin_object(codebase, class_metadata, outer_object, obj);
        let obj = specialized_obj.as_ref().unwrap_or(obj);

        results.push((name, obj.clone(), depth));

        if let Some(mixin_metadata) = codebase.get_class_like_by_name(name)
            && !mixin_metadata.mixins.is_empty()
        {
            collect_mixin_types_into(
                codebase,
                mixin_metadata,
                obj,
                &mixin_metadata.mixins,
                results,
                visited,
                depth + 1,
            );
        }
    }
}

/// Substitutes the carrier class's template parameters inside a mixin tag's type
/// arguments (`@mixin Builder<TItem>`) with the receiver's actual type arguments.
pub(crate) fn specialize_mixin_object(
    codebase: &CodebaseMetadata,
    carrier_metadata: &ClassLikeMetadata,
    carrier_object: &TObject,
    mixin_object: &TObject,
) -> Option<TObject> {
    let TObject::Named(named) = mixin_object else {
        return None;
    };

    let parameters = named.type_parameters.as_deref()?;

    if !parameters.iter().any(|parameter| parameter.has_template_types()) {
        return None;
    }

    let TObject::Named(carrier) = carrier_object else {
        return None;
    };

    let carrier_parameters = carrier.type_parameters.as_ref()?;
    // A template nested in an argument (`@mixin Box<Pair<T, int>>`) is replaced as well.
    let nested_replacements = TemplateResult::new(
        IndexMap::default(),
        carrier_metadata
            .template_types
            .keys()
            .zip(carrier_parameters.iter())
            .map(|(name, parameter)| {
                (*name, HashMap::from_iter([(GenericParent::ClassLike(carrier_metadata.name), parameter.clone())]))
            })
            .collect(),
    );

    // A projected carrier argument (`Many<*>`, `Many<covariant Post>`) projects the mixin argument
    // that is its template: `*` reads as the template's bound, and neither takes writes.
    let projection = |parameter: &TUnion| -> Option<(TUnion, Variance)> {
        let TAtomic::GenericParameter(generic) = parameter.get_single() else {
            return None;
        };

        if generic.defining_entity != GenericParent::ClassLike(carrier_metadata.name) {
            return None;
        }

        let offset = carrier_metadata.template_types.get_index_of(&generic.parameter_name)?;
        match carrier.get_variance(offset)? {
            Variance::Bivariant => Some(((*generic.constraint).clone(), Variance::Covariant)),
            Variance::Covariant => Some((carrier_parameters.get(offset)?.clone(), Variance::Covariant)),
            Variance::Contravariant => Some((carrier_parameters.get(offset)?.clone(), Variance::Contravariant)),
            Variance::Invariant => None,
        }
    };

    let mut variances = Vec::with_capacity(parameters.len());
    let mut named = named.clone();
    named.type_parameters = Some(
        parameters
            .iter()
            .map(|parameter| {
                if !parameter.is_generic_parameter() {
                    variances.push(Variance::Invariant);
                    return inferred_type_replacer::replace(parameter, &nested_replacements, codebase);
                }

                if let Some((projected, variance)) = projection(parameter) {
                    variances.push(variance);
                    return projected;
                }

                variances.push(Variance::Invariant);
                super::class_template_type_collector::resolve_template_parameter(
                    codebase,
                    parameter,
                    carrier_metadata,
                    carrier_parameters,
                )
                .unwrap_or_else(|| parameter.clone())
            })
            .collect(),
    );

    if variances.iter().any(|variance| !variance.is_invariant()) {
        named.variances = Some(Box::new(variances));
    }

    Some(TObject::Named(named))
}
