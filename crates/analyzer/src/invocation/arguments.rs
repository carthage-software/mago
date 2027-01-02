use std::borrow::Cow;
use std::collections::hash_map::Entry;
use std::rc::Rc;

use foldhash::HashMap;

use mago_allocator::Arena;
use mago_bytes::BytesDisplay;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::ttype::TType;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::callable::TCallableSignature;
use mago_codex::ttype::atomic::callable::parameter::TCallableParameter;
use mago_codex::ttype::cast::cast_atomic_to_callable;
use mago_codex::ttype::cast::get_instance_method_named_by_class;
use mago_codex::ttype::cast::split_array_callables;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator::can_expression_types_be_identical;
use mago_codex::ttype::comparator::union_comparator::is_contained_by;
use mago_codex::ttype::expander::get_signature_of_function_like_identifier;
use mago_codex::ttype::get_iterable_value_parameter;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_null;
use mago_codex::ttype::union::TUnion;
use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Literal;
use mago_syntax::cst::LiteralInteger;
use mago_syntax::cst::LiteralString;
use mago_syntax::cst::Variable;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::invocation::InvocationTarget;
use crate::utils::docblock::docblock_variant;
use crate::utils::expected_type::infer_for_expected_type;
use crate::utils::get_type_diff;
use crate::utils::names::display_class_like_name;
use crate::utils::names::display_method_name;

/// Checks if an argument can be passed by reference.
pub(super) fn is_argument_referenceable(argument_expression: &Expression, argument_type: &TUnion) -> bool {
    argument_expression.is_referenceable(false)
        || matches!(argument_expression, Expression::ArrayAppend(append) if append.array.is_referenceable(false))
        || (argument_expression.is_referenceable(true) && argument_type.by_reference())
}

pub(super) fn is_argument_mutated_by_reference(
    invocation_target: &InvocationTarget<'_>,
    argument_offset: usize,
    argument_type: &TUnion,
    declared_by_reference: bool,
) -> bool {
    if declared_by_reference && argument_offset > 0 && is_array_multisort(invocation_target) {
        return !argument_type.is_int();
    }

    declared_by_reference && (argument_type.has_mixed() || !moves_only_the_array_pointer(invocation_target))
}

/// `end()`, `reset()`, `next()` and `prev()` take the array by reference only to move its internal pointer, so a
/// known array keeps its type; a `mixed` one still learns it is an array or an object.
fn moves_only_the_array_pointer(invocation_target: &InvocationTarget<'_>) -> bool {
    matches!(
        invocation_target.get_function_like_identifier(),
        Some(FunctionLikeIdentifier::Function(name))
            if [b"end".as_slice(), b"reset", b"next", b"prev"].iter().any(|function| name.as_bytes().eq_ignore_ascii_case(function))
    )
}

fn requires_referenceable_argument(invocation_target: &InvocationTarget<'_>, declared_by_reference: bool) -> bool {
    declared_by_reference && !is_array_multisort(invocation_target)
}

pub(super) fn is_array_multisort(invocation_target: &InvocationTarget<'_>) -> bool {
    matches!(
        invocation_target.get_function_like_identifier(),
        Some(FunctionLikeIdentifier::Function(name)) if name.as_bytes().eq_ignore_ascii_case(b"array_multisort")
    )
}

fn is_empty_container_construction(expression: &Expression) -> bool {
    if let Expression::Instantiation(instantiation) = expression
        && let Some(argument_list) = &instantiation.argument_list
        && argument_list.arguments.len() == 1
        && let Some(first_arg) = argument_list.arguments.iter().next()
    {
        let argument_value = first_arg.value();

        match argument_value {
            Expression::Array(array_expr) => array_expr.elements.is_empty(),
            Expression::LegacyArray(array_expr) => array_expr.elements.is_empty(),
            _ => false,
        }
    } else {
        false
    }
}

/// Whether a shape may lack the item `key`: it is optional, or the shape is closed and does not have it.
fn item_may_be_missing(atomic: &TAtomic, key: &ArrayKey) -> bool {
    match atomic {
        TAtomic::Array(TArray::Keyed(keyed)) => match keyed.known_items.as_ref().and_then(|items| items.get(key)) {
            Some((optional, _)) => *optional,
            None => keyed.parameters.is_none(),
        },
        TAtomic::Array(TArray::List(list)) => {
            let ArrayKey::Integer(index) = key else {
                return true;
            };

            match usize::try_from(*index).ok().and_then(|index| list.known_elements.as_ref()?.get(&index)) {
                Some((optional, _)) => *optional,
                None => list.element_type.is_never(),
            }
        }
        _ => false,
    }
}

/// Analyzes an argument expression and stores its inferred type.
pub fn analyze_and_store_argument_type<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    invocation_target: &InvocationTarget<'ctx>,
    argument_expression: &Expression<'arena>,
    argument_offset: usize,
    analyzed_argument_types: &mut [Option<(Rc<TUnion>, Span)>],
    referenced_parameter: bool,
    closure_parameter_type: Option<&TUnion>,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    if argument_offset != usize::MAX && analyzed_argument_types[argument_offset].is_some() {
        return Ok(());
    }

    let is_pipe_input = block_context.is_pipe_input(argument_expression.span());
    let requires_reference = requires_referenceable_argument(invocation_target, referenced_parameter);

    // An unpacked argument that is not a variable is a temporary array: PHP binds its elements by reference.
    let referenced_parameter = !is_pipe_input
        && referenced_parameter
        && (argument_offset != usize::MAX || argument_expression.is_referenceable(false));

    let mut branch_closures = Vec::new();
    if !matches!(argument_expression.unparenthesized(), Expression::Closure(_) | Expression::ArrowFunction(_)) {
        for_each_closure_in_branches(argument_expression, &mut |span| branch_closures.push(span));
    }

    let mut element_closures = Vec::new();
    if let Some(expected_type) = closure_parameter_type {
        register_element_closure_hints(context, artifacts, argument_expression, expected_type, &mut element_closures);
    }

    let (inferred_parameter_types, inferred_return_type) =
        match closure_parameter_type.map(|closure_type| closure_signature_hints(context, closure_type)) {
            Some(hints) if !branch_closures.is_empty() => {
                for span in &branch_closures {
                    artifacts.closure_signature_hints.insert(*span, hints.clone());
                }

                (None, None)
            }
            Some((parameter_types, return_type)) => (Some(parameter_types), return_type),
            None => (None, None),
        };

    let inferred_parameter_types = std::mem::replace(&mut artifacts.inferred_parameter_types, inferred_parameter_types);
    let inferred_return_type = std::mem::replace(&mut artifacts.inferred_return_type, inferred_return_type);

    let was_inside_general_use = block_context.flags.inside_general_use();
    let was_inside_call = block_context.flags.inside_call();
    let was_inside_variable_reference = block_context.flags.inside_variable_reference();
    let was_inside_isset = block_context.flags.inside_isset();
    let was_inside_unset = block_context.flags.inside_unset();

    block_context.flags.set_inside_general_use(true);
    block_context.flags.set_inside_call(true);
    block_context.flags.set_inside_variable_reference(referenced_parameter);
    block_context.flags.set_inside_isset(false);
    block_context.flags.set_inside_unset(false);

    match argument_expression {
        Expression::ArrayAppend(append) if referenced_parameter => {
            append.array.analyze(context, block_context, artifacts)?;
            artifacts.set_expression_type(argument_expression, get_null());
        }
        Expression::ArrayAccess(_) if referenced_parameter => {
            let was_inside_reference = block_context.flags.inside_reference();
            block_context.flags.set_inside_reference(true);
            argument_expression.analyze(context, block_context, artifacts)?;
            block_context.flags.set_inside_reference(was_inside_reference);

            // Binding a reference to a missing item creates it as `null`.
            if let Expression::ArrayAccess(access) = argument_expression
                && let Some(key) = artifacts.get_expression_type(access.index).and_then(TUnion::get_single_array_key)
                && artifacts
                    .get_expression_type(access.array)
                    .is_some_and(|array_type| array_type.types.iter().any(|atomic| item_may_be_missing(atomic, &key)))
                && let Some(item_type) = artifacts.get_expression_type(argument_expression)
                && !item_type.is_nullable()
            {
                let mut item_type = item_type.clone();
                item_type.set_possibly_undefined(false, None);
                item_type.types.to_mut().push(TAtomic::Null);
                artifacts.set_expression_type(argument_expression, item_type);
            }
        }
        Expression::Variable(Variable::Direct(variable)) if referenced_parameter => {
            argument_expression.analyze(context, block_context, artifacts)?;

            // Binding a reference to a variable that may not exist creates it as `null`.
            if let Some(variable_type) = artifacts.get_expression_type(argument_expression)
                && (variable_type.possibly_undefined_from_try()
                    || (variable_type.possibly_undefined()
                        && block_context.possibly_undefined_variable_ids.contains(&word(variable.name))))
                && !variable_type.is_nullable()
            {
                let mut variable_type = variable_type.clone();
                variable_type.set_possibly_undefined(false, None);
                variable_type.types.to_mut().push(TAtomic::Null);
                artifacts.set_expression_type(argument_expression, variable_type);
            }
        }
        _ if is_pipe_input && artifacts.analyzed_pipe_input == Some(argument_expression.span()) => {}
        _ => argument_expression.analyze(context, block_context, artifacts)?,
    }

    block_context.flags.set_inside_general_use(was_inside_general_use);
    block_context.flags.set_inside_call(was_inside_call);
    block_context.flags.set_inside_variable_reference(was_inside_variable_reference);
    block_context.flags.set_inside_isset(was_inside_isset);
    block_context.flags.set_inside_unset(was_inside_unset);
    artifacts.inferred_parameter_types = inferred_parameter_types;
    artifacts.inferred_return_type = inferred_return_type;
    for span in branch_closures.iter().chain(&element_closures) {
        artifacts.closure_signature_hints.remove(span);
    }

    let argument_type =
        artifacts.get_rc_expression_type(argument_expression).cloned().unwrap_or_else(|| Rc::new(get_mixed()));

    if argument_offset != usize::MAX
        && requires_reference
        && (is_pipe_input || !is_argument_referenceable(argument_expression, &argument_type))
    {
        let target_kind_str = invocation_target.guess_kind();
        let target_name_str = invocation_target.guess_name(context);
        let parameter_label = invocation_target
            .get_effective_parameter_name(argument_offset)
            .map_or_else(|| format!("#{}", argument_offset + 1), |name| format!("`{}`", BytesDisplay(name.as_bytes())));

        let (note, help) = if is_pipe_input {
            (
                "The pipe operator passes a value, never a reference, so PHP throws an `Error` here.",
                "Call the function directly with a variable instead.",
            )
        } else {
            (
                "You can only pass variables, properties, array elements, or the result of another function that itself returns a reference.",
                "To fix this, assign this value to a variable first, and then pass that variable to the function.",
            )
        };

        context.collector.report_with_code(
            IssueCode::InvalidPassByReference,
            Issue::error(format!(
                "Invalid argument for by-reference parameter {parameter_label} in call to {target_kind_str} `{target_name_str}`.",
            ))
            .with_annotation(
                Annotation::primary(argument_expression.span())
                    .with_message("This expression cannot be passed by reference."),
            )
            .with_note(note)
            .with_help(help),
        );
    }

    if argument_offset != usize::MAX {
        analyzed_argument_types[argument_offset] = Some((argument_type, argument_expression.span()));
    }

    Ok(())
}

/// Verifies an argument's type against the expected parameter type.
pub fn verify_argument_type<'arena, A>(
    context: &mut Context<'_, 'arena, A>,
    artifacts: Option<&AnalysisArtifacts>,
    input_type: &TUnion,
    parameter_type: &TUnion,
    argument_offset: usize,
    input_expression: &Expression<'arena>,
    invocation_target: &InvocationTarget<'_>,
) where
    A: Arena,
{
    let target_kind_str = invocation_target.guess_kind();
    let call_site_message = || match target_kind_str {
        "function" => Cow::Borrowed("Arguments to this function are incorrect"),
        "method" => Cow::Borrowed("Arguments to this method are incorrect"),
        "closure" => Cow::Borrowed("Arguments to this closure are incorrect"),
        "callable" => Cow::Borrowed("Arguments to this callable are incorrect"),
        _ => Cow::Owned(format!("Arguments to this {target_kind_str} are incorrect")),
    };
    let effective_parameter_name = invocation_target.get_effective_parameter_name(argument_offset);
    let argument_subject = || {
        effective_parameter_name.map_or_else(
            || format!("Argument #{}", argument_offset + 1),
            |name| format!("Argument `{}`", BytesDisplay(name.as_bytes())),
        )
    };

    if input_type.is_never() {
        let argument_subject = argument_subject();
        let target_name_str = invocation_target.guess_name(context);
        let (code, issue) = docblock_variant(
            IssueCode::NoValue,
            Issue::error(format!(
                "{argument_subject} passed to {target_kind_str} `{target_name_str}` has type `never`, meaning it cannot produce a value.",
            ))
            .with_annotation(
                Annotation::primary(input_expression.span())
                    .with_message("This argument expression results in type `never`")
            )
            .with_note(
                "The `never` type means no value can reach this point at runtime - this code path is unreachable."
            )
            .with_note(
                "This often occurs in unreachable code, due to impossible conditional logic, or if an expression always exits (e.g., `throw`, `exit()`)."
            )
            .with_help(
                "Review preceding logic to ensure this argument can receive a value, or remove if unreachable."
            ),
            input_type.from_docblock(),
        );
        context.collector.report_with_code(code, issue);

        return;
    }

    if !parameter_type.accepts_null() {
        if input_type.is_null() {
            let argument_subject = argument_subject();
            let target_name_str = invocation_target.guess_name(context);
            let parameter_type_str = parameter_type.get_id();
            let call_site = Annotation::secondary(invocation_target.span()).with_message(call_site_message());
            context.collector.report_with_code(
                IssueCode::NullArgument,
                Issue::error(format!(
                    "{argument_subject} of {target_kind_str} `{target_name_str}` is `null`, but parameter type `{parameter_type_str}` does not accept it.",
                ))
                .with_annotation(Annotation::primary(input_expression.span()).with_message("This argument is `null`"))
                .with_annotation(call_site)
                .with_help(format!(
                    "Provide a non-null value, or declare the parameter as nullable (e.g., `{parameter_type_str}|null`)."
                )),
            );

            return;
        }

        if input_type.is_nullable() && !input_type.ignore_nullable_issues() {
            let argument_subject = argument_subject();
            let target_name_str = invocation_target.guess_name(context);
            let input_type_str = input_type.get_id();
            let parameter_type_str = parameter_type.get_id();
            let call_site = Annotation::secondary(invocation_target.span()).with_message(call_site_message());
            context.collector.report_with_code(
                IssueCode::PossiblyNullArgument,
                Issue::error(format!(
                    "{argument_subject} of {target_kind_str} `{target_name_str}` is possibly `null`, but parameter type `{parameter_type_str}` does not accept it.",
                ))
                .with_annotation(
                    Annotation::primary(input_expression.span())
                        .with_message(format!("This argument of type `{input_type_str}` might be `null`")),
                )
                .with_annotation(call_site)
                .with_help("Add a `null` check before this call to ensure the value is not `null`."),
            );
        }
    }

    if !parameter_type.accepts_false() {
        if input_type.is_false() {
            let argument_subject = argument_subject();
            let target_name_str = invocation_target.guess_name(context);
            let parameter_type_str = parameter_type.get_id();
            let call_site = Annotation::secondary(invocation_target.span()).with_message(call_site_message());
            context.collector.report_with_code(
                IssueCode::FalseArgument,
                Issue::error(format!(
                    "{argument_subject} of {target_kind_str} `{target_name_str}` is `false`, but parameter type `{parameter_type_str}` does not accept it.",
                ))
                .with_annotation(Annotation::primary(input_expression.span()).with_message("This argument is `false`"))
                .with_annotation(call_site)
                .with_help(format!(
                    "Provide a different value, or update the parameter type to accept false (e.g., `{parameter_type_str}|false`)."
                )),
            );

            return;
        }

        if input_type.is_falsable() && !input_type.ignore_falsable_issues() {
            let argument_subject = argument_subject();
            let target_name_str = invocation_target.guess_name(context);
            let input_type_str = input_type.get_id();
            let parameter_type_str = parameter_type.get_id();
            let call_site = Annotation::secondary(invocation_target.span()).with_message(call_site_message());
            context.collector.report_with_code(
                IssueCode::PossiblyFalseArgument,
                Issue::error(format!(
                    "{argument_subject} of {target_kind_str} `{target_name_str}` is possibly `false`, but parameter type `{parameter_type_str}` does not accept it.",
                ))
                .with_annotation(
                    Annotation::primary(input_expression.span())
                        .with_message(format!("This argument of type `{input_type_str}` might be `false`")),
                )
                .with_annotation(call_site)
                .with_help("Add a check to ensure the value is not `false` before this call."),
            );
        }
    }

    let mut union_comparison_result = ComparisonResult::new();
    let type_match_found =
        is_contained_by(context.codebase, input_type, parameter_type, true, true, false, &mut union_comparison_result);

    if type_match_found
        || artifacts.is_some_and(|artifacts| {
            infer_for_expected_type(context, artifacts, input_expression, parameter_type).is_some()
        })
    {
        return;
    }

    if input_type.is_mixed()
        && context.collector.report_ignored(IssueCode::MixedArgument.as_str(), input_expression.span())
    {
        return;
    }

    let argument_label = effective_parameter_name.map_or_else(
        || format!("argument #{}", argument_offset + 1),
        |name| format!("`{}`", BytesDisplay(name.as_bytes())),
    );
    let target_name_str = invocation_target.guess_name(context);
    let input_type_str = input_type.get_id();
    let parameter_type_str = parameter_type.get_id();
    let call_site = Annotation::secondary(invocation_target.span()).with_message(call_site_message());

    if input_type.is_mixed() {
        context.collector.report_with_code(
            IssueCode::MixedArgument,
            Issue::error(format!(
                "Invalid argument type for {} of `{}`: expected `{}`, but found `{}`.",
                argument_label,
                target_name_str,
                parameter_type_str,
                input_type_str
            ))
            .with_annotation(
                Annotation::primary(input_expression.span()).with_message(if input_type_str.as_bytes() == b"mixed" {
                    Cow::Borrowed("Argument has type `mixed`")
                } else {
                    Cow::Owned(format!("Argument has type `{input_type_str}`"))
                }),
            )
            .with_annotation(call_site)
            .with_note(format!(
                "The type `{input_type_str}` is too general and does not match the expected type `{parameter_type_str}`."
            ))
            .with_help("Add specific type hints or assertions to the argument value."),
        );

        return;
    }

    let is_empty_container = input_type.is_empty_array() || is_empty_container_construction(input_expression);
    if union_comparison_result.type_coerced.unwrap_or(false) && !input_type.is_mixed() && !is_empty_container {
        let (issue_kind, annotation_msg, note_msg) = if union_comparison_result
            .type_coerced_from_nested_mixed
            .unwrap_or(false)
        {
            (
                IssueCode::LessSpecificNestedArgumentType,
                format!("Provided type `{input_type_str}` is too general due to nested `mixed`."),
                "The structure contains `mixed`, making it incompatible.".to_string(),
            )
        } else {
            (
                IssueCode::LessSpecificArgument,
                format!("Provided type `{input_type_str}` is too general."),
                format!(
                    "The provided type `{input_type_str}` can be assigned to `{parameter_type_str}`, but is wider (less specific)."
                ),
            )
        };

        let mut issue = Issue::error(format!(
            "Argument type mismatch for {} of `{}`: expected `{}`, but provided type `{}` is less specific.",
            argument_label, target_name_str, parameter_type_str, input_type_str
        ))
        .with_annotation(Annotation::primary(input_expression.span()).with_message(annotation_msg))
        .with_annotation(call_site)
        .with_note(note_msg)
        .with_help(format!(
            "Provide a value that more precisely matches `{parameter_type_str}` or adjust the parameter type."
        ));

        if let Some(type_diff) = get_type_diff(context, parameter_type, input_type) {
            issue = issue.with_note(type_diff);
        }

        context.collector.report_with_code(issue_kind, issue);
    } else if !union_comparison_result.type_coerced.unwrap_or(false) {
        let parameter_requires_closure = parameter_type
            .types
            .iter()
            .all(|atomic| matches!(atomic, TAtomic::Callable(callable) if callable.is_closure()));

        let input_can_be_closure = input_type
            .types
            .iter()
            .any(|atomic| matches!(atomic, TAtomic::Callable(callable) if callable.is_closure()));

        let types_can_be_identical = (!parameter_requires_closure || input_can_be_closure)
            && can_expression_types_be_identical(context.codebase, input_type, parameter_type, false, false);

        if types_can_be_identical && parameter_type.is_callable() && !parameter_requires_closure {
            let all_inputs_are_resolvable_aliases = input_type.types.iter().all(|atomic| {
                if matches!(atomic, TAtomic::Callable(_)) {
                    false
                } else if let Some(callable) = cast_atomic_to_callable(atomic, context.codebase, None) {
                    match callable.as_ref() {
                        TCallable::Alias(id) => get_signature_of_function_like_identifier(id, context.codebase)
                            .filter(|_| {
                                !atomic.is_object_type()
                                    || is_contained_by(
                                        context.codebase,
                                        &TUnion::from_atomic(TAtomic::Callable(TCallable::Alias(*id))),
                                        parameter_type,
                                        false,
                                        false,
                                        false,
                                        &mut ComparisonResult::new(),
                                    )
                            })
                            .is_some_and(|signature| {
                                let required = signature
                                    .get_parameters()
                                    .iter()
                                    .filter(|parameter| !parameter.has_default() && !parameter.is_variadic())
                                    .count();

                                // A builtin throws on arguments past its parameters, where a user function ignores them.
                                let rejects_extra_arguments =
                                    !signature.get_parameters().last().is_some_and(|parameter| parameter.is_variadic())
                                        && context
                                            .codebase
                                            .get_function_like(id)
                                            .is_some_and(|metadata| metadata.flags.is_built_in());

                                parameter_type.types.iter().all(|container| match container {
                                    TAtomic::Callable(TCallable::Signature(container_signature)) => {
                                        let parameters = container_signature.get_parameters();
                                        let arity_fits =
                                            parameters.last().is_some_and(|parameter| parameter.is_variadic())
                                                || required
                                                    <= parameters
                                                        .iter()
                                                        .filter(|parameter| !parameter.has_default())
                                                        .count();

                                        let passes_extra_arguments = parameters.len()
                                            > signature.get_parameters().len()
                                            || parameters.last().is_some_and(|parameter| {
                                                parameter.is_variadic()
                                                    && parameter
                                                        .get_type_signature()
                                                        .is_some_and(|parameter_type| !parameter_type.is_mixed())
                                            });

                                        arity_fits
                                            && !(rejects_extra_arguments && passes_extra_arguments)
                                            && (!container_signature.is_pure() || signature.has_no_side_effects())
                                            && variadic_accepts_remaining_parameters(context, &signature, parameters)
                                    }
                                    _ => true,
                                })
                            }),
                        TCallable::Signature(_) => false,
                    }
                } else {
                    false
                }
            });

            if all_inputs_are_resolvable_aliases {
                return;
            }
        }

        let kind;
        let mut issue;
        if types_can_be_identical {
            kind = IssueCode::PossiblyInvalidArgument;

            issue = Issue::error(format!(
                "Possible argument type mismatch for {} of `{}`: expected `{}`, but possibly received `{}`.",
                argument_label, target_name_str, parameter_type_str, input_type_str
            ))
            .with_annotation(
                Annotation::primary(input_expression.span())
                    .with_message(format!("This might not be type `{parameter_type_str}`")),
            )
            .with_annotation(call_site)
            .with_note(format!(
                "The provided type `{input_type_str}` overlaps with `{parameter_type_str}` but is not fully contained."
            ))
            .with_help("Ensure the argument always has the expected type using checks or assertions.");
        } else {
            kind = IssueCode::InvalidArgument;
            issue = Issue::error(format!(
                "Invalid argument type for {} of `{}`: expected `{}`, but found `{}`.",
                argument_label, target_name_str, parameter_type_str, input_type_str
            ))
            .with_annotation(
                Annotation::primary(input_expression.span()).with_message(format!("This has type `{input_type_str}`")),
            )
            .with_annotation(call_site)
            .with_note(format!(
                "The provided type `{input_type_str}` is not compatible with the expected type `{parameter_type_str}`."
            ))
            .with_help(format!(
                "Change the argument value to match `{parameter_type_str}`, or update the parameter's type declaration."
            ));
        }

        if let Some(type_diff) = get_type_diff(context, parameter_type, input_type) {
            issue = issue.with_note(type_diff);
        }

        context.collector.report_with_code(kind, issue);
    }
}

pub(super) fn verify_callable_has_its_object<A>(
    context: &mut Context<'_, '_, A>,
    block_context: &BlockContext<'_>,
    input_type: &TUnion,
    parameter_type: &TUnion,
    argument_offset: usize,
    input_expression: &Expression<'_>,
    invocation_target: &InvocationTarget<'_>,
) where
    A: Arena,
{
    if !parameter_type.types.iter().any(TAtomic::is_callable)
        || context.settings.version.is_supported(Feature::CallableInstanceMethods)
    {
        return;
    }

    let is_built_in = invocation_target.get_function_like_metadata().is_some_and(|target| target.flags.is_built_in());
    if !parameter_type.types.iter().all(|atomic| {
        matches!(atomic, TAtomic::Callable(_) | TAtomic::Null | TAtomic::Object(_))
            || (is_built_in && atomic.is_any_string())
    }) {
        return;
    }

    let codebase = context.codebase;
    let calling_class =
        block_context.scope.get_class_like().filter(|_| is_built_in && !block_context.scope.is_static());

    let callables = split_array_callables(&input_type.types);
    let methods = callables
        .iter()
        .filter_map(|atomic| get_instance_method_named_by_class(atomic, codebase))
        .filter(|method| {
            calling_class.is_none_or(|class| {
                !class.kind.is_trait()
                    && !codebase.is_instance_of(class.name.as_bytes(), method.get_class_name().as_bytes())
            })
        })
        .collect::<Vec<_>>();

    let Some(method) = methods.first() else {
        return;
    };

    let class_name = display_class_like_name(context, method.get_class_name());
    let method_name = display_method_name(context, method.get_class_name(), method.get_method_name());
    context.collector.report_with_code(
        if methods.len() == callables.len() {
            IssueCode::InvalidArgument
        } else {
            IssueCode::PossiblyInvalidArgument
        },
        Issue::error(format!(
            "Argument #{} of {} `{}` must be callable, but names the non-static method `{class_name}::{method_name}` without an object.",
            argument_offset + 1,
            invocation_target.guess_kind(),
            invocation_target.guess_name(context),
        ))
        .with_annotation(
            Annotation::primary(input_expression.span()).with_message("This names a class, and the method needs an object"),
        )
        .with_help(format!("Pass the object with the method name, or make `{method_name}` static.")),
    );
}

/// Gets the element type when unpacking an argument with the spread operator.
/// The fewest arguments unpacking a value of this type passes: none unless every member is an array that cannot be
/// empty.
pub(crate) fn minimum_unpacked_count(argument_type: &TUnion) -> usize {
    argument_type
        .types
        .iter()
        .map(|atomic| if let TAtomic::Array(array) = atomic { array.get_minimum_size() } else { 0 })
        .min()
        .unwrap_or(0)
}

pub fn get_unpacked_argument_type<A>(
    context: &mut Context<'_, '_, A>,
    argument_value_type: &TUnion,
    span: Span,
) -> TUnion
where
    A: Arena,
{
    let mut potential_element_types = Vec::new();
    let mut reported_an_error = false;

    for atomic_type in argument_value_type.types.as_ref() {
        if atomic_type.is_null() && argument_value_type.ignore_nullable_issues() && !argument_value_type.is_null() {
            continue;
        }

        if let Some(value_parameter) = get_iterable_value_parameter(atomic_type, context.codebase) {
            potential_element_types.push(value_parameter);

            continue;
        }

        if let TAtomic::GenericParameter(parameter) = atomic_type {
            potential_element_types.push(get_unpacked_argument_type(context, &parameter.constraint, span));

            continue;
        }

        match atomic_type {
            TAtomic::Never => {
                potential_element_types.push(get_never());
            }
            TAtomic::Mixed(_) => {
                if !reported_an_error {
                    context.collector.report_with_code(
                        IssueCode::MixedArgument,
                        Issue::error(format!(
                            "Cannot unpack argument of type `{}` because it is not guaranteed to be iterable.",
                            atomic_type.get_id()
                        ))
                        .with_annotation(Annotation::primary(span).with_message("Expected an `iterable` for unpacking"))
                        .with_note("Argument unpacking `...` requires an `iterable` (e.g., `array` or `Traversable`).")
                        .with_note("The type `mixed` provides no guarantee of iterability.")
                        .with_help("Ensure the value is an `iterable` using type hints, checks, or assertions."),
                    );
                    reported_an_error = true;
                }

                potential_element_types.push(get_mixed());
            }
            _ => {
                if !reported_an_error {
                    let type_str = atomic_type.get_id();
                    context.collector.report_with_code(
                        IssueCode::InvalidArgument,
                        Issue::error(format!(
                            "Cannot unpack argument of type `{type_str}` because it is not an iterable type."
                        ))
                        .with_annotation(
                            Annotation::primary(span).with_message(format!("Type `{type_str}` is not `iterable`")),
                        )
                        .with_note("Argument unpacking `...` requires an `iterable` (e.g., `array` or `Traversable`).")
                        .with_help("Ensure the value being unpacked is an `iterable`."),
                    );
                    reported_an_error = true;
                }
                potential_element_types.push(get_mixed());
            }
        }
    }

    potential_element_types
        .into_iter()
        .reduce(|acc, element_type| add_union_type(acc, &element_type, context.codebase, CombinerOptions::default()))
        .unwrap_or_else(get_never)
}

pub(crate) fn closure_signature_hints<A>(
    context: &Context<'_, '_, A>,
    closure_type: &TUnion,
) -> (HashMap<usize, TUnion>, Option<TUnion>)
where
    A: Arena,
{
    let mut parameter_types: HashMap<usize, TUnion> = HashMap::default();
    let mut return_type: Option<TUnion> = None;

    for callable in closure_type.types.iter().filter_map(|atomic| match atomic {
        TAtomic::Callable(TCallable::Signature(callable)) => Some(callable),
        _ => None,
    }) {
        for (parameter_index, parameter) in callable.parameters.iter().enumerate() {
            let Some(parameter_type) = parameter.get_type_signature() else {
                continue;
            };

            let indexes: &[usize] =
                if parameter.is_variadic() { &[parameter_index, usize::MAX] } else { &[parameter_index] };

            for &parameter_index in indexes {
                match parameter_types.entry(parameter_index) {
                    Entry::Occupied(mut occupied_entry) => {
                        let existing_type = std::mem::replace(occupied_entry.get_mut(), get_never());
                        *occupied_entry.get_mut() =
                            add_union_type(existing_type, parameter_type, context.codebase, CombinerOptions::default());
                    }
                    Entry::Vacant(vacant_entry) => {
                        vacant_entry.insert(parameter_type.clone());
                    }
                }
            }
        }

        if let Some(callable_return_type) = callable.get_return_type() {
            return_type = Some(match return_type {
                Some(existing_type) => {
                    add_union_type(existing_type, callable_return_type, context.codebase, CombinerOptions::default())
                }
                None => callable_return_type.clone(),
            });
        }
    }

    (parameter_types, return_type)
}

/// Whether the variadic parameter a callable ends with, if any, accepts every parameter of `container_parameters`
/// from its own position on: `sum(int ...$numbers)` cannot be called with `(int, string)`.
fn variadic_accepts_remaining_parameters<A>(
    context: &Context<'_, '_, A>,
    signature: &TCallableSignature,
    container_parameters: &[TCallableParameter],
) -> bool
where
    A: Arena,
{
    let parameters = signature.get_parameters();
    let Some(variadic_type) = parameters
        .last()
        .filter(|parameter| parameter.is_variadic())
        .and_then(|parameter| parameter.get_type_signature())
        .filter(|variadic_type| !variadic_type.has_template_types())
    else {
        return true;
    };

    container_parameters.iter().skip(parameters.len() - 1).filter_map(|parameter| parameter.get_type_signature()).all(
        |container_type| {
            container_type.is_mixed()
                || container_type.has_template_types()
                || is_contained_by(
                    context.codebase,
                    container_type,
                    variadic_type,
                    false,
                    false,
                    false,
                    &mut ComparisonResult::new(),
                )
        },
    )
}

/// Calls `visit` with the span of every closure an argument may evaluate to through its branches: the arms of a
/// ternary or `match`, and both sides of `??`.
pub(crate) fn for_each_closure_in_branches(expression: &Expression<'_>, visit: &mut impl FnMut(Span)) {
    match expression.unparenthesized() {
        closure @ (Expression::Closure(_) | Expression::ArrowFunction(_)) => visit(closure.span()),
        Expression::Conditional(conditional) => {
            if let Some(then) = conditional.then {
                for_each_closure_in_branches(then, visit);
            }

            for_each_closure_in_branches(conditional.r#else, visit);
        }
        Expression::Binary(binary) if binary.operator.is_null_coalesce() => {
            for_each_closure_in_branches(binary.lhs, visit);
            for_each_closure_in_branches(binary.rhs, visit);
        }
        Expression::Match(r#match) => {
            for arm in r#match.arms.iter() {
                for_each_closure_in_branches(arm.expression(), visit);
            }
        }
        _ => {}
    }
}

pub(crate) fn register_closure_hints<A>(
    context: &Context<'_, '_, A>,
    artifacts: &mut AnalysisArtifacts,
    expression: &Expression<'_>,
    expected_type: &TUnion,
    registered: &mut Vec<Span>,
) where
    A: Arena,
{
    let first = registered.len();
    for_each_closure_in_branches(expression, &mut |span| registered.push(span));
    if registered.len() == first {
        return register_element_closure_hints(context, artifacts, expression, expected_type, registered);
    }

    let hints = closure_signature_hints(context, expected_type);
    for span in &registered[first..] {
        artifacts.closure_signature_hints.insert(*span, hints.clone());
    }
}

/// Gives the closures an array-literal argument holds, directly or in nested arrays, the signature of the element
/// type the parameter expects (`list<callable(T): U>`).
fn register_element_closure_hints<A>(
    context: &Context<'_, '_, A>,
    artifacts: &mut AnalysisArtifacts,
    expression: &Expression<'_>,
    expected_type: &TUnion,
    registered: &mut Vec<Span>,
) where
    A: Arena,
{
    let elements = match expression.unparenthesized() {
        Expression::Array(array) => &array.elements,
        Expression::LegacyArray(array) => &array.elements,
        Expression::List(list) => &list.elements,
        _ => return,
    };

    let Some(value_type) =
        expected_type.types.iter().find_map(|atomic| get_iterable_value_parameter(atomic, context.codebase))
    else {
        return;
    };

    let mut next_index = Some(0i64);
    for element in elements.iter() {
        if element.is_variadic() {
            next_index = None;
            continue;
        }

        let Some(value) = element.get_value() else {
            continue;
        };

        let key = match element.get_key() {
            Some(key) => literal_array_key(key),
            None => next_index.map(ArrayKey::Integer),
        };

        if let Some(ArrayKey::Integer(index)) = key {
            next_index = next_index.map(|next| next.max(index.saturating_add(1)));
        }

        let item_type = key.and_then(|key| expected_item_type(context, expected_type, &key));
        let item_type = item_type.as_ref().unwrap_or(&value_type);

        register_closure_hints(context, artifacts, value, item_type, registered);
    }
}

pub(crate) fn literal_array_key(key: &Expression<'_>) -> Option<ArrayKey> {
    match key.unparenthesized() {
        Expression::Literal(Literal::String(LiteralString { value: Some(value), .. })) => {
            Some(ArrayKey::from_string(word(value)))
        }
        Expression::Literal(Literal::Integer(LiteralInteger { value: Some(value), .. })) => {
            i64::try_from(*value).ok().map(ArrayKey::Integer)
        }
        _ => None,
    }
}

/// The type a shape or list expects at `key`, joined over its alternatives.
pub(crate) fn expected_item_type<A>(
    context: &Context<'_, '_, A>,
    expected_type: &TUnion,
    key: &ArrayKey,
) -> Option<TUnion>
where
    A: Arena,
{
    let mut item_type: Option<TUnion> = None;
    for atomic in expected_type.types.iter() {
        let found = match (atomic, key) {
            (TAtomic::Array(TArray::Keyed(keyed)), _) => keyed.known_items.as_ref().and_then(|items| items.get(key)),
            (TAtomic::Array(TArray::List(list)), ArrayKey::Integer(index)) => usize::try_from(*index)
                .ok()
                .and_then(|index| list.known_elements.as_ref().and_then(|elements| elements.get(&index))),
            _ => None,
        };

        if let Some((_, found)) = found {
            item_type = Some(match item_type {
                Some(existing) => add_union_type(existing, found, context.codebase, CombinerOptions::default()),
                None => found.clone(),
            });
        }
    }

    item_type
}

/// Whether an argument evaluates to a closure through its branches or holds closures as array elements.
pub(crate) fn holds_closure(expression: &Expression<'_>) -> bool {
    let mut found = false;
    for_each_closure_in_branches(expression, &mut |_| found = true);
    if found {
        return true;
    }

    let elements = match expression.unparenthesized() {
        Expression::Array(array) => &array.elements,
        Expression::LegacyArray(array) => &array.elements,
        Expression::List(list) => &list.elements,
        _ => return false,
    };

    elements.iter().any(|element| !element.is_variadic() && element.get_value().is_some_and(holds_closure))
}
