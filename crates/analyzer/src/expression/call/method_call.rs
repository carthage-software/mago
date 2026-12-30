use mago_allocator::Arena;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::word;
use std::rc::Rc;

use crate::expression::access::property_access::is_isset_from_loop_mixed;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::identifier::method::MethodIdentifier;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::ttype::TType;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_mixed_maybe_from_loop;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_null;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::union::TUnion;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Access;
use mago_syntax::cst::ArgumentList;
use mago_syntax::cst::Call;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;
use mago_syntax::cst::MethodCall;
use mago_syntax::cst::Node;
use mago_syntax::cst::NullSafeMethodCall;
use mago_syntax::cst::NullSafePropertyAccess;
use mago_syntax::cst::Variable;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::call::analyze_invocation_targets;
use crate::expression::call::record_external_method_call;
use crate::expression::call::record_external_method_call_targets;
use crate::invocation::Invocation;
use crate::invocation::InvocationArgumentsSource;
use crate::invocation::InvocationTarget;
use crate::invocation::MethodInvocationKind;
use crate::invocation::MethodTargetContext;
use crate::invocation::analyzer::analyze_invocation;
use crate::invocation::analyzer::apply_callable_signature;
use crate::invocation::post_process::post_invocation_process;
use crate::invocation::return_type_fetcher::fetch_declared_invocation_return_type;
use crate::invocation::return_type_fetcher::fetch_function_like_provider_return_type;
use crate::invocation::return_type_fetcher::fetch_invocation_return_type;
use crate::invocation::template_result::populate_template_result_from_invocation;
use crate::plugin::ExpressionHookResult;
use crate::plugin::context::HookContext;
use crate::resolver::method::UndocumentedMethod;
use crate::resolver::method::UnresolvedMethod;
use crate::resolver::method::report_non_documented_method;
use crate::resolver::method::report_non_existent_method;
use crate::resolver::method::resolve_method_targets;
use crate::utils::availability;
use crate::utils::expression::get_block_expression_id;
use crate::utils::expression::has_assignment;
use crate::utils::expression::may_reassign_access_chain;
use crate::utils::expression::merge_conditional_locals;
use crate::utils::misc::unwrap_expression;
use crate::utils::symbol_existence::method_exists_key;
use crate::visibility::check_method_visibility_by_id;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for MethodCall<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        if context.plugin_registry.has_method_call_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            let result = context.plugin_registry.before_method_call(self, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }

            match result {
                ExpressionHookResult::Continue => {}
                ExpressionHookResult::Skip => {
                    return Ok(());
                }
                ExpressionHookResult::SkipWithType(ty) => {
                    artifacts.set_expression_type(&self.span(), ty);
                    return Ok(());
                }
            }
        }

        analyze_method_call(
            context,
            block_context,
            artifacts,
            self.object,
            &self.method,
            &self.argument_list,
            false, // is_nullsafe
            self.arrow.span(),
            self.span(),
        )?;

        if context.plugin_registry.has_method_call_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            context.plugin_registry.after_method_call(self, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        Ok(())
    }
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for NullSafeMethodCall<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        if context.plugin_registry.has_nullsafe_method_call_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            let result = context.plugin_registry.before_nullsafe_method_call(self, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }

            match result {
                ExpressionHookResult::Continue => {}
                ExpressionHookResult::Skip => {
                    return Ok(());
                }
                ExpressionHookResult::SkipWithType(ty) => {
                    artifacts.set_expression_type(&self.span(), ty);
                    return Ok(());
                }
            }
        }

        let pre_call_locals =
            has_assignment(Node::ArgumentList(&self.argument_list)).then(|| block_context.locals.clone());

        analyze_method_call(
            context,
            block_context,
            artifacts,
            self.object,
            &self.method,
            &self.argument_list,
            true, // is_nullsafe
            self.question_mark_arrow.span(),
            self.span(),
        )?;

        if let Some(mut pre_call_locals) = pre_call_locals
            && artifacts.get_expression_type(self.object).is_some_and(TUnion::can_be_null)
        {
            if let Expression::Variable(Variable::Direct(receiver)) = unwrap_expression(self.object)
                && let Some(receiver_type) = pre_call_locals.get_mut(&word(receiver.name))
            {
                *receiver_type = Rc::new(get_null());
            }

            merge_conditional_locals(context, block_context, &pre_call_locals);
        }

        if context.plugin_registry.has_nullsafe_method_call_hooks() {
            let mut hook_context = HookContext::new(context.codebase, context.source_file, block_context, artifacts);
            context.plugin_registry.after_nullsafe_method_call(self, &mut hook_context)?;
            for reported in hook_context.take_issues() {
                context.collector.report_with_code(reported.code, reported.issue);
            }
        }

        Ok(())
    }
}

/// Analyzes an implicit method call that doesn't correspond to a direct call expression
/// in the source code.
///
/// This function simulates a method invocation to determine its return type and analyze
/// potential side effects. It is primarily used for operations that trigger "magic methods"
/// at runtime.
///
/// ### Use Cases
///
/// - **String Casting**: Analyzing the `__toString()` method when an object is cast
///   to a string (e.g., `(string) $obj`).
/// - **Cloning**: Analyzing the `__clone()` method when an object is cloned
///   (e.g., `clone $obj`).
///
/// ### Process
///
/// 1. Checks if the method is visible from the current context.
/// 2. Constructs a synthetic `Invocation` to represent the call with no arguments.
/// 3. Resolves template parameters from the target object type.
/// 4. Fetches the method's return type.
/// 5. Performs post-invocation analysis.
///
/// ### Arguments
///
/// - `object_type`: The type of the object on which the method is implicitly called.
/// - `method_identifier`: The identifier for the method (e.g., `__toString`).
/// - `span`: The code span of the expression triggering the call (e.g., the cast expression).
///
/// ### Returns
///
/// A `Result` containing the `TUnion` type of the method's return value. If the method
/// is not visible, it returns the `never` type.
pub fn analyze_implicit_method_call<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    object_type: &TObject,
    object_variable: Option<&[u8]>,
    method_identifier: MethodIdentifier,
    class_like_metadata: &'ctx ClassLikeMetadata,
    method_metadata: &'ctx FunctionLikeMetadata,
    arguments_source: Option<InvocationArgumentsSource<'_, 'arena>>,
    span: Span,
) -> Result<TUnion, AnalysisError>
where
    A: Arena,
{
    if !check_method_visibility_by_id(context, Some(block_context), &method_identifier, span, None) {
        return Ok(get_never()); // Not visible, return never type.
    }

    let mut template_result = TemplateResult::default();

    let method_target_context = MethodTargetContext {
        invocation_kind: MethodInvocationKind::Instance,
        declaring_method_id: Some(method_identifier),
        class_like_metadata,
        class_type: StaticClassType::Object(object_type.clone()),
        declaring_object_type: None,
    };

    let invocation = Invocation::new(
        InvocationTarget::FunctionLike {
            identifier: FunctionLikeIdentifier::Method(
                method_identifier.get_class_name(),
                method_identifier.get_method_name(),
            ),
            metadata: method_metadata,
            inferred_return_type: None,
            effective_signature: None,
            method_context: Some(method_target_context),
            span,
        },
        arguments_source.unwrap_or(InvocationArgumentsSource::None(span)),
        span,
    );

    populate_template_result_from_invocation(context, &invocation, &mut template_result);

    let result = fetch_invocation_return_type(
        context,
        block_context,
        artifacts,
        &invocation,
        &template_result,
        &WordMap::default(),
    )?;

    post_invocation_process(
        context,
        block_context,
        artifacts,
        &invocation,
        object_variable,
        &template_result,
        &WordMap::default(),
        false,
    )?;

    Ok(result)
}

#[allow(clippy::expect_used)]
fn analyze_method_call<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    object: &'ast Expression<'arena>,
    selector: &'ast ClassLikeMemberSelector<'arena>,
    argument_list: &'ast ArgumentList<'arena>,
    is_null_safe: bool,
    operator_span: Span,
    span: Span,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    if block_context.flags.collect_initializations()
        && let ClassLikeMemberSelector::Identifier(method_ident) = selector
        && is_this_or_self_returning_chain(object, context, block_context)
    {
        let method_name = mago_word::ascii_lowercase_word(method_ident.value);
        block_context.definitely_called_methods.insert(method_name);
        block_context.called_methods.insert(method_name);
    }

    let mut method_resolution =
        resolve_method_targets(context, block_context, artifacts, object, selector, is_null_safe, operator_span, span)?;

    if artifacts.get_expression_type(object).is_some_and(|ty| ty.is_null() && (is_null_safe || ty.has_nullsafe_null()))
    {
        let mut return_type = get_null();
        return_type.set_nullsafe_null(true);
        artifacts.set_expression_type(&span, return_type);

        return Ok(());
    }

    // The arguments of a nullsafe call, or of a later call in its chain, only run when the receiver is not null.
    let narrowed_receiver = if let Some(receiver) = if is_null_safe { Some(object) } else { nullsafe_receiver(object) }
        && let Some(object_id) = get_block_expression_id(receiver, context, block_context)
    {
        let existing_type = block_context.locals.get(&object_id).cloned();
        match existing_type.clone().or_else(|| artifacts.get_rc_expression_type(receiver).cloned()) {
            Some(object_type) if object_type.can_be_null() => {
                let narrowed = Rc::new(object_type.to_non_nullable());
                block_context.locals.insert(object_id, Rc::clone(&narrowed));

                Some((object_id, existing_type, narrowed))
            }
            _ => None,
        }
    } else {
        None
    };

    let mut invocation_targets = vec![];
    let mut template_results = vec![];
    for resolved_method in method_resolution.resolved_methods {
        let metadata = context
            .codebase
            .get_class_like_by_name(resolved_method.classname)
            .expect("class-like metadata should exist for resolved method");

        let method_metadata = context
            .codebase
            .get_method_by_id(&resolved_method.method_identifier)
            .expect("method metadata should exist for resolved method");

        if method_metadata.is_available_in_version(context.settings.version)
            || !block_context
                .known_functions
                .contains(&method_exists_key(resolved_method.method_identifier.get_method_name()))
        {
            availability::check_method_availability(
                context,
                method_metadata,
                &format_args!(
                    "{}::{}",
                    resolved_method.method_identifier.get_class_name(),
                    resolved_method.method_identifier.get_method_name(),
                ),
                span,
            );
        }

        let method_target_context = MethodTargetContext {
            invocation_kind: MethodInvocationKind::Instance,
            declaring_method_id: Some(resolved_method.method_identifier),
            class_like_metadata: metadata,
            class_type: resolved_method.static_class_type,
            declaring_object_type: resolved_method.declaring_object,
        };

        invocation_targets.push(InvocationTarget::FunctionLike {
            identifier: FunctionLikeIdentifier::Method(
                resolved_method.method_identifier.get_class_name(),
                resolved_method.method_identifier.get_method_name(),
            ),
            metadata: method_metadata,
            inferred_return_type: None,
            effective_signature: None,
            method_context: Some(method_target_context),
            span,
        });
        template_results.push(resolved_method.template_result);
    }

    if !method_resolution.unresolved_methods.is_empty() {
        method_resolution.has_invalid_target |= prepare_unresolved_method_targets(
            context,
            artifacts,
            std::mem::take(&mut method_resolution.unresolved_methods),
            InvocationArgumentsSource::ArgumentList(argument_list),
            span,
            MethodInvocationKind::Instance,
            &mut invocation_targets,
        )?;
    }

    // `is_object()` on a `callable(...)` keeps the signature next to `has-method<'__invoke'>`.
    if let ClassLikeMemberSelector::Identifier(method) = selector
        && method.value.eq_ignore_ascii_case(b"__invoke")
        && let Some(object_type) = artifacts.get_expression_type(object)
    {
        for atomic in object_type.types.iter() {
            let TAtomic::Object(object @ TObject::HasMethod(_)) = atomic else {
                continue;
            };

            for intersected in object.get_intersection_types().into_iter().flatten() {
                if let TAtomic::Callable(callable) = intersected
                    && let Some(signature) = callable.get_signature()
                {
                    invocation_targets.push(InvocationTarget::Callable {
                        source: None,
                        signature: signature.clone(),
                        effective_signature: None,
                        span,
                    });
                }
            }
        }
    }

    let has_resolved_methods = !invocation_targets.is_empty();

    record_external_method_call(context, artifacts, &invocation_targets, span);
    if !method_resolution.undocumented_methods.is_empty() {
        record_external_method_call_targets(
            context,
            artifacts,
            method_resolution.undocumented_methods.iter().map(|method| (method.classname, method.method_name)),
            span,
        );
    }

    let this_variable = get_block_expression_id(object, context, block_context);
    if is_null_safe
        && let Some(var_id) = this_variable.as_ref()
        && !may_reassign_access_chain(object, argument_list.arguments.iter().map(|argument| argument.value()))
    {
        artifacts
            .true_branch_only_assertions
            .entry((span.start.offset, span.end.offset))
            .or_default()
            .entry(*var_id)
            .or_default()
            .push(vec![mago_codex::assertion::Assertion::IsNotType(mago_codex::ttype::atomic::TAtomic::Null)]);
    }

    let encountered_mixed = method_resolution.encountered_mixed;
    if has_resolved_methods || method_resolution.undocumented_methods.is_empty() {
        analyze_invocation_targets(
            context,
            block_context,
            artifacts,
            template_results,
            invocation_targets,
            InvocationArgumentsSource::ArgumentList(argument_list),
            span,
            this_variable,
            encountered_mixed,
            is_null_safe && method_resolution.encountered_null,
            artifacts.get_expression_type(object).is_some_and(|t| t.has_nullsafe_null())
                || nullsafe_chain_may_short_circuit(object, artifacts),
        )?;
    }

    if !method_resolution.undocumented_methods.is_empty() {
        analyze_undocumented_method_return_type(
            context,
            block_context,
            artifacts,
            method_resolution.undocumented_methods,
            argument_list,
            span,
            MethodInvocationKind::Instance,
            !has_resolved_methods,
        )?;
    }

    if encountered_mixed && is_isset_from_loop_mixed(artifacts.get_expression_type(object)) {
        artifacts.set_expression_type(&span, get_mixed_maybe_from_loop(true));
    }

    if let Some((object_id, existing_type, narrowed)) = narrowed_receiver
        && let Some(current) = block_context.locals.get(&object_id)
    {
        if Rc::ptr_eq(current, &narrowed) {
            match existing_type {
                Some(existing_type) => block_context.locals.insert(object_id, existing_type),
                None => block_context.locals.remove(&object_id),
            };
        } else if !current.can_be_null() {
            let current = add_optional_union_type(current.as_ref().clone(), Some(&get_null()), context.codebase);
            block_context.locals.insert(object_id, Rc::new(current));
        }
    }

    Ok(())
}

/// Gives external callable-signature providers an opportunity to establish
/// otherwise unresolved methods before Mago reports them as non-existent.
pub(crate) fn prepare_unresolved_method_targets<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    artifacts: &AnalysisArtifacts,
    unresolved_methods: Vec<UnresolvedMethod>,
    arguments: InvocationArgumentsSource<'_, 'arena>,
    span: Span,
    invocation_kind: MethodInvocationKind,
    targets: &mut Vec<InvocationTarget<'ctx>>,
) -> Result<bool, AnalysisError>
where
    A: Arena,
{
    targets.reserve(unresolved_methods.len());
    let mut has_invalid_target = false;
    for unresolved in unresolved_methods {
        let Some(class_like_metadata) = context.codebase.get_class_like_by_name(unresolved.classname) else {
            report_non_existent_method(
                context,
                unresolved.target_span,
                unresolved.selector_span,
                unresolved.classname,
                unresolved.method_name,
            );

            has_invalid_target = true;
            continue;
        };

        let identifier = FunctionLikeIdentifier::Method(
            class_like_metadata.original_name,
            unresolved.method_name.to_ascii_lowercase(),
        );
        let target = InvocationTarget::ExternalMethod {
            identifier,
            effective_signature: None,
            method_context: MethodTargetContext {
                invocation_kind,
                declaring_method_id: None,
                class_like_metadata,
                class_type: unresolved.class_type,
                declaring_object_type: None,
            },
            span,
        };

        let mut invocation = Invocation::new(target, arguments, span);
        if apply_callable_signature(context, artifacts, &identifier, &mut invocation) {
            targets.push(invocation.target);
        } else if !class_like_metadata.has_incomplete_hierarchy() {
            report_non_existent_method(
                context,
                unresolved.target_span,
                unresolved.selector_span,
                unresolved.classname,
                unresolved.method_name,
            );

            has_invalid_target = true;
        }
    }

    Ok(has_invalid_target)
}

/// Gives return-type providers the first opportunity to describe an
/// undocumented magic call, then falls back to the magic method's declaration.
#[allow(clippy::expect_used)]
pub(super) fn analyze_undocumented_method_return_type<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    undocumented_methods: Vec<UndocumentedMethod>,
    argument_list: &ArgumentList<'arena>,
    span: Span,
    invocation_kind: MethodInvocationKind,
    analyze_arguments: bool,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let mut arguments_analyzed = !analyze_arguments;
    let mut resulting_type: Option<TUnion> = None;
    for undocumented_method in undocumented_methods {
        let magic_call_method = undocumented_method.magic_method;
        let class_like_metadata = context
            .codebase
            .get_class_like_by_name(magic_call_method.classname)
            .expect("class-like metadata should exist for resolved magic call method");

        let method_metadata = context
            .codebase
            .get_method_by_id(&magic_call_method.method_identifier)
            .expect("method metadata should exist for resolved magic call method");

        let requested_identifier = FunctionLikeIdentifier::Method(
            undocumented_method.classname,
            undocumented_method.method_name.to_ascii_lowercase(),
        );
        let target = InvocationTarget::FunctionLike {
            identifier: FunctionLikeIdentifier::Method(
                magic_call_method.method_identifier.get_class_name(),
                magic_call_method.method_identifier.get_method_name(),
            ),
            metadata: method_metadata,
            inferred_return_type: None,
            effective_signature: None,
            method_context: Some(MethodTargetContext {
                invocation_kind,
                declaring_method_id: Some(magic_call_method.method_identifier),
                class_like_metadata,
                class_type: magic_call_method.static_class_type,
                declaring_object_type: magic_call_method.declaring_object,
            }),
            span,
        };

        let mut invocation = Invocation::new(target, InvocationArgumentsSource::ArgumentList(argument_list), span);
        let signature_handled = context.external_analysis_session.is_some()
            && context.plugin_registry.may_have_callable_signature_provider(&requested_identifier)
            && apply_callable_signature(context, artifacts, &requested_identifier, &mut invocation);

        let mut invocation_template_result = magic_call_method.template_result;
        let mut parameter_types = WordMap::default();
        if signature_handled && analyze_arguments {
            analyze_invocation(
                context,
                block_context,
                artifacts,
                &mut invocation,
                None,
                None,
                &mut invocation_template_result,
                &mut parameter_types,
            )?;

            arguments_analyzed = true;
        } else if !arguments_analyzed {
            argument_list.analyze(context, block_context, artifacts)?;
            arguments_analyzed = true;
        }

        let return_type = match fetch_function_like_provider_return_type(
            context,
            block_context,
            artifacts,
            &requested_identifier,
            &invocation,
        ) {
            Some(return_type) => return_type,
            None => {
                if !signature_handled {
                    report_non_documented_method(
                        context,
                        undocumented_method.target_span,
                        undocumented_method.selector_span,
                        undocumented_method.classname,
                        undocumented_method.method_name,
                    );
                }

                fetch_declared_invocation_return_type(
                    context,
                    &invocation,
                    &invocation_template_result,
                    &parameter_types,
                )
            }
        };

        resulting_type = Some(add_optional_union_type(return_type, resulting_type.as_ref(), context.codebase));
    }

    let mut resulting_type = resulting_type.unwrap_or_else(get_mixed);
    if let Some(existing_type) = artifacts.get_expression_type(&span) {
        resulting_type = add_optional_union_type(resulting_type, Some(existing_type), context.codebase);
    }

    artifacts.set_expression_type(&span, resulting_type);

    Ok(())
}

/// Checks if an expression ultimately derives from `$this` through a chain of method calls
/// where each method returns `self`/`static`/the same class type.
///
/// This enables tracking method calls in chains like `$this->foo()->bar()->baz()`
/// where `foo()` and `bar()` return `self` or `static`.
fn is_this_or_self_returning_chain<'ctx, 'arena, A>(
    expr: &Expression<'arena>,
    context: &Context<'ctx, 'arena, A>,
    block_context: &BlockContext<'ctx>,
) -> bool
where
    A: Arena,
{
    match expr {
        Expression::Variable(Variable::Direct(var)) if var.name == b"$this" => true,
        Expression::Call(Call::Method(method_call)) => {
            if !is_this_or_self_returning_chain(method_call.object, context, block_context) {
                return false;
            }

            let ClassLikeMemberSelector::Identifier(method_ident) = &method_call.method else {
                return false;
            };

            let Some(class_like) = block_context.scope.get_class_like() else {
                return false;
            };

            let method_name = mago_word::ascii_lowercase_word(method_ident.value);
            method_returns_self_or_static(context, class_like.name, method_name)
        }
        Expression::Call(Call::NullSafeMethod(method_call)) => {
            if !is_this_or_self_returning_chain(method_call.object, context, block_context) {
                return false;
            }

            let ClassLikeMemberSelector::Identifier(method_ident) = &method_call.method else {
                return false;
            };

            let Some(class_like) = block_context.scope.get_class_like() else {
                return false;
            };

            let method_name = mago_word::ascii_lowercase_word(method_ident.value);
            method_returns_self_or_static(context, class_like.name, method_name)
        }
        Expression::Parenthesized(paren) => is_this_or_self_returning_chain(paren.expression, context, block_context),
        _ => false,
    }
}

/// Checks if a method returns `self`, `static`, or the same class type.
fn method_returns_self_or_static<A>(context: &Context<'_, '_, A>, class_name: Word, method_name: Word) -> bool
where
    A: Arena,
{
    let method_id = MethodIdentifier::new(class_name, method_name);
    let Some(method_meta) = context.codebase.get_method_by_id(&method_id) else {
        return false;
    };

    if let Some(return_type_meta) = &method_meta.return_type_declaration_metadata {
        for atomic in return_type_meta.type_union.types.iter() {
            match atomic {
                TAtomic::Object(TObject::Named(named_obj)) if named_obj.is_static => return true,
                TAtomic::Object(TObject::Named(named_obj))
                    if named_obj.name.as_bytes().eq_ignore_ascii_case(class_name.as_bytes()) =>
                {
                    return true;
                }
                _ => {}
            }
        }
    }

    false
}

/// The receiver of the nearest `?->` in a call or property chain; PHP skips the rest of the chain when it is null.
fn nullsafe_receiver<'ast, 'arena>(mut expression: &'ast Expression<'arena>) -> Option<&'ast Expression<'arena>> {
    loop {
        expression = match expression {
            Expression::Call(Call::NullSafeMethod(call)) => return Some(call.object),
            Expression::Access(Access::NullSafeProperty(access)) => return Some(access.object),
            Expression::Call(Call::Method(call)) => call.object,
            Expression::Access(Access::Property(access)) => access.object,
            _ => return None,
        };
    }
}

fn nullsafe_chain_may_short_circuit(mut expression: &Expression<'_>, artifacts: &AnalysisArtifacts) -> bool {
    loop {
        expression = match expression.unparenthesized() {
            Expression::Access(Access::NullSafeProperty(NullSafePropertyAccess { object, .. }))
            | Expression::Call(Call::NullSafeMethod(NullSafeMethodCall { object, .. })) => {
                if artifacts.get_expression_type(object).is_some_and(TUnion::can_be_null) {
                    return true;
                }

                object
            }
            Expression::Access(Access::Property(access)) => access.object,
            Expression::Call(Call::Method(call)) => call.object,
            _ => return false,
        };
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = deep_method_call_chain_does_not_overflow_the_stack,
        code = format!(
            "<?php\n\nfinal class Fluent\n{{\n    public function next(): static\n    {{\n        return $this;\n    }}\n}}\n\n$fluent = new Fluent();\n$fluent{};\n",
            "->next()".repeat(3000),
        )
        .leak(),
    }

    test_analysis! {
        name = nullsafe_method_call_on_null,
        code = indoc! {r#"
            <?php

            declare(strict_types=1);

            interface WriteInterface
            {
                /**
                 * @param non-empty-string $data
                 */
                public function write(string $data): void;
            }

            function get_writer(): null|WriteInterface
            {
                return null;
            }

            function write_line(string $message): void
            {
                $message = $message . "\n";

                get_writer()?->write($message);
            }
        "#}
    }

    test_analysis! {
        name = possible_method_call_on_null,
        code = indoc! {r#"
            <?php

            declare(strict_types=1);

            interface WriteInterface
            {
                /**
                 * @param non-empty-string $data
                 */
                public function write(string $data): void;
            }

            function get_writer(): null|WriteInterface
            {
                return null;
            }

            function write_line(string $message): void
            {
                $message = $message . "\n";

                get_writer()->write($message);
            }
        "#},
        issues = [
            IssueCode::PossibleMethodAccessOnNull
        ]
    }

    test_analysis! {
        name = method_call_on_mixed,
        code = indoc! {r#"
            <?php

            declare(strict_types=1);

            function get_mixed(): mixed
            {
                return "Hello, World!";
            }

            function call_method_on_mixed(): void
            {
                $mixed = get_mixed();
                $mixed->someMethod();
            }
        "#},
        issues = [
            IssueCode::MixedAssignment,
            IssueCode::MixedMethodAccess
        ]
    }

    test_analysis! {
        name = method_call_on_undefined_variable,
        code = indoc! {"
            <?php

            declare(strict_types=1);

            function method_call_on_undefined_variable(): void
            {
                $mixed->someMethod();
            }
        "},
        issues = [
            IssueCode::UndefinedVariable,
            IssueCode::MixedMethodAccess
        ]
    }

    test_analysis! {
        name = method_call_on_non_object,
        code = indoc! {"
            <?php

            declare(strict_types=1);

            function call_method_on_non_object(): void
            {
                $non_object = 42;
                $non_object->someMethod();
            }
        "},
        issues = [
            IssueCode::InvalidMethodAccess
        ]
    }

    test_analysis! {
        name = method_call_on_generic_parameter,
        code = indoc! {"
            <?php

            class A
            {
                public function getString(): string
                {
                    return 'Hello, world!';
                }
            }

            class B
            {
                public function getString(): string
                {
                    return 'Hello, world!';
                }
            }

            /**
             * @template T of A|B
             *
             * @param T $object
             */
            function foo(A|B $object): string
            {
                return $object->getString();
            }
        "},
    }

    test_analysis! {
        name = ambiguous_object_method_call,
        code = indoc! {"
            <?php

            declare(strict_types=1);

            function call_ambiguous_method(object $obj): void
            {
                $obj->someMethod();
            }
        "},
        issues = [
            IssueCode::AmbiguousObjectMethodAccess
        ]
    }

    test_analysis! {
        name = template_resolution,
        code = indoc! {"
            <?php

            /**
             * @template-covariant T
             */
            interface TypeInterface
            {
                /**
                 * @param mixed $value
                 * @return T
                 */
                public function assert(mixed $value): mixed;
            }

            /**
             * @param TypeInterface<non-empty-string> $type
             *
             * @return string
             */
            function to_string(mixed $value, TypeInterface $type): string
            {
                return $type->assert($value);
            }
        "},
    }

    test_analysis! {
        name = intersection_read_write_calls,
        code = indoc! {"
            <?php

            interface ReadHandle {
                public function read(): string;
            }

            interface WriteHandle {
                public function write(string $data): void;
            }

            /**
             * @template T as array-key
             * @param iterable<T, ReadHandle&WriteHandle> $handles
             * @return array<T, string>
             */
            function task(iterable $handles): array {
                $result = [];
                foreach ($handles as $index => $handle) {
                    $data = $handle->read();
                    $handle->write($data);

                    $result[$index] = $data;
                }
                return $result;
            }
        "},
    }

    test_analysis! {
        name = intersection_template_resolution,
        code = indoc! {"
            <?php

            interface MockObject
            {
            }

            abstract class TestCase
            {
                /**
                 * @template T of object
                 *
                 * @param class-string<T> $className
                 *
                 * @return MockObject&T
                 */
                protected function createMock(string $className): MockObject
                {
                    exit('Not implemented');
                }

                /**
                 * @template T of object
                 *
                 * @param class-string<T> $className
                 *
                 * @return T&MockObject
                 */
                protected function createMockTwo(string $className): MockObject
                {
                    exit('Not implemented');
                }
            }

            interface ServiceInterface
            {
            }

            class MyTestCase extends TestCase
            {
                private null|(MockObject&ServiceInterface) $service = null;

                public function setup(): void
                {
                    $this->service = $this->createMock(ServiceInterface::class);
                    $this->service = $this->createMockTwo(ServiceInterface::class);
                }
            }
        "},
        issues = [
            IssueCode::WriteOnlyProperty,
        ]
    }

    test_analysis! {
        name = trait_method_access,
        code = indoc! {r#"
            <?php

            trait A {
                private function x(): void {
                    echo "hello 1";
                }

                protected function y(): void {
                    echo "hello 2";
                }
            }

            class B {
                use A;

                public function c(): void {
                    $this->x();
                    $this->y();
                }
            }

            new B()->c();
        "#},
    }

    test_analysis! {
        name = calling_method_on_parent_class,
        code = indoc! {"
            <?php

            /**
             * @template TKey of array-key
             * @template-covariant T
             */
            interface ReadableCollection
            {
                /**
                 * @return list<T>
                 */
                public function getValues(): array;
            }

            /**
             * @template TKey of array-key
             * @template T
             *
             * @template-extends ReadableCollection<TKey, T>
             */
            interface Collection extends ReadableCollection
            {
            }

            class Filing
            {
            }

            class Storage
            {
                /**
                 * @var Collection<string, Filing>
                 */
                private $filings;

                /**
                 * @param Collection<string, Filing> $filings
                 */
                public function __construct(Collection $filings)
                {
                    $this->filings = $filings;
                }

                /**
                 * @return list<Filing>
                 */
                public function getFilings(): array
                {
                    return $this->filings->getValues();
                }
            }
        "},
        issues = [
            // ReadableCollection: TKey not used in interface body
            IssueCode::UnusedTemplateParameter,
        ]
    }

    test_analysis! {
        name = where_constraints,
        code = indoc! {"
            <?php

            interface Stringable
            {
                public function __toString(): string;
            }

            function take_string(string $s): void
            {
                take_string($s);
            }

            function take_int(int $i): void
            {
                take_int($i);
            }

            function take_array(array $arr): void
            {
                take_array($arr);
            }

            /** @param scalar|Stringable $value */
            function take_scalar_or_stringable(mixed $value): void
            {
                take_scalar_or_stringable($value);
            }

            final class Message implements Stringable
            {
                public function __construct(
                    private string $message,
                ) {}

                public function __toString(): string
                {
                    return $this->message;
                }
            }

            /**
             * @template-covariant T
             */
            final class Box
            {
                /**
                 * @param T $value
                 */
                public function __construct(
                    public mixed $value,
                ) {}

                /**
                 * @where T is string|int|float|Stringable
                 */
                public function toString(): string
                {
                    take_scalar_or_stringable($this->value);

                    return (string) $this->value;
                }

                /**
                 * @template Y
                 * @template Z
                 *
                 * @where T is list{Y, Z}
                 *
                 * @return list{Box<Y>, Box<Z>}
                 */
                public function unzip(): array
                {
                    take_array($this->value);

                    [$first, $second] = $this->value;

                    return [
                        new Box($first),
                        new Box($second),
                    ];
                }
            }

            $a = new Box('Hello, World!');
            take_string($a->toString()); // OK

            $b = new Box(42);
            take_string($b->toString()); // OK

            $c = new Box(3.14);
            take_string($c->toString()); // OK

            $d = new Box(new Message('This is a message.'));
            take_string($d->toString()); // OK

            $f = new Box(['foo', 123]);
            [$g, $h] = $f->unzip(); // OK

            take_string($g->value); // OK
            take_int($h->value); // OK
        "},
    }

    test_analysis! {
        name = where_constraints_violation,
        code = indoc! {"
            <?php

            /**
             * @template-covariant T
             */
            final class Box
            {
                /**
                 * @param T $value
                 */
                public function __construct(
                    public mixed $value,
                ) {}

                /**
                 * @where T is string|int|float
                 */
                public function toString(): string
                {
                    return (string) $this->value;
                }
            }

            $a = new Box(['foo', 123]);
            $a->toString(); // violation of @where constraint
        "},
        issues = [
            IssueCode::WhereConstraintViolation
        ]
    }
}
