use mago_allocator::Arena;
use std::sync::Arc;

use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::misc::VariableIdentifier;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::callable::TCallableConstraint;
use mago_codex::ttype::atomic::callable::TCallableSignature;
use mago_codex::ttype::atomic::callable::parameter::TCallableParameter;
use mago_codex::ttype::get_mixed_closure;
use mago_codex::ttype::get_never;
use mago_codex::ttype::shared::MIXED_CLOSURE_ATOMIC;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::Span;
use mago_syntax::cst::PartialApplication;
use mago_syntax::cst::PartialArgument;
use mago_syntax::cst::PartialArgumentList;
use mago_word::WordMap;
use mago_word::concat_word;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::call::method_call::prepare_unresolved_method_targets;
use crate::invocation::Invocation;
use crate::invocation::InvocationArgumentsSource;
use crate::invocation::InvocationTargetParameter;
use crate::invocation::MethodInvocationKind;
use crate::invocation::post_process::display_callable_name;
use crate::invocation::resolve_invocation_type;
use crate::invocation::return_type_fetcher::read_void_template_as_null;
use crate::resolver::method::MethodResolutionResult;

pub mod function_partial_application;
pub mod method_partial_application;
pub mod static_method_partial_application;

/// Gives external callable-signature providers an opportunity to establish the
/// methods of a partial application that weren't found, and reports the rest
/// as non-existent.
///
/// Returns true when a provider established at least one of them.
fn establish_unresolved_methods<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    artifacts: &AnalysisArtifacts,
    method_resolution: &mut MethodResolutionResult,
    argument_list: &PartialArgumentList<'arena>,
    span: Span,
    invocation_kind: MethodInvocationKind,
) -> Result<bool, AnalysisError>
where
    A: Arena,
{
    if method_resolution.unresolved_methods.is_empty() {
        return Ok(false);
    }

    let mut targets = Vec::new();
    method_resolution.has_invalid_target |= prepare_unresolved_method_targets(
        context,
        artifacts,
        std::mem::take(&mut method_resolution.unresolved_methods),
        InvocationArgumentsSource::PartialArgumentList(argument_list),
        span,
        invocation_kind,
        &mut targets,
    )?;

    Ok(!targets.is_empty())
}

/// Combines the closures created for the resolved methods of a partial application.
///
/// A method established by an external provider adds a closure without a known
/// signature. Without any closure, the result is `never` when a target was invalid.
fn combine_partial_application_closures(
    mut closure_types: Vec<TAtomic>,
    has_external_target: bool,
    has_invalid_target: bool,
) -> TUnion {
    if has_external_target {
        closure_types.push(MIXED_CLOSURE_ATOMIC.clone());
    }

    if !closure_types.is_empty() {
        TUnion::from_vec(closure_types)
    } else if has_invalid_target {
        get_never()
    } else {
        get_mixed_closure()
    }
}

fn create_closure_from_first_class_callable<A>(
    context: &Context<'_, '_, A>,
    mut signature: TCallableSignature,
    template_result: &TemplateResult,
) -> TAtomic
where
    A: Arena,
{
    for parameter in signature.get_parameters_mut() {
        *parameter = rewrite_parameter_types(parameter.clone(), |ty| {
            inferred_type_replacer::replace(&ty, template_result, context.codebase)
        });
    }

    if let Some(return_type) = signature.get_return_type_mut() {
        let declared_return_type = return_type.clone();
        *return_type = inferred_type_replacer::replace(return_type, template_result, context.codebase);
        read_void_template_as_null(&declared_return_type, return_type);
    }

    for constraint in Arc::make_mut(&mut signature.constraints).iter_mut() {
        constraint.input_type =
            Arc::new(inferred_type_replacer::replace(&constraint.input_type, template_result, context.codebase));
        constraint.parameter_type =
            Arc::new(inferred_type_replacer::replace(&constraint.parameter_type, template_result, context.codebase));
    }

    signature.is_closure = true;

    TAtomic::Callable(TCallable::Signature(signature))
}

fn rewrite_parameter_types(
    parameter: TCallableParameter,
    mut rewrite: impl FnMut(TUnion) -> TUnion,
) -> TCallableParameter {
    let input = parameter.get_type_signature().map(|ty| Arc::new(rewrite(ty.clone())));
    let output = parameter.get_out_type().map(|ty| Arc::new(rewrite(ty.clone())));
    let closure_this = parameter.get_closure_this_type().map(|ty| Arc::new(rewrite(ty.clone())));
    parameter.with_type_signature(input).with_out_type(output).with_closure_this_type(closure_this)
}

impl<'ast, 'arena> Analyzable<'ast, 'arena> for PartialApplication<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        match self {
            PartialApplication::Function(function_partial_application) => {
                function_partial_application.analyze(context, block_context, artifacts)
            }
            PartialApplication::Method(method_partial_application) => {
                method_partial_application.analyze(context, block_context, artifacts)
            }
            PartialApplication::StaticMethod(static_method_partial_application) => {
                static_method_partial_application.analyze(context, block_context, artifacts)
            }
        }
    }
}

/// Finds the index of a parameter by name in the parameter list.
///
/// This is used for named placeholders in partial function application to resolve
/// the actual parameter position when named arguments can reorder parameters.
fn find_parameter_index_by_name(
    parameters: &[InvocationTargetParameter<'_>],
    argument_name: mago_word::Word,
) -> Option<usize> {
    let argument_variable_name = concat_word!("$", argument_name);
    parameters
        .iter()
        .position(|parameter| parameter.get_name().is_some_and(|param_name| argument_variable_name == param_name.0))
}

/// Creates a closure type for partial function application by filtering parameters
/// based on placeholders in the argument list and applying template substitutions.
///
/// This function examines the partial argument list and the callable's signature to build
/// a new closure signature that only includes parameters corresponding to placeholders.
/// It also applies any template type substitutions from the template result.
///
/// For named placeholders (e.g., `foo(i: ?, s: ?)`), this function correctly resolves
/// parameter names to their actual positions in the signature, ensuring proper type
/// mapping when named arguments reorder parameters.
///
/// # Parameters
///
/// - `callable_signature`: The resolved signature of the function being partially applied
/// - `argument_list`: The partial argument list containing placeholders and bound arguments
/// - `original_parameters`: The original parameters with names from the function metadata
/// - `template_result`: Template inference results containing concrete types for template parameters
/// - `codebase`: The codebase for looking up type information during substitution
///
/// # Returns
///
/// A `TAtomic::Callable` containing the new closure signature with only placeholder parameters
/// and all template types replaced with their inferred concrete types
fn create_closure_from_partial_application<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    callable_signature: &TCallableSignature,
    argument_list: &PartialArgumentList<'_>,
    original_parameters: &[InvocationTargetParameter<'_>],
    template_result: &TemplateResult,
    parameter_types: &WordMap<TUnion>,
) -> TAtomic
where
    A: Arena,
{
    let parameters = callable_signature.get_parameters();
    let arguments = &argument_list.arguments;

    let mut parameter_offset = 0;
    let mut new_parameters = Vec::new();
    let resolve_parameter = |parameter: TCallableParameter| {
        rewrite_parameter_types(parameter, |ty| {
            resolve_invocation_type(context, invocation, template_result, parameter_types, ty)
        })
    };

    for argument in arguments {
        match argument {
            PartialArgument::Placeholder(_) => {
                if let Some(param) = parameters.get(parameter_offset) {
                    new_parameters.push(resolve_parameter(param.clone()));
                    parameter_offset += 1;
                }
            }
            PartialArgument::NamedPlaceholder(named_placeholder) => {
                let param_name = word(named_placeholder.name.value);
                let param_index = find_parameter_index_by_name(original_parameters, param_name);

                if let Some(index) = param_index
                    && let Some(param) = parameters.get(index)
                {
                    new_parameters.push(resolve_parameter(param.clone()));
                }

                parameter_offset += 1;
            }
            PartialArgument::VariadicPlaceholder(_) => {
                if let Some(last_param) = parameters.get(parameter_offset) {
                    let new_param = if last_param.is_variadic() {
                        last_param.clone()
                    } else {
                        TCallableParameter::new(
                            last_param.get_type_signature().map(|t| Arc::new(t.clone())),
                            false,
                            true,
                            false,
                        )
                        .with_name(last_param.get_name().copied())
                        .with_out_type(last_param.get_out_type().map(|ty| Arc::new(ty.clone())))
                        .with_closure_this_type(last_param.get_closure_this_type().map(|ty| Arc::new(ty.clone())))
                    };
                    new_parameters.push(resolve_parameter(new_param));
                }

                break;
            }
            PartialArgument::Positional(_) | PartialArgument::Named(_) => {
                parameter_offset += 1;
            }
        }
    }

    let return_type = callable_signature.return_type.as_ref().map(|return_type| {
        Arc::new(resolve_invocation_type(
            context,
            invocation,
            template_result,
            parameter_types,
            (**return_type).clone(),
        ))
    });

    let placeholder_names: Vec<_> =
        new_parameters.iter().filter_map(|parameter| parameter.get_name().map(|name| name.0)).collect();
    let mut constraints: Vec<_> = callable_signature
        .constraints
        .iter()
        .filter_map(|constraint| {
            let names: Vec<_> =
                constraint.parameter_names.iter().copied().filter(|name| placeholder_names.contains(&name.0)).collect();
            if names.is_empty() {
                return None;
            }

            Some(TCallableConstraint::new(
                names,
                Arc::new(resolve_invocation_type(
                    context,
                    invocation,
                    template_result,
                    parameter_types,
                    (*constraint.input_type).clone(),
                )),
                Arc::new(resolve_invocation_type(
                    context,
                    invocation,
                    template_result,
                    parameter_types,
                    (*constraint.parameter_type).clone(),
                )),
            ))
        })
        .collect();

    for (index, original_parameter) in original_parameters.iter().enumerate() {
        let Some(parameter_name) = original_parameter.get_name() else {
            continue;
        };
        if placeholder_names.contains(&parameter_name.0) {
            continue;
        }

        let Some(input_type) = parameter_types.get(&parameter_name.0) else {
            continue;
        };
        let Some(parameter_type) = parameters.get(index).and_then(TCallableParameter::get_type_signature) else {
            continue;
        };

        let parameter_type =
            resolve_invocation_type(context, invocation, template_result, parameter_types, parameter_type.clone());
        let mut dependent_names: Vec<VariableIdentifier> = Vec::new();
        for node in parameter_type.get_all_child_nodes() {
            let mago_codex::ttype::TypeRef::Atomic(TAtomic::Variable(variable)) = node else {
                continue;
            };
            let variable = VariableIdentifier(*variable);
            if placeholder_names.contains(&variable.0) && !dependent_names.contains(&variable) {
                dependent_names.push(variable);
            }
        }

        if !dependent_names.is_empty() {
            constraints.push(TCallableConstraint::new(
                dependent_names,
                Arc::new(input_type.clone()),
                Arc::new(parameter_type),
            ));
        }
    }

    let new_signature = TCallableSignature::new(callable_signature.is_pure(), true)
        .with_pure_body(callable_signature.has_pure_body)
        .with_parameters(new_parameters)
        .with_return_type(return_type)
        .with_partial_source(callable_signature.invocation_target())
        .with_constraints(constraints);

    TAtomic::Callable(TCallable::Signature(new_signature))
}

pub(super) fn report_deprecated_first_class_callable<A>(
    context: &mut Context<'_, '_, A>,
    block_context: &BlockContext<'_>,
    callable_type: &TUnion,
    span: Span,
) where
    A: Arena,
{
    if block_context.is_enclosing_scope_deprecated() {
        return;
    }

    let deprecated = callable_type.types.iter().find_map(|atomic| {
        let identifier = match atomic {
            TAtomic::Callable(TCallable::Signature(signature)) => signature.source?,
            TAtomic::Callable(TCallable::Alias(identifier)) => *identifier,
            _ => return None,
        };

        context
            .codebase
            .get_function_like(&identifier)
            .filter(|metadata| metadata.flags.is_deprecated())
            .map(|metadata| (identifier, metadata.original_name))
    });

    let Some((identifier, original_name)) = deprecated else {
        return;
    };

    let (code, kind) = match identifier {
        FunctionLikeIdentifier::Function(_) => (IssueCode::DeprecatedFunction, "function"),
        FunctionLikeIdentifier::Method(_, _) => (IssueCode::DeprecatedMethod, "method"),
        FunctionLikeIdentifier::Closure(_) => (IssueCode::DeprecatedClosure, "closure"),
    };
    let name = display_callable_name(context, &identifier, original_name);

    context.collector.report_with_code(
        code,
        Issue::warning(format!("Reference to deprecated {kind}: {name}."))
            .with_annotation(Annotation::primary(span).with_message(format!("This {kind} is deprecated")))
            .with_note(format!("The {kind} {name} is marked as deprecated and may be removed or its behavior changed in future versions."))
            .with_help(format!("Consult the documentation for {name} for alternatives or migration instructions.")),
    );
}
