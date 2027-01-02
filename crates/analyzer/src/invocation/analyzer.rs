use mago_allocator::Arena;
use std::borrow::Cow;
use std::collections::hash_map::Entry;
use std::rc::Rc;
use std::sync::Arc;

use foldhash::HashMap;
use foldhash::HashSet;
use foldhash::fast::RandomState;

use mago_bytes::BytesDisplay;
use mago_bytes::trim_start_byte;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::ttype::TType;
use mago_codex::ttype::TypeRef;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::add_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::callable::TCallableSignature;
use mago_codex::ttype::atomic::callable::parameter::TCallableParameter;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringLiteral;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::expander;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::get_array_parameters;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_null;
use mago_codex::ttype::intersect_union_types;
use mago_codex::ttype::template::TemplateResult;
use mago_codex::ttype::template::inferred_type_replacer;
use mago_codex::ttype::union::TUnion;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Expression;
use mago_word::Word;
use mago_word::WordMap;
use mago_word::WordSet;
use mago_word::concat_word;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::artifacts::ClosureBindScope;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::invocation::Invocation;
use crate::invocation::InvocationArgument;
use crate::invocation::InvocationArgumentsSource;
use crate::invocation::InvocationTarget;
use crate::invocation::InvocationTargetParameter;
use crate::invocation::arguments::analyze_and_store_argument_type;
use crate::invocation::arguments::get_unpacked_argument_type;
use crate::invocation::arguments::holds_closure;
use crate::invocation::arguments::minimum_unpacked_count;
use crate::invocation::arguments::verify_argument_type;
use crate::invocation::arguments::verify_callable_has_its_object;
use crate::invocation::resolver::resolve_invocation_type;
use crate::invocation::template_inference::infer_parameter_templates_from_argument;
use crate::invocation::template_inference::infer_parameter_templates_from_default;
use crate::invocation::template_result::get_class_template_parameters_from_result;
use crate::invocation::template_result::populate_template_result_from_invocation;
use crate::invocation::template_result::refine_template_result_for_function_like;
use crate::utils::expression::get_block_expression_id;
use crate::utils::template::with_template_bounds;

fn narrow_class_related_argument<A>(
    context: &Context<'_, '_, A>,
    block_context: &BlockContext<'_>,
    target: &InvocationTarget<'_>,
    class_related_argument_variables: Option<&WordSet>,
    expression: &Expression<'_>,
    argument_type: &TUnion,
) -> Option<TUnion>
where
    A: Arena,
{
    let class_related_argument_variables = class_related_argument_variables?;
    let argument_variable = get_block_expression_id(expression, context, block_context)?;
    if !class_related_argument_variables.contains(&argument_variable) {
        return None;
    }

    let class_type = &target.get_method_context()?.class_type;
    let receiver_type = match class_type {
        StaticClassType::Object(object) => TUnion::from_atomic(TAtomic::Object(object.clone())),
        StaticClassType::Exact(name) | StaticClassType::Name(name) => {
            TUnion::from_atomic(TAtomic::Object(TObject::new_named(*name)))
        }
        StaticClassType::Generic(parameter) => parameter.constraint.as_ref().clone(),
        StaticClassType::None => return None,
    };

    intersect_union_types(argument_type, &receiver_type, context.codebase)
}

/// Finds the parameter that corresponds to a given argument.
fn get_parameter_of_argument<'target, 'ctx>(
    target: &'target InvocationTarget<'ctx>,
    argument: &InvocationArgument<'_, '_>,
    mut argument_offset: usize,
) -> Option<(usize, InvocationTargetParameter<'target>)>
where
    'ctx: 'target,
{
    // Handle both named arguments and named placeholders
    if let Some(parameter_name) = argument.get_parameter_name() {
        argument_offset = find_named_parameter_offset(target, parameter_name).or_else(|| {
            let variadic_offset = target.parameter_count().checked_sub(1)?;

            target
                .get_parameter(variadic_offset)
                .is_some_and(|parameter| parameter.is_variadic())
                .then_some(variadic_offset)
        })?;
    }

    argument_offset = adjust_offset_for_variadic(target, argument_offset);
    target.get_parameter(argument_offset).map(|parameter| (argument_offset, parameter))
}

/// Finds the offset of a named parameter in the parameter list.
fn find_named_parameter_offset<'target, 'ctx>(
    target: &'target InvocationTarget<'ctx>,
    argument_name: &[u8],
) -> Option<usize>
where
    'ctx: 'target,
{
    let argument_variable_name = concat_word!("$", argument_name);
    if let InvocationTarget::FunctionLike { metadata, effective_signature: None, .. } = target {
        return metadata.parameters.iter().position(|parameter| parameter.name.0 == argument_variable_name);
    }

    target
        .iter_parameters()
        .position(|parameter| parameter.get_name().is_some_and(|param_name| argument_variable_name == param_name.0))
}

/// Adjusts argument offset for variadic parameters.
fn adjust_offset_for_variadic(target: &InvocationTarget<'_>, argument_offset: usize) -> usize {
    let parameter_count = target.parameter_count();
    if parameter_count > 0
        && argument_offset >= parameter_count
        && target.get_parameter(parameter_count - 1).is_some_and(|parameter| parameter.is_variadic())
    {
        parameter_count - 1
    } else {
        argument_offset
    }
}

/// Analyzes and verifies arguments passed to a function, method, or callable.
pub fn analyze_invocation<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    invocation: &mut Invocation<'ctx, '_, 'arena>,
    calling_class_like: Option<(Word, Option<&TAtomic>)>,
    class_related_argument_variables: Option<&WordSet>,
    template_result: &mut TemplateResult,
    parameter_types: &mut WordMap<TUnion>,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    if context.external_analysis_session.is_some()
        && !invocation.target.has_effective_signature()
        && let Some(identifier) = invocation.target.get_function_like_identifier().copied()
        && context.plugin_registry.may_have_callable_signature_provider(&identifier)
    {
        apply_callable_signature(context, artifacts, &identifier, invocation);
    }

    if !context.settings.allow_side_effects_in_conditions
        && block_context.flags.inside_conditional()
        && !invocation.target.is_pure_or_mutation_free()
    {
        context.collector.report_with_code(
            IssueCode::SideEffectsInCondition,
            Issue::warning("Impure function call inside condition.")
                .with_annotation(
                    Annotation::primary(invocation.span)
                        .with_message("This call is not marked `@pure` or `@mutation-free` and may have side effects"),
                )
                .with_note("Side effects inside conditions can silently alter variables used elsewhere in the same expression.")
                .with_note("PHP's evaluation order may not match reading order, leading to surprising behavior.")
                .with_help(
                    "Extract the call into a variable before the condition, or annotate the function with `@pure` or `@mutation-free` if it has no side effects.",
                ),
        );
    }

    populate_template_result_from_invocation(context, invocation, template_result);

    let arg_count = invocation.arguments_source.argument_count();
    let mut analyzed_argument_types = vec![None; arg_count];

    let mut non_closure_arguments = Vec::with_capacity(arg_count);
    let mut closure_arguments = Vec::new();
    let mut unpacked_arguments = Vec::new();

    // Small calls cost less to scan than to index.
    let named_parameter_offsets = (arg_count >= 32
        && invocation.target.parameter_count() >= 32
        && invocation
            .arguments_source
            .iter_arguments()
            .filter(|argument| argument.get_parameter_name().is_some())
            .take(32)
            .count()
            == 32)
        .then(|| {
            let mut offsets =
                HashMap::with_capacity_and_hasher(invocation.target.parameter_count(), RandomState::default());
            for (offset, parameter) in invocation.target.iter_parameters().enumerate() {
                if let Some(name) = parameter.get_name().and_then(|name| name.0.as_bytes().strip_prefix(b"$")) {
                    offsets.entry(name).or_insert(offset);
                }
            }
            offsets
        });

    for (offset, argument) in invocation.arguments_source.iter_arguments().enumerate() {
        if argument.is_unpacked() {
            unpacked_arguments.push(argument);
        } else {
            let parameter = if let Some(offsets) = &named_parameter_offsets
                && let Some(name) = argument.get_parameter_name()
            {
                offsets
                    .get(name)
                    .and_then(|offset| invocation.target.get_parameter(*offset).map(|parameter| (*offset, parameter)))
            } else {
                get_parameter_of_argument(&invocation.target, &argument, offset)
            };
            if argument.value().is_some_and(holds_closure) {
                closure_arguments.push((offset, parameter));
            } else {
                non_closure_arguments.push((offset, parameter));
            }
        }
    }

    drop(named_parameter_offsets);

    let has_unpacked_arguments = !unpacked_arguments.is_empty();
    // The callee reads its extra arguments through `func_get_args()` and friends.
    let reads_extra_arguments =
        invocation.target.get_function_like_metadata().is_some_and(|metadata| metadata.flags.uses_func_get_args());

    let calling_class_like_metadata =
        calling_class_like.and_then(|(id, _)| context.codebase.get_class_like(id.as_bytes()));
    let method_call_context = invocation.target.get_method_context();
    let receiver_class_metadata =
        method_call_context.map(|ctx| ctx.class_like_metadata).or(calling_class_like_metadata);
    let base_class_metadata = method_call_context
        .and_then(|ctx| {
            let class = ctx.class_like_metadata.name;
            let method_id = ctx.declaring_method_id.as_ref().filter(|method_id| method_id.get_class_name() != class)?;

            context.codebase.get_self_class_of_method(class, method_id)
        })
        .or(receiver_class_metadata);
    let calling_instance_type = calling_class_like.and_then(|(_, atomic)| atomic);
    let method_class_type = method_call_context.map(|ctx| &ctx.class_type);

    for (argument_offset, _) in &closure_arguments {
        if let Some(Expression::Closure(closure)) =
            invocation.arguments_source.get_argument(*argument_offset).and_then(|argument| argument.value())
            && let Some(use_clause) = &closure.use_clause
        {
            for use_variable in use_clause.variables.iter().filter(|use_variable| use_variable.ampersand.is_some()) {
                let variable_id = word(use_variable.variable.name);
                if let Entry::Vacant(entry) = block_context.locals.entry(variable_id) {
                    entry.insert(Rc::new(get_null()));
                    block_context.variables_possibly_in_scope.insert(variable_id);
                }
            }
        }
    }

    let mut callbacks = Vec::new();
    for (argument_offset, parameter) in &non_closure_arguments {
        let Some(argument) = invocation.arguments_source.get_argument(*argument_offset) else {
            continue;
        };
        let Some(argument_expression) = argument.value() else {
            continue;
        };

        let parameter = *parameter;

        analyze_and_store_argument_type(
            context,
            block_context,
            artifacts,
            &invocation.target,
            argument_expression,
            *argument_offset,
            &mut analyzed_argument_types,
            parameter.is_some_and(|p| p.1.is_by_reference()),
            None,
        )?;

        if let Some((argument_type, _)) = &mut analyzed_argument_types[*argument_offset]
            && let Some(narrowed_type) = narrow_class_related_argument(
                context,
                block_context,
                &invocation.target,
                class_related_argument_variables,
                argument_expression,
                argument_type,
            )
        {
            *argument_type = Rc::new(narrowed_type);
        }

        if let Some(argument_type) = &analyzed_argument_types[*argument_offset]
            && let Some((_, parameter_ref)) = parameter
            && parameter_ref.get_type().is_some_and(|ty| ty.is_expandable() || ty.has_template_types())
        {
            let mut parameter_type = get_parameter_type(
                context,
                Some(parameter_ref),
                base_class_metadata,
                calling_class_like_metadata,
                calling_instance_type,
                method_class_type,
                false,
            );

            if *argument_offset == 0 && !has_unpacked_arguments {
                filter_array_map_callback_type(&invocation.target, &mut parameter_type, arg_count);
            }

            if parameter_type.types.iter().any(TAtomic::is_callable) {
                callbacks.push((*argument_offset, parameter_type));
            } else if parameter_type.has_template_types() {
                infer_parameter_templates_from_argument(
                    context,
                    &parameter_type,
                    &argument_type.0,
                    template_result,
                    *argument_offset,
                    argument_type.1,
                );
            }
        }
    }

    for (argument_offset, parameter_type) in callbacks {
        if let Some((argument_type, span)) = &analyzed_argument_types[argument_offset]
            && parameter_type.has_template_types()
        {
            infer_parameter_templates_from_argument(
                context,
                &parameter_type,
                argument_type,
                template_result,
                argument_offset,
                *span,
            );
        }
    }

    for (argument_offset, parameter) in &non_closure_arguments {
        let Some(argument) = invocation.arguments_source.get_argument(*argument_offset) else {
            continue;
        };
        let Some((_, parameter)) = *parameter else {
            continue;
        };

        let Some(parameter_name) = parameter.get_name() else {
            continue;
        };

        let argument_type = if let Some((argument_type, _)) = &analyzed_argument_types[*argument_offset] {
            (**argument_type).clone()
        } else if argument.is_placeholder() {
            TUnion::from_atomic(TAtomic::Variable(parameter_name.0))
        } else {
            continue;
        };

        parameter_types.insert(parameter_name.0, argument_type);
    }

    if !unpacked_arguments.is_empty()
        && let Some(last_parameter_offset) = invocation.target.parameter_count().checked_sub(1)
        && let Some(last_parameter_ref) = invocation.target.get_parameter(last_parameter_offset)
        && last_parameter_ref.is_variadic()
    {
        let mut current_parameter_position = 0;
        for argument in invocation.arguments_source.iter_arguments() {
            let Some(argument_expression) = argument.value().filter(|_| argument.is_unpacked()) else {
                current_parameter_position += 1;
                continue;
            };

            if artifacts.get_expression_type(argument_expression).is_none() {
                analyze_and_store_argument_type(
                    context,
                    block_context,
                    artifacts,
                    &invocation.target,
                    argument_expression,
                    usize::MAX,
                    &mut analyzed_argument_types,
                    last_parameter_ref.is_by_reference(),
                    None,
                )?;
            }

            let argument_value_type =
                artifacts.get_expression_type(argument_expression).cloned().unwrap_or_else(get_mixed);
            let templated_parameters: Vec<(usize, TUnion)> = (current_parameter_position.min(last_parameter_offset)
                ..=last_parameter_offset)
                .filter_map(|parameter_offset| {
                    let parameter_type = get_parameter_type(
                        context,
                        invocation.target.get_parameter(parameter_offset),
                        base_class_metadata,
                        calling_class_like_metadata,
                        calling_instance_type,
                        method_class_type,
                        false,
                    );

                    parameter_type.has_template_types().then_some((parameter_offset, parameter_type))
                })
                .collect();

            if !templated_parameters.is_empty() {
                let sealed_elements = match argument_value_type.types.as_ref() {
                    [TAtomic::Array(TArray::List(list))] if list.element_type.is_never() => {
                        list.known_elements.as_deref()
                    }
                    _ => None,
                };

                let unpacked_element_type = sealed_elements
                    .is_none()
                    .then(|| get_unpacked_argument_type(context, &argument_value_type, argument_expression.span()));

                for (parameter_offset, parameter_type) in &templated_parameters {
                    let element_types: Vec<&TUnion> = match sealed_elements {
                        Some(elements) => elements
                            .iter()
                            .filter(|(index, _)| {
                                (current_parameter_position + **index).min(last_parameter_offset) == *parameter_offset
                            })
                            .map(|(_, (_, element_type))| element_type)
                            .collect(),
                        None => unpacked_element_type.iter().collect(),
                    };

                    for element_type in element_types {
                        infer_parameter_templates_from_argument(
                            context,
                            parameter_type,
                            element_type,
                            template_result,
                            *parameter_offset,
                            argument_expression.span(),
                        );
                    }
                }
            }

            current_parameter_position += argument_value_type
                .types
                .iter()
                .filter_map(|atomic| match atomic {
                    TAtomic::Array(array) => Some(array.get_minimum_size()),
                    _ => None,
                })
                .min()
                .unwrap_or(0);
        }
    }

    if !has_unpacked_arguments {
        insert_default_types(invocation, &closure_arguments, parameter_types);
    }

    let global_closure_bind_scope = detect_closure_bind_scope(context, invocation, &analyzed_argument_types);
    let previous_bind_scope = artifacts.closure_bind_scope.take();

    let ordered_closure_arguments = order_closures_by_bound_templates(&closure_arguments, template_result);
    for (argument_offset, parameter) in &ordered_closure_arguments {
        let Some(argument) = invocation.arguments_source.get_argument(*argument_offset) else {
            continue;
        };
        let Some(argument_expression) = argument.value() else {
            continue;
        };

        let parameter = *parameter;
        let mut parameter_type_had_template_types = false;
        // Store the original unreplaced type for template inference, so closure return types
        // can contribute bounds even after other arguments have already inferred some bounds.
        // See: https://github.com/carthage-software/mago/issues/755
        let mut base_parameter_type_for_inference: Option<TUnion> = None;
        let parameter_type = if let Some((_, parameter_ref)) = parameter {
            let base_parameter_type = get_parameter_type(
                context,
                Some(parameter_ref),
                base_class_metadata,
                calling_class_like_metadata,
                calling_instance_type,
                method_class_type,
                true,
            );

            let has_parameter_variable = contains_parameter_variable(&base_parameter_type);
            let mut parameter_type = if base_parameter_type.has_template_types() {
                parameter_type_had_template_types = true;
                // Store the original type before replacement for inference
                base_parameter_type_for_inference = Some(base_parameter_type.clone());
                inferred_type_replacer::replace_with_polarity(
                    &base_parameter_type,
                    template_result,
                    context.codebase,
                    mago_codex::ttype::template::variance::Variance::Contravariant,
                )
            } else {
                base_parameter_type
            };

            if has_parameter_variable {
                parameter_type =
                    resolve_invocation_type(context, invocation, template_result, parameter_types, parameter_type);
            } else if parameter_type.is_expandable() {
                expander::expand_union(
                    context.codebase,
                    &mut parameter_type,
                    &TypeExpansionOptions {
                        self_class: base_class_metadata.map(|metadata| metadata.original_name),
                        ..Default::default()
                    },
                );
            }

            Some(parameter_type)
        } else {
            None
        };

        let parameter_type = if let Some(mut pt) = parameter_type {
            filter_array_filter_callback_type(invocation, &mut pt, &analyzed_argument_types);
            if *argument_offset == 0 && !has_unpacked_arguments {
                place_array_map_callback_parameters(
                    context.codebase,
                    &invocation.target,
                    &mut pt,
                    &analyzed_argument_types,
                );
                pad_array_map_callback_type(&invocation.target, &mut pt, &analyzed_argument_types, false);
            }
            if let Some(base_parameter_type) = &base_parameter_type_for_inference
                && match argument_expression {
                    Expression::Closure(closure) => closure.return_type_hint.is_some(),
                    Expression::ArrowFunction(arrow_function) => arrow_function.return_type_hint.is_some(),
                    _ => false,
                }
            {
                drop_accumulator_parameter_hints(base_parameter_type, &mut pt);
            }

            Some(pt)
        } else {
            None
        };

        // A `@param-closure-this T` parameter binds `$this` to `T` inside the closure literal.
        // It takes precedence over any global `Closure::bind` scope for this argument.
        artifacts.closure_bind_scope = parameter
            .and_then(|(_, p)| p.get_closure_this_type())
            .and_then(|closure_this_type| {
                // Resolve `self`/`static` and class-level context, then bind any method templates
                // (e.g. a trait template `T` mapped to `self<...>` via `@use`).
                let mut resolved = resolve_type_in_class_context(
                    context,
                    closure_this_type.clone(),
                    base_class_metadata,
                    calling_class_like_metadata,
                    calling_instance_type,
                    method_class_type,
                    false,
                );

                if resolved.has_template_types() {
                    resolved = inferred_type_replacer::replace_with_polarity(
                        &resolved,
                        template_result,
                        context.codebase,
                        mago_codex::ttype::template::variance::Variance::Invariant,
                    );
                }

                closure_this_bind_scope(&resolved)
            })
            .or_else(|| global_closure_bind_scope.clone());

        analyze_and_store_argument_type(
            context,
            block_context,
            artifacts,
            &invocation.target,
            argument_expression,
            *argument_offset,
            &mut analyzed_argument_types,
            parameter.is_some_and(|p| p.1.is_by_reference()),
            parameter_type.as_ref(),
        )?;

        // Use the original unreplaced type for inference to allow closure return types
        // to contribute bounds that can widen literal types from other arguments.
        if parameter_type_had_template_types
            && let Some(argument_type) = &analyzed_argument_types[*argument_offset]
            && let Some(base_type) = &base_parameter_type_for_inference
        {
            infer_parameter_templates_from_argument(
                context,
                base_type,
                &argument_type.0,
                template_result,
                *argument_offset,
                argument_type.1,
            );
        }
    }

    for (argument_offset, parameter) in &closure_arguments {
        let Some((_, parameter)) = *parameter else {
            continue;
        };
        let Some(parameter_name) = parameter.get_name() else {
            continue;
        };
        let Some((argument_type, _)) = &analyzed_argument_types[*argument_offset] else {
            continue;
        };

        parameter_types.insert(parameter_name.0, (**argument_type).clone());
    }

    insert_default_types(invocation, &[], parameter_types);

    // Restore the previous closure bind scope after analyzing closure arguments
    artifacts.closure_bind_scope = previous_bind_scope;

    if !unpacked_arguments.is_empty()
        && invocation
            .target
            .parameter_count()
            .checked_sub(1)
            .and_then(|offset| invocation.target.get_parameter(offset))
            .is_some_and(|parameter| !parameter.is_variadic())
    {
        let mut current_parameter_position = 0;
        for argument in invocation.arguments_source.iter_arguments() {
            if argument.is_unpacked() {
                let Some(argument_expression) = argument.value() else {
                    continue;
                };

                if artifacts.get_expression_type(argument_expression).is_none() {
                    analyze_and_store_argument_type(
                        context,
                        block_context,
                        artifacts,
                        &invocation.target,
                        argument_expression,
                        usize::MAX,
                        &mut analyzed_argument_types,
                        false,
                        None,
                    )?;
                }

                let argument_value_type =
                    artifacts.get_expression_type(argument_expression).cloned().unwrap_or_else(get_mixed);
                populate_parameter_types_from_unpacked(
                    context,
                    &argument_value_type,
                    &invocation.target,
                    current_parameter_position,
                    parameter_types,
                );

                if let [TAtomic::Array(TArray::List(list))] = argument_value_type.types.as_ref()
                    && list.element_type.is_never()
                    && let Some(known_elements) = &list.known_elements
                {
                    for (index, (_, element_type)) in known_elements.iter() {
                        let parameter_position = current_parameter_position + index;
                        let Some(parameter_ref) = invocation.target.get_parameter(parameter_position) else {
                            break;
                        };

                        let parameter_type = get_parameter_type(
                            context,
                            Some(parameter_ref),
                            base_class_metadata,
                            calling_class_like_metadata,
                            calling_instance_type,
                            method_class_type,
                            false,
                        );

                        if parameter_type.has_template_types() {
                            infer_parameter_templates_from_argument(
                                context,
                                &parameter_type,
                                element_type,
                                template_result,
                                parameter_position,
                                argument_expression.span(),
                            );
                        }
                    }
                } else if let [TAtomic::Array(TArray::List(list))] = argument_value_type.types.as_ref()
                    && list.known_elements.is_none()
                    && !list.element_type.is_never()
                {
                    for parameter_position in current_parameter_position..invocation.target.parameter_count() {
                        let parameter = invocation.target.get_parameter(parameter_position);
                        let parameter_type = get_parameter_type(
                            context,
                            parameter,
                            base_class_metadata,
                            calling_class_like_metadata,
                            calling_instance_type,
                            method_class_type,
                            false,
                        );

                        if !parameter_type.has_template_types() {
                            continue;
                        }

                        let default_type = parameter.and_then(|parameter| parameter.get_default_type());
                        for supplied_type in std::iter::once(list.element_type.as_ref()).chain(default_type) {
                            infer_parameter_templates_from_argument(
                                context,
                                &parameter_type,
                                supplied_type,
                                template_result,
                                parameter_position,
                                argument_expression.span(),
                            );
                        }
                    }
                }

                current_parameter_position += argument_value_type
                    .types
                    .iter()
                    .filter_map(|atomic| match atomic {
                        TAtomic::Array(array) => Some(array.get_minimum_size()),
                        _ => None,
                    })
                    .min()
                    .unwrap_or(0);
            } else {
                current_parameter_position += 1;
            }
        }
    }

    if let Some(function_like_metadata) = invocation.target.get_function_like_metadata() {
        let class_generic_parameters = get_class_template_parameters_from_result(template_result, context);
        refine_template_result_for_function_like(
            template_result,
            context,
            method_call_context,
            receiver_class_metadata,
            calling_class_like_metadata,
            function_like_metadata,
            &class_generic_parameters,
        );
    }

    let mut assigned_parameters_by_name = HashMap::default();
    let mut assigned_variadic_names: HashMap<&[u8], Span> = HashMap::default();
    let mut assigned_parameters_by_position = HashMap::default();
    let mut filled_parameter_offsets: HashSet<usize> = HashSet::default();

    let target_kind_str = invocation.target.guess_kind();
    let mut has_too_many_arguments = false;
    let mut has_named_argument_anomaly = false;
    let mut last_argument_offset: isize = -1;
    let mut non_closure_index = 0;
    let mut closure_index = 0;

    while non_closure_index < non_closure_arguments.len() || closure_index < closure_arguments.len() {
        let (argument_offset, parameter_ref) =
            match (non_closure_arguments.get(non_closure_index), closure_arguments.get(closure_index)) {
                (Some(non_closure), Some(closure)) if non_closure.0 <= closure.0 => {
                    non_closure_index += 1;
                    non_closure
                }
                (Some(_), Some(closure)) => {
                    closure_index += 1;
                    closure
                }
                (Some(non_closure), None) => {
                    non_closure_index += 1;
                    non_closure
                }
                (None, Some(closure)) => {
                    closure_index += 1;
                    closure
                }
                (None, None) => break,
            };

        let Some(argument) = invocation.arguments_source.get_argument(*argument_offset) else {
            continue;
        };

        let Some(argument_expression) = argument.value() else {
            continue;
        };

        let (argument_value_type, _) = analyzed_argument_types[*argument_offset]
            .clone()
            .unwrap_or_else(|| (Rc::new(get_mixed()), argument_expression.span()));

        if let Some((parameter_offset, parameter_ref)) = *parameter_ref {
            filled_parameter_offsets.insert(parameter_offset);

            if let Some(named_argument) = argument.get_named_argument() {
                let named_value_display = BytesDisplay(named_argument.name.value);
                if parameter_ref.is_variadic()
                    && invocation
                        .target
                        .get_function_like_metadata()
                        .is_some_and(|metadata| metadata.flags.is_built_in())
                    && !forwards_named_arguments(&invocation.target)
                {
                    has_named_argument_anomaly = true;
                    let target_name_str = invocation.target.guess_name(context);
                    context.collector.report_with_code(
                        IssueCode::InvalidNamedArgument,
                        Issue::error(format!(
                            "Invalid named argument `${named_value_display}` for {target_kind_str} `{target_name_str}`"
                        ))
                        .with_annotation(
                            Annotation::primary(named_argument.name.span())
                                .with_message("This names the variadic parameter"),
                        )
                        .with_note(format!(
                            "PHP throws an `ArgumentCountError`: `{target_name_str}` does not accept unknown named parameters, and its variadic parameter cannot be named."
                        ))
                        .with_help("Pass these values positionally, or unpack a list with `...`."),
                    );
                } else if let Some(previous_span) = if parameter_ref.is_variadic() {
                    assigned_variadic_names.insert(named_argument.name.value, named_argument.name.span())
                } else {
                    assigned_parameters_by_name.get(&parameter_offset).copied()
                } {
                    has_named_argument_anomaly = true;
                    let target_name_str = invocation.target.guess_name(context);
                    context.collector.report_with_code(
                        IssueCode::DuplicateNamedArgument,
                        Issue::error(format!(
                            "Duplicate named argument `${}` in call to {} `{}`.",
                            named_value_display, target_kind_str, target_name_str
                        ))
                        .with_annotation(
                            Annotation::primary(named_argument.name.span()).with_message("Duplicate argument name"),
                        )
                        .with_annotation(
                            Annotation::secondary(previous_span)
                                .with_message("Argument previously provided by name here"),
                        )
                        .with_help("Remove one of the duplicate named arguments."),
                    );
                } else if let Some(previous_span) =
                    assigned_parameters_by_position.get(&parameter_offset).filter(|_| !parameter_ref.is_variadic())
                {
                    has_named_argument_anomaly = true;
                    let target_name_str = invocation.target.guess_name(context);
                    context.collector.report_with_code(
                        IssueCode::NamedArgumentOverridesPositional,
                        Issue::error(format!(
                            "Named argument `${}` for {} `{}` targets a parameter already provided positionally.",
                            named_value_display, target_kind_str, target_name_str
                        ))
                        .with_annotation(
                            Annotation::primary(named_argument.name.span()).with_message("This named argument"),
                        )
                        .with_annotation(
                            Annotation::secondary(*previous_span)
                                .with_message("Parameter already filled by positional argument here"),
                        )
                        .with_help("Provide the argument either positionally or by name, but not both."),
                    );
                    assigned_parameters_by_name.insert(parameter_offset, named_argument.name.span());
                } else {
                    assigned_parameters_by_name.insert(parameter_offset, named_argument.name.span());
                }
            } else {
                assigned_parameters_by_position.insert(parameter_offset, argument.span());
            }

            let mut base_parameter_type = get_parameter_type(
                context,
                Some(parameter_ref),
                base_class_metadata,
                calling_class_like_metadata,
                calling_instance_type,
                method_class_type,
                true,
            );

            if parameter_offset == 0 && !has_unpacked_arguments {
                filter_array_map_callback_type(&invocation.target, &mut base_parameter_type, arg_count);
            }

            if is_array_filter(&invocation.target)
                && analyzed_argument_types.get(array_filter_mode_offset(invocation)).is_none_or(|mode| {
                    mode.as_ref().is_some_and(|(mode_type, _)| mode_type.get_single_literal_int_value().is_some())
                })
            {
                filter_array_filter_callback_type(invocation, &mut base_parameter_type, &analyzed_argument_types);
            }

            let mut final_parameter_type = resolve_parameter_type_for_invocation(
                context,
                invocation,
                template_result,
                parameter_types,
                base_class_metadata,
                base_parameter_type,
            );

            if parameter_offset == 0 && !has_unpacked_arguments {
                place_array_map_callback_parameters(
                    context.codebase,
                    &invocation.target,
                    &mut final_parameter_type,
                    &analyzed_argument_types,
                );

                if !argument_value_type.has_template_types() {
                    pad_array_map_callback_type(
                        &invocation.target,
                        &mut final_parameter_type,
                        &analyzed_argument_types,
                        true,
                    );
                }
            }

            let check_is_deferred_to_partial_invocation =
                matches!(invocation.arguments_source, InvocationArgumentsSource::PartialArgumentList(_))
                    && contains_parameter_variable(&final_parameter_type);

            if !check_is_deferred_to_partial_invocation {
                verify_argument_type(
                    context,
                    Some(artifacts),
                    &argument_value_type,
                    &final_parameter_type,
                    *argument_offset,
                    argument_expression,
                    &invocation.target,
                );
                verify_callable_has_its_object(
                    context,
                    block_context,
                    &argument_value_type,
                    &final_parameter_type,
                    *argument_offset,
                    argument_expression,
                    &invocation.target,
                );
            }

            if let Some(parameter_name) = parameter_ref.get_name() {
                parameter_types.insert(parameter_name.0, (*argument_value_type).clone());
            }
        } else if let Some(named_argument) = argument.get_named_argument() {
            let argument_name = BytesDisplay(named_argument.name.value);

            let has_variadic_parameter = invocation
                .target
                .parameter_count()
                .checked_sub(1)
                .and_then(|idx| invocation.target.get_parameter(idx))
                .is_some_and(|parameter| parameter.is_variadic())
                && (!invocation
                    .target
                    .get_function_like_metadata()
                    .is_some_and(|metadata| metadata.flags.is_built_in())
                    || forwards_named_arguments(&invocation.target));

            if has_variadic_parameter {
                let variadic_parameter = invocation.target.get_parameter(invocation.target.parameter_count() - 1);
                let base_parameter_type = get_parameter_type(
                    context,
                    variadic_parameter,
                    base_class_metadata,
                    calling_class_like_metadata,
                    calling_instance_type,
                    method_class_type,
                    true,
                );

                let final_parameter_type = resolve_parameter_type_for_invocation(
                    context,
                    invocation,
                    template_result,
                    parameter_types,
                    base_class_metadata,
                    base_parameter_type,
                );

                verify_argument_type(
                    context,
                    Some(artifacts),
                    &argument_value_type,
                    &final_parameter_type,
                    *argument_offset,
                    argument_expression,
                    &invocation.target,
                );

                continue;
            }

            has_named_argument_anomaly = true;
            let target_name_str = invocation.target.guess_name(context);

            context.collector.report_with_code(
                IssueCode::InvalidNamedArgument,
                Issue::error(format!(
                    "Invalid named argument `${argument_name}` for {target_kind_str} `{target_name_str}`"
                ))
                .with_annotation(
                    Annotation::primary(named_argument.name.span())
                        .with_message(format!("Unknown argument name `${argument_name}`")),
                )
                .with_annotation(
                    Annotation::secondary(invocation.target.span())
                        .with_message(format!("Call to {target_kind_str} is here")),
                )
                .with_help({
                    if !invocation.target.allows_named_arguments() {
                        format!("The {target_kind_str} `{target_name_str}` does not support named arguments.")
                    } else if invocation.target.parameter_count() == 0 {
                        format!("The {target_kind_str} `{target_name_str}` has no parameters.")
                    } else {
                        let available_params: Vec<String> = invocation
                            .target
                            .iter_parameters()
                            .filter_map(|parameter| parameter.get_name())
                            .map(|n| {
                                let bytes = trim_start_byte(n.0.as_bytes(), b'$');
                                BytesDisplay(bytes).to_string()
                            })
                            .collect();
                        format!("Available parameters are: `{}`.", available_params.join("`, `"))
                    }
                }),
            );

            break;
        } else if *argument_offset >= invocation.target.parameter_count() {
            has_too_many_arguments = true;
            continue;
        }

        last_argument_offset = *argument_offset as isize;
    }

    let function_template_types = invocation.target.get_template_types();

    // Apply @template T2 = T1 defaults for templates not yet bound from actual arguments.
    // This must run before unused-parameter PHP-default inference so that explicit template
    // defaults take priority (e.g., $x = null must not override T2 = T1 when T1 = string).
    if let Some(template_types) = function_template_types {
        for (template_name, template) in template_types {
            if template_result.has_lower_bound(*template_name, &template.defining_entity) {
                continue;
            }
            if let Some(default) = &template.default {
                let resolved = inferred_type_replacer::replace(default, template_result, context.codebase);
                if !resolved.has_template_types() {
                    template_result.add_lower_bound(*template_name, template.defining_entity, resolved);
                }
            }
        }
    }

    let can_infer_templates_from_default = !matches!(
        &invocation.target,
        InvocationTarget::FunctionLike { metadata, effective_signature: None, .. }
            if metadata.template_types.is_empty()
                && !template_result.has_template_types()
                && template_result.lower_bounds.is_empty()
    );

    if !has_too_many_arguments {
        loop {
            last_argument_offset += 1;
            if last_argument_offset as usize >= invocation.target.parameter_count() {
                break;
            }

            let Some(unused_parameter) = invocation.target.get_parameter(last_argument_offset as usize) else {
                break;
            };

            if !unused_parameter.has_default() {
                continue;
            }

            let mut default_type =
                unused_parameter.get_default_type().map_or_else(|| Cow::Owned(get_mixed()), Cow::Borrowed);

            if default_type.is_expandable() {
                expander::expand_union(context.codebase, default_type.to_mut(), &TypeExpansionOptions::default());
            }

            if can_infer_templates_from_default {
                // Resolving a declared parameter type can expand combinatorial types such as `int-mask-of`.
                // A non-generic static target cannot infer templates from omitted defaults, so skip this
                // expansion while still resolving and storing the default value type below.
                let parameter_type = get_parameter_type(
                    context,
                    Some(unused_parameter),
                    base_class_metadata,
                    calling_class_like_metadata,
                    calling_instance_type,
                    method_class_type,
                    false,
                );

                infer_parameter_templates_from_default(
                    context,
                    &parameter_type,
                    &default_type,
                    template_result,
                    !unpacked_arguments.is_empty(),
                );
            }

            let Some(parameter_name) = unused_parameter.get_name() else {
                continue;
            };

            if parameter_types.contains_key(&parameter_name.0) {
                continue;
            }

            parameter_types.insert(parameter_name.0, default_type.into_owned());
        }
    }

    if let Some(template_types) = function_template_types {
        let mut pending: Vec<_> = template_types
            .iter()
            .map(|(name, template)| (*name, template))
            .filter(|(name, template)| !template_result.has_lower_bound(*name, &template.defining_entity))
            .collect();

        let mut stalled = false;
        while !pending.is_empty() {
            let waiting: Vec<Word> = pending.iter().map(|(name, _)| *name).collect();
            let before = pending.len();
            pending.retain(|(name, template)| {
                let fallback = inferred_type_replacer::replace(
                    template.default.as_ref().unwrap_or(&template.constraint),
                    template_result,
                    context.codebase,
                );

                let waits_for_another = fallback.get_template_types().iter().any(|atomic| {
                    matches!(atomic, TAtomic::GenericParameter(parameter)
                        if parameter.parameter_name != *name
                            && parameter.defining_entity == template.defining_entity
                            && waiting.contains(&parameter.parameter_name))
                });

                if waits_for_another && !stalled {
                    return true;
                }

                template_result.add_lower_bound(*name, template.defining_entity, fallback);
                false
            });

            stalled = pending.len() == before;
        }
    }

    infer_generic_callable_arguments(
        context,
        invocation,
        template_result,
        parameter_types,
        &analyzed_argument_types,
        base_class_metadata,
        calling_class_like_metadata,
        calling_instance_type,
        method_class_type,
    );

    let max_params = invocation.target.parameter_count();
    let number_of_required_parameters = invocation
        .target
        .iter_parameters()
        .filter(|parameter| !parameter.has_default() && !parameter.is_variadic())
        .count();
    let number_of_satisfied_required_parameters = invocation
        .target
        .iter_parameters()
        .enumerate()
        .filter(|(offset, parameter)| {
            !parameter.has_default() && !parameter.is_variadic() && filled_parameter_offsets.contains(offset)
        })
        .count();
    let mut number_of_provided_parameters = non_closure_arguments.len() + closure_arguments.len();

    if !unpacked_arguments.is_empty() {
        if let Some(last_parameter_offset) = invocation.target.parameter_count().checked_sub(1)
            && let Some(last_parameter_ref) = invocation.target.get_parameter(last_parameter_offset)
        {
            if last_parameter_ref.is_variadic() {
                let base_variadic_parameter_type = get_parameter_type(
                    context,
                    Some(last_parameter_ref),
                    base_class_metadata,
                    calling_class_like_metadata,
                    calling_instance_type,
                    method_class_type,
                    false,
                );

                let final_variadic_parameter_type =
                    if template_result.has_template_types() || !template_result.lower_bounds.is_empty() {
                        let mut replaced_type = inferred_type_replacer::replace(
                            &base_variadic_parameter_type,
                            template_result,
                            context.codebase,
                        );

                        if replaced_type.is_expandable() {
                            expander::expand_union(
                                context.codebase,
                                &mut replaced_type,
                                &TypeExpansionOptions {
                                    self_class: base_class_metadata.map(|meta| meta.original_name),
                                    ..Default::default()
                                },
                            );
                        }

                        replaced_type
                    } else {
                        base_variadic_parameter_type
                    };

                for unpacked_argument in &unpacked_arguments {
                    let Some(argument_expression) = unpacked_argument.value() else {
                        continue;
                    };

                    if artifacts.get_expression_type(argument_expression).is_none() {
                        analyze_and_store_argument_type(
                            context,
                            block_context,
                            artifacts,
                            &invocation.target,
                            argument_expression,
                            usize::MAX,
                            &mut analyzed_argument_types,
                            last_parameter_ref.is_by_reference(),
                            None,
                        )?;
                    }

                    let argument_value_type = artifacts
                        .get_expression_type(argument_expression)
                        .map_or_else(get_mixed, |argument_type| with_template_bounds(argument_type).into_owned());

                    let (minimum_unpacked_size, has_keyed_array_with_named_args) = argument_value_type
                        .types
                        .as_ref()
                        .iter()
                        .fold((None::<usize>, false), |(minimum_size, mut has_named_args), argument_atomic| {
                            let size = if let TAtomic::Array(array) = argument_atomic {
                                if !has_named_args
                                    && let mago_codex::ttype::atomic::array::TArray::Keyed(keyed_array) = array
                                    && let Some(known_items) = &keyed_array.known_items
                                {
                                    has_named_args = known_items.iter().any(|(array_key, _)| {
                                        matches!(array_key, mago_codex::ttype::atomic::array::key::ArrayKey::String(_))
                                    });
                                }

                                array.get_minimum_size()
                            } else {
                                0
                            };

                            (Some(minimum_size.map_or(size, |current| current.min(size))), has_named_args)
                        });

                    number_of_provided_parameters += minimum_unpacked_size.unwrap_or(0);

                    if !has_keyed_array_with_named_args
                        && invocation.target.get_function_like_metadata().is_some_and(|m| m.flags.is_built_in())
                        && !forwards_named_arguments(&invocation.target)
                    {
                        let fills_fixed_parameters = invocation
                            .arguments_source
                            .iter_arguments()
                            .take_while(|argument| {
                                argument.value().is_none_or(|value| !std::ptr::eq(value, argument_expression))
                            })
                            .filter(|argument| !argument.is_unpacked() && argument.get_named_argument().is_none())
                            .count()
                            >= last_parameter_offset;

                        report_unpacked_string_keys(
                            context,
                            &argument_value_type,
                            argument_expression,
                            &invocation.target,
                            fills_fixed_parameters,
                        );
                    }

                    let is_last_argument =
                        invocation.arguments_source.iter_arguments().last().is_some_and(|last| {
                            last.value().is_some_and(|value| std::ptr::eq(value, argument_expression))
                        });
                    let starting_parameter_position = invocation.arguments_source.iter_arguments().count() - 1;
                    // An open list whose known elements fill every parameter before the variadic one gives the
                    // variadic only its rest.
                    let known_elements_reach_variadic = |list: &TList| {
                        list.known_elements
                            .as_ref()
                            .is_some_and(|known| starting_parameter_position + known.len() >= last_parameter_offset)
                    };

                    if is_last_argument
                        && (has_keyed_array_with_named_args
                            || argument_value_type.types.iter().all(|atomic| {
                                matches!(atomic, TAtomic::Array(TArray::List(list)) if list.known_elements.is_some() && (list.element_type.is_never() || known_elements_reach_variadic(list)))
                            }))
                    {
                        for atomic in argument_value_type.types.iter() {
                            if let TAtomic::Array(TArray::List(list)) = atomic
                                && !list.element_type.is_never()
                                && known_elements_reach_variadic(list)
                            {
                                verify_argument_type(
                                    context,
                                    None,
                                    &list.element_type,
                                    &final_variadic_parameter_type,
                                    last_parameter_offset,
                                    argument_expression,
                                    &invocation.target,
                                );
                            }
                        }

                        let target_name_str = invocation.target.guess_name(context);

                        validate_unpacked_argument_elements(
                            context,
                            &argument_value_type,
                            argument_expression,
                            base_class_metadata,
                            calling_class_like_metadata,
                            calling_instance_type,
                            method_class_type,
                            invocation,
                            template_result,
                            parameter_types,
                            starting_parameter_position,
                            target_kind_str,
                            &target_name_str,
                        );

                        continue;
                    }

                    // Skip union-based validation for keyed arrays with named arguments.
                    // Individual elements are properly validated in validate_keyed_array_elements.
                    if !has_keyed_array_with_named_args {
                        let unpacked_element_type =
                            get_unpacked_argument_type(context, &argument_value_type, argument_expression.span());

                        if unpacked_element_type.is_never() && !argument_value_type.is_never() {
                            continue;
                        }

                        verify_argument_type(
                            context,
                            None,
                            &unpacked_element_type,
                            &final_variadic_parameter_type,
                            last_parameter_offset,
                            argument_expression,
                            &invocation.target,
                        );
                    }
                }
            } else {
                let mut current_parameter_position = 0;

                for argument in invocation.arguments_source.iter_arguments() {
                    if argument.is_unpacked() {
                        let Some(argument_expression) = argument.value() else {
                            continue;
                        };

                        if artifacts.get_expression_type(argument_expression).is_none() {
                            analyze_and_store_argument_type(
                                context,
                                block_context,
                                artifacts,
                                &invocation.target,
                                argument_expression,
                                usize::MAX,
                                &mut analyzed_argument_types,
                                false,
                                None,
                            )?;
                        }

                        let argument_value_type = artifacts
                            .get_expression_type(argument_expression)
                            .map_or_else(get_mixed, |argument_type| with_template_bounds(argument_type).into_owned());

                        let unpacked_count = minimum_unpacked_count(&argument_value_type);
                        number_of_provided_parameters += unpacked_count;
                        if !argument_value_type.types.iter().all(TAtomic::is_array) {
                            get_unpacked_argument_type(context, &argument_value_type, argument_expression.span());
                        }

                        let target_name_str = invocation.target.guess_name(context);

                        validate_unpacked_argument_elements(
                            context,
                            &argument_value_type,
                            argument_expression,
                            base_class_metadata,
                            calling_class_like_metadata,
                            calling_instance_type,
                            method_class_type,
                            invocation,
                            template_result,
                            parameter_types,
                            current_parameter_position,
                            target_kind_str,
                            &target_name_str,
                        );

                        current_parameter_position += unpacked_count;
                    } else {
                        current_parameter_position += 1;
                    }
                }
            }
        } else if !reads_extra_arguments {
            let mut passed_argument = None;
            for unpacked_argument in &unpacked_arguments {
                let Some(argument_expression) = unpacked_argument.value() else {
                    continue;
                };

                if artifacts.get_expression_type(argument_expression).is_none() {
                    analyze_and_store_argument_type(
                        context,
                        block_context,
                        artifacts,
                        &invocation.target,
                        argument_expression,
                        usize::MAX,
                        &mut analyzed_argument_types,
                        false,
                        None,
                    )?;
                }

                if passed_argument.is_none()
                    && artifacts
                        .get_expression_type(argument_expression)
                        .is_some_and(|argument_type| minimum_unpacked_count(&with_template_bounds(argument_type)) > 0)
                {
                    passed_argument = Some(unpacked_argument.span());
                }
            }

            if let Some(span) = passed_argument {
                context.collector.report_with_code(
                    IssueCode::TooManyArguments,
                    Issue::error(format!(
                        "Cannot unpack arguments into {} `{}` which expects no arguments.",
                        invocation.target.guess_kind(),
                        invocation.target.guess_name(context)
                    ))
                    .with_annotation(Annotation::primary(span).with_message("Unexpected argument unpacking"))
                    .with_help("Remove the argument unpacking (`...`)."),
                );
            }
        }
    }

    if let InvocationTarget::Callable { signature, .. } = &invocation.target {
        for constraint in signature.constraints.iter() {
            let Some((argument_offset, argument_expression)) =
                invocation.arguments_source.iter_arguments().enumerate().find_map(|(argument_offset, argument)| {
                    let (_, parameter) = get_parameter_of_argument(&invocation.target, &argument, argument_offset)?;
                    let parameter_name = parameter.get_name()?;
                    if !constraint.parameter_names.iter().any(|name| name == parameter_name) {
                        return None;
                    }

                    Some((argument_offset, argument.value()?))
                })
            else {
                continue;
            };

            let input_type = resolve_invocation_type(
                context,
                invocation,
                template_result,
                parameter_types,
                (*constraint.input_type).clone(),
            );
            let parameter_type = resolve_invocation_type(
                context,
                invocation,
                template_result,
                parameter_types,
                (*constraint.parameter_type).clone(),
            );

            verify_argument_type(
                context,
                None,
                &input_type,
                &parameter_type,
                argument_offset,
                argument_expression,
                &invocation.target,
            );
        }
    }

    let should_check_argument_count = match invocation.arguments_source {
        InvocationArgumentsSource::PartialArgumentList(_) => {
            (non_closure_arguments.len() + closure_arguments.len()) < number_of_required_parameters
        }
        _ if has_unpacked_arguments || has_named_argument_anomaly => {
            number_of_provided_parameters < number_of_required_parameters
                && !unpacked_arguments.iter().any(|argument| {
                    argument.value().and_then(|value| artifacts.get_expression_type(value)).is_none_or(|unpacked| {
                        unpacked
                            .types
                            .iter()
                            .any(|atomic| !matches!(atomic, TAtomic::Array(array) if array.is_sealed()))
                    })
                })
        }
        _ => number_of_satisfied_required_parameters < number_of_required_parameters,
    };

    if should_check_argument_count {
        let primary_annotation_span = invocation.arguments_source.span();
        let target_name_str = invocation.target.guess_name(context);

        let main_message = match invocation.arguments_source {
            InvocationArgumentsSource::PipeInput(_) => format!(
                "Too few arguments for {target_kind_str} `{target_name_str}` when used with the pipe operator `|>`. Pipe provides 1, but at least {number_of_required_parameters} required."
            ),
            _ => format!("Too few arguments provided for {target_kind_str} `{target_name_str}`."),
        };

        let total_positions = non_closure_arguments.len() + closure_arguments.len();
        let mut issue = Issue::error(main_message)
            .with_annotation(Annotation::primary(primary_annotation_span).with_message("More arguments expected here"))
            .with_note(format!(
                "Expected at least {number_of_required_parameters} argument(s) for non-optional parameters, but received {}.",
                if matches!(invocation.arguments_source, InvocationArgumentsSource::PartialArgumentList(_)) {
                    total_positions
                } else if has_unpacked_arguments || has_named_argument_anomaly {
                    number_of_provided_parameters
                } else {
                    number_of_satisfied_required_parameters
                }
            ));

        issue = match invocation.arguments_source {
            InvocationArgumentsSource::ArgumentList(_)
            | InvocationArgumentsSource::PartialArgumentList(_)
            | InvocationArgumentsSource::AttributeArgumentList(_) => issue.with_annotation(
                Annotation::secondary(invocation.target.span())
                    .with_message(format!("For this {target_kind_str} call")),
            ),
            InvocationArgumentsSource::PipeInput(pipe) => issue
                .with_annotation(Annotation::secondary(pipe.callable.span()).with_message(format!(
                    "This {target_kind_str} requires at least {number_of_required_parameters} argument(s)",
                )))
                .with_annotation(
                    Annotation::secondary(pipe.input.span()).with_message("This value is passed as the first argument"),
                ),
            InvocationArgumentsSource::None(constructor_or_attribute_span) => issue.with_annotation(
                Annotation::secondary(constructor_or_attribute_span)
                    .with_message(format!("For this {target_kind_str}")),
            ),
        };

        issue = issue.with_help("Provide all required arguments.");
        context.collector.report_with_code(IssueCode::TooFewArguments, issue);
    } else if !reads_extra_arguments
        && (has_too_many_arguments
            || (!invocation
                .target
                .parameter_count()
                .checked_sub(1)
                .and_then(|idx| invocation.target.get_parameter(idx))
                .is_some_and(|parameter| parameter.is_variadic())
                && number_of_provided_parameters > max_params
                && max_params > 0))
    {
        let target_name_str = invocation.target.guess_name(context);
        let first_extra_arg_span = invocation
            .arguments_source
            .get_argument(max_params)
            .map_or_else(|| invocation.arguments_source.span(), |argument| argument.span());

        let main_message = match invocation.arguments_source {
            InvocationArgumentsSource::PipeInput(_) => format!(
                "The {target_kind_str} `{target_name_str}` used with pipe operator `|>` expects 0 arguments, but 1 (the piped value) is provided."
            ),
            _ => format!("Too many arguments provided for {target_kind_str} `{target_name_str}`."),
        };

        let mut issue = Issue::error(main_message).with_annotation(
            Annotation::primary(first_extra_arg_span).with_message("Unexpected argument provided here"),
        );

        issue = match invocation.arguments_source {
            InvocationArgumentsSource::PipeInput(pipe) => issue
                .with_annotation(
                    Annotation::secondary(pipe.callable.span())
                        .with_message(format!("This {target_kind_str} expects 0 arguments")),
                )
                .with_annotation(
                    Annotation::secondary(pipe.operator).with_message("Pipe operator provides this as an argument"),
                ),
            _ => issue.with_annotation(
                Annotation::secondary(invocation.target.span())
                    .with_message(format!("For this {target_kind_str} call")),
            ),
        };

        issue = issue
            .with_note(format!("Expected {max_params} argument(s), but received {number_of_provided_parameters}."))
            .with_help("Remove the extra argument(s).");

        context.collector.report_with_code(IssueCode::TooManyArguments, issue);
    }

    Ok(())
}

/// Installs a provider-supplied signature for an explicit callable identity.
///
pub(crate) fn apply_callable_signature<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    artifacts: &AnalysisArtifacts,
    identifier: &FunctionLikeIdentifier,
    invocation: &mut Invocation<'ctx, '_, 'arena>,
) -> bool
where
    A: Arena,
{
    let Some(signature) = context.plugin_registry.get_function_like_callable_signature(
        context.codebase,
        context.source_file,
        artifacts,
        identifier,
        invocation,
        context.external_analysis_session,
    ) else {
        return false;
    };

    invocation.target.set_effective_signature(signature);
    true
}

/// Instantiates first-class generic callables from the surrounding call's other arguments.
#[allow(clippy::too_many_arguments)]
fn infer_generic_callable_arguments<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    template_result: &mut TemplateResult,
    parameter_types: &WordMap<TUnion>,
    analyzed_argument_types: &[Option<(Rc<TUnion>, Span)>],
    base_class_metadata: Option<&'ctx ClassLikeMetadata>,
    calling_class_like_metadata: Option<&'ctx ClassLikeMetadata>,
    calling_instance_type: Option<&TAtomic>,
    method_class_type: Option<&StaticClassType>,
) where
    A: Arena,
{
    for (argument_offset, argument) in invocation.arguments_source.iter_arguments().enumerate() {
        let Some((argument_type, argument_span)) = &analyzed_argument_types[argument_offset] else {
            continue;
        };

        if !callable_argument_has_template_parameter(context, argument_type) {
            continue;
        }

        let Some((_, parameter)) = get_parameter_of_argument(&invocation.target, &argument, argument_offset) else {
            continue;
        };

        let base_parameter_type = get_parameter_type(
            context,
            Some(parameter),
            base_class_metadata,
            calling_class_like_metadata,
            calling_instance_type,
            method_class_type,
            true,
        );

        let mut result_without_callback_bounds = template_result.clone();
        remove_template_bounds_from_argument(&mut result_without_callback_bounds, argument_offset);

        let expected_parameter_type = resolve_parameter_type_for_invocation(
            context,
            invocation,
            &result_without_callback_bounds,
            parameter_types,
            base_class_metadata,
            base_parameter_type,
        );

        let expected_signatures = expected_parameter_type.types.iter().filter_map(|atomic| match atomic {
            TAtomic::Callable(TCallable::Signature(signature)) => Some(Cow::Borrowed(signature)),
            TAtomic::Callable(TCallable::Alias(identifier)) => {
                expander::get_signature_of_function_like_identifier(identifier, context.codebase).map(Cow::Owned)
            }
            _ => None,
        });

        for expected_signature in expected_signatures {
            for argument_atomic in argument_type.types.iter() {
                let input_signature: Cow<'_, TCallableSignature> = match argument_atomic {
                    TAtomic::Callable(TCallable::Signature(signature)) if signature.get_source().is_some() => {
                        Cow::Owned(signature.clone())
                    }
                    TAtomic::Callable(TCallable::Alias(identifier)) => {
                        let Some(signature) =
                            expander::get_signature_of_function_like_identifier(identifier, context.codebase)
                        else {
                            continue;
                        };

                        Cow::Owned(signature)
                    }
                    _ => continue,
                };

                for (input_parameter, expected_parameter) in
                    input_signature.get_parameters().iter().zip(expected_signature.get_parameters())
                {
                    let Some(input_type) = input_parameter.get_type_signature() else {
                        continue;
                    };
                    let Some(expected_type) = expected_parameter.get_type_signature() else {
                        continue;
                    };

                    if !input_type.has_template_types() || expected_type.is_mixed() {
                        continue;
                    }

                    infer_parameter_templates_from_argument(
                        context,
                        input_type,
                        expected_type,
                        template_result,
                        argument_offset,
                        *argument_span,
                    );
                }
            }
        }
    }
}

fn callable_argument_has_template_parameter<A>(context: &Context<'_, '_, A>, argument_type: &TUnion) -> bool
where
    A: Arena,
{
    argument_type.types.iter().any(|atomic| match atomic {
        TAtomic::Callable(TCallable::Signature(signature)) if signature.get_source().is_some() => signature
            .get_parameters()
            .iter()
            .filter_map(TCallableParameter::get_type_signature)
            .any(TUnion::has_template_types),
        TAtomic::Callable(TCallable::Alias(identifier)) => {
            context.codebase.get_function_like(identifier).is_some_and(|metadata| {
                metadata
                    .parameters
                    .iter()
                    .filter_map(|parameter| parameter.get_type_metadata().map(|metadata| &metadata.type_union))
                    .any(TUnion::has_template_types)
            })
        }
        _ => false,
    })
}

fn remove_template_bounds_from_argument(template_result: &mut TemplateResult, argument_offset: usize) {
    template_result.lower_bounds.retain(|_, bounds_by_parent| {
        bounds_by_parent.retain(|_, bounds| {
            bounds.retain(|bound| bound.argument_offset != Some(argument_offset));
            !bounds.is_empty()
        });

        !bounds_by_parent.is_empty()
    });
}

fn insert_default_types(
    invocation: &Invocation<'_, '_, '_>,
    given: &[(usize, Option<(usize, InvocationTargetParameter<'_>)>)],
    parameter_types: &mut WordMap<TUnion>,
) {
    for parameter in invocation.target.iter_parameters() {
        let Some(name) = parameter.get_name() else {
            continue;
        };

        if parameter.has_default()
            && !parameter_types.contains_key(&name.0)
            && !given.iter().any(|(_, given)| given.is_some_and(|(_, given)| given.get_name() == Some(name)))
        {
            parameter_types.insert(name.0, parameter.get_default_type().cloned().unwrap_or_else(get_mixed));
        }
    }
}

/// Gets the effective parameter type, expanding class-relative types based on call context.
/// Orders closure arguments so that a closure whose parameters wait for a template another closure's
/// return binds comes after that closure: in `maptwice(fn($b) => ..., fn($a) => ..., $list)` the second
/// closure is typed from `$list` first, and its return then types the first.
fn order_closures_by_bound_templates<'target>(
    closure_arguments: &[(usize, Option<(usize, InvocationTargetParameter<'target>)>)],
    template_result: &TemplateResult,
) -> Vec<(usize, Option<(usize, InvocationTargetParameter<'target>)>)> {
    if closure_arguments.len() < 2 {
        return closure_arguments.to_vec();
    }

    let templates = |union: Option<&TUnion>, into: &mut Vec<(Word, GenericParent)>| {
        for atomic in union.map(TUnion::get_template_types).unwrap_or_default() {
            if let TAtomic::GenericParameter(parameter) = atomic {
                into.push((parameter.parameter_name, parameter.defining_entity));
            }
        }
    };

    let mut pending: Vec<_> = closure_arguments
        .iter()
        .map(|argument| {
            let (mut waits, mut binds) = (Vec::new(), Vec::new());
            for atomic in
                argument.1.and_then(|(_, parameter)| parameter.get_type()).iter().flat_map(|union| union.types.iter())
            {
                if let TAtomic::Callable(TCallable::Signature(signature)) = atomic {
                    for callable_parameter in signature.get_parameters() {
                        templates(callable_parameter.get_type_signature(), &mut waits);
                    }

                    templates(signature.get_return_type(), &mut binds);
                }
            }

            waits.retain(|(name, entity)| {
                template_result.lower_bounds.get(name).and_then(|bounds| bounds.get(entity)).is_none_or(Vec::is_empty)
            });

            (*argument, waits, binds)
        })
        .collect();

    let mut ordered = Vec::with_capacity(pending.len());
    while !pending.is_empty() {
        let index = (0..pending.len())
            .find(|&index| {
                !pending[index].1.iter().any(|template| {
                    pending.iter().enumerate().any(|(other, (_, _, binds))| other != index && binds.contains(template))
                })
            })
            .unwrap_or(0);

        ordered.push(pending.remove(index).0);
    }

    ordered
}

fn get_parameter_type<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    invocation_target_parameter: Option<InvocationTargetParameter<'_>>,
    base_class_metadata: Option<&'ctx ClassLikeMetadata>,
    calling_class_like_metadata: Option<&'ctx ClassLikeMetadata>,
    calling_instance_type: Option<&TAtomic>,
    method_class_type: Option<&StaticClassType>,
    preserve_template_conditionals: bool,
) -> TUnion
where
    A: Arena,
{
    let Some(invocation_target_parameter) = invocation_target_parameter else {
        return get_mixed();
    };

    let parameter_type = invocation_target_parameter.get_type().cloned().unwrap_or_else(get_mixed);

    resolve_type_in_class_context(
        context,
        parameter_type,
        base_class_metadata,
        calling_class_like_metadata,
        calling_instance_type,
        method_class_type,
        preserve_template_conditionals,
    )
}

/// Expands `self`/`static`/`parent` and class-level context in a type declared on a function-like,
/// relative to the class the invocation is dispatched against.
fn resolve_type_in_class_context<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    ttype: TUnion,
    base_class_metadata: Option<&'ctx ClassLikeMetadata>,
    calling_class_like_metadata: Option<&'ctx ClassLikeMetadata>,
    calling_instance_type: Option<&TAtomic>,
    method_class_type: Option<&StaticClassType>,
    preserve_template_conditionals: bool,
) -> TUnion
where
    A: Arena,
{
    if !ttype.is_expandable() || contains_parameter_variable(&ttype) {
        return ttype;
    }

    let mut resolved_parameter_type = ttype;

    let static_class_type = method_class_type
        .filter(|t| !matches!(t, StaticClassType::None))
        .cloned()
        .or_else(|| {
            calling_class_like_metadata.map(|calling_meta| {
                calling_instance_type
                    .and_then(|instance| match instance {
                        TAtomic::Object(obj) => Some(StaticClassType::Object(obj.clone())),
                        _ => None,
                    })
                    .unwrap_or(StaticClassType::Name(calling_meta.name))
            })
        })
        .unwrap_or(StaticClassType::None);

    expander::expand_union(
        context.codebase,
        &mut resolved_parameter_type,
        &TypeExpansionOptions {
            self_class: base_class_metadata.map(|meta| meta.original_name),
            static_class_type,
            function_is_final: calling_class_like_metadata.is_some_and(|meta| meta.flags.is_final()),
            preserve_template_conditionals,
            ..Default::default()
        },
    );

    resolved_parameter_type
}

fn contains_parameter_variable(union: &TUnion) -> bool {
    union.any_child_node(|node| {
        matches!(
            node,
            TypeRef::Atomic(TAtomic::Variable(variable))
                if !variable.as_bytes().eq_ignore_ascii_case(b"$this")
        )
    })
}

fn resolve_parameter_type_for_invocation<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    template_result: &TemplateResult,
    parameter_types: &WordMap<TUnion>,
    base_class_metadata: Option<&ClassLikeMetadata>,
    base_parameter_type: TUnion,
) -> TUnion
where
    A: Arena,
{
    let has_parameter_variable = contains_parameter_variable(&base_parameter_type);
    let has_template_bindings = template_result.has_template_types() || !template_result.lower_bounds.is_empty();
    let mut parameter_type = if has_template_bindings {
        inferred_type_replacer::replace_with_polarity(
            &base_parameter_type,
            template_result,
            context.codebase,
            mago_codex::ttype::template::variance::Variance::Contravariant,
        )
    } else {
        base_parameter_type
    };

    if has_parameter_variable {
        return resolve_invocation_type(context, invocation, template_result, parameter_types, parameter_type);
    }

    if has_template_bindings || parameter_type.has_template_types() {
        expander::expand_union(
            context.codebase,
            &mut parameter_type,
            &TypeExpansionOptions {
                self_class: base_class_metadata.map(|metadata| metadata.original_name),
                ..Default::default()
            },
        );
    }

    parameter_type
}

/// Adds statically known unpacked elements to the invocation's parameter map.
fn populate_parameter_types_from_unpacked<A>(
    context: &Context<'_, '_, A>,
    argument_type: &TUnion,
    invocation_target: &InvocationTarget<'_>,
    starting_parameter_position: usize,
    parameter_types: &mut WordMap<TUnion>,
) where
    A: Arena,
{
    let alternative_count = argument_type.types.len();
    let mut candidate_types: WordMap<(TUnion, usize)> = WordMap::default();

    for atomic in argument_type.types.as_ref() {
        let mut branch_types: WordMap<(TUnion, bool)> = WordMap::default();
        let TAtomic::Array(array) = atomic else {
            continue;
        };

        match array {
            TArray::List(list) => {
                if let Some(known_elements) = &list.known_elements {
                    for (offset, (is_optional, element_type)) in known_elements.iter() {
                        insert_unpacked_parameter_type(
                            context,
                            invocation_target,
                            starting_parameter_position + offset,
                            element_type,
                            !*is_optional && !element_type.possibly_undefined(),
                            &mut branch_types,
                        );
                    }
                } else if let Some(known_count) = list.known_count {
                    for offset in 0..known_count {
                        insert_unpacked_parameter_type(
                            context,
                            invocation_target,
                            starting_parameter_position + offset,
                            list.get_element_type(),
                            true,
                            &mut branch_types,
                        );
                    }
                }
            }
            TArray::Keyed(keyed) => {
                let Some(known_items) = &keyed.known_items else {
                    continue;
                };

                for (key, (is_optional, element_type)) in renumber_unpacked_items(context, known_items) {
                    let parameter_offset = match key {
                        ArrayKey::Integer(offset) => {
                            usize::try_from(offset).ok().map(|offset| starting_parameter_position + offset)
                        }
                        ArrayKey::String(name) => find_named_parameter_offset(invocation_target, name.as_bytes()),
                        ArrayKey::ClassLikeConstant { .. } => None,
                    };

                    if let Some(parameter_offset) = parameter_offset {
                        insert_unpacked_parameter_type(
                            context,
                            invocation_target,
                            parameter_offset,
                            &element_type,
                            !is_optional && !element_type.possibly_undefined(),
                            &mut branch_types,
                        );
                    }
                }
            }
        }

        for (parameter_name, (branch_type, definitely_supplied)) in branch_types {
            if let Some((candidate_type, supplied_count)) = candidate_types.get_mut(&parameter_name) {
                *candidate_type = add_union_type(
                    std::mem::replace(candidate_type, get_mixed()),
                    &branch_type,
                    context.codebase,
                    CombinerOptions::default(),
                );
                if definitely_supplied {
                    *supplied_count += 1;
                }
            } else {
                candidate_types.insert(parameter_name, (branch_type, usize::from(definitely_supplied)));
            }
        }
    }

    for (parameter_name, (candidate_type, supplied_count)) in candidate_types {
        if supplied_count == alternative_count {
            parameter_types.insert(parameter_name, candidate_type);
        } else if let Some(existing) = parameter_types.remove(&parameter_name) {
            parameter_types.insert(
                parameter_name,
                add_union_type(existing, &candidate_type, context.codebase, CombinerOptions::default()),
            );
        } else {
            parameter_types.insert(parameter_name, candidate_type);
        }
    }
}

/// Renumbers the integer keys of an unpacked shape to the argument positions PHP gives them.
///
/// An item after an optional one can land on more than one position, so each position holds
/// the union of the items that can reach it, and is optional unless enough required items precede it.
fn renumber_unpacked_items<A>(
    context: &Context<'_, '_, A>,
    known_items: &std::collections::BTreeMap<ArrayKey, (bool, TUnion)>,
) -> Vec<(ArrayKey, (bool, TUnion))>
where
    A: Arena,
{
    let mut positions: Vec<Option<TUnion>> = Vec::new();
    let mut required_count = 0;
    let mut others = Vec::new();

    for (key, (is_optional, element_type)) in known_items {
        if !matches!(key, ArrayKey::Integer(_)) {
            others.push((*key, (*is_optional, element_type.clone())));
            continue;
        }

        positions.push(None);
        for position in &mut positions[required_count..] {
            *position = Some(match position.take() {
                Some(existing) => add_union_type(existing, element_type, context.codebase, CombinerOptions::default()),
                None => element_type.clone(),
            });
        }

        if !*is_optional && !element_type.possibly_undefined() {
            required_count += 1;
        }
    }

    let mut items: Vec<(ArrayKey, (bool, TUnion))> = positions
        .into_iter()
        .zip(0i64..)
        .filter_map(|(element_type, position)| {
            Some((ArrayKey::Integer(position), (position >= required_count as i64, element_type?)))
        })
        .collect();
    items.extend(others);
    items
}

fn insert_unpacked_parameter_type<A>(
    context: &Context<'_, '_, A>,
    invocation_target: &InvocationTarget<'_>,
    parameter_offset: usize,
    element_type: &TUnion,
    definitely_supplied: bool,
    parameter_types: &mut WordMap<(TUnion, bool)>,
) where
    A: Arena,
{
    let parameter_offset = adjust_offset_for_variadic(invocation_target, parameter_offset);
    let Some(parameter_name) = invocation_target.get_parameter(parameter_offset).and_then(|p| p.get_name()) else {
        return;
    };

    let mut element_type = element_type.clone();
    element_type.set_possibly_undefined(false, None);

    let parameter_type = if let Some((existing, existing_is_definite)) = parameter_types.remove(&parameter_name.0) {
        (
            add_union_type(existing, &element_type, context.codebase, CombinerOptions::default()),
            existing_is_definite && definitely_supplied,
        )
    } else {
        (element_type, definitely_supplied)
    };

    parameter_types.insert(parameter_name.0, parameter_type);
}

/// Validates individual elements within unpacked arrays against their corresponding parameters.
fn validate_unpacked_argument_elements<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    argument_value_type: &TUnion,
    argument_expression: &Expression<'arena>,
    base_class_metadata: Option<&'ctx ClassLikeMetadata>,
    calling_class_like_metadata: Option<&'ctx ClassLikeMetadata>,
    calling_instance_type: Option<&TAtomic>,
    method_class_type: Option<&StaticClassType>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    template_result: &TemplateResult,
    parameter_types: &WordMap<TUnion>,
    starting_parameter_position: usize,
    target_kind_str: &str,
    target_name_str: &str,
) where
    A: Arena,
{
    let invocation_target = &invocation.target;

    for argument_atomic in argument_value_type.types.as_ref() {
        let TAtomic::Array(array) = argument_atomic else {
            continue;
        };

        match array {
            TArray::List(list) => {
                if let Some(known_elements) = &list.known_elements {
                    for (array_index, (_, element_type)) in known_elements.iter() {
                        let mut parameter_position = starting_parameter_position + array_index;
                        if parameter_position >= invocation_target.parameter_count() {
                            match invocation_target.parameter_count().checked_sub(1) {
                                Some(last_position)
                                    if invocation_target
                                        .get_parameter(last_position)
                                        .is_some_and(|parameter| parameter.is_variadic()) =>
                                {
                                    parameter_position = last_position;
                                }
                                _ => break,
                            }
                        }

                        if let Some(parameter_ref) = invocation_target.get_parameter(parameter_position) {
                            let base_parameter_type = get_parameter_type(
                                context,
                                Some(parameter_ref),
                                base_class_metadata,
                                calling_class_like_metadata,
                                calling_instance_type,
                                method_class_type,
                                true,
                            );

                            let final_parameter_type = resolve_parameter_type_for_invocation(
                                context,
                                invocation,
                                template_result,
                                parameter_types,
                                base_class_metadata,
                                base_parameter_type,
                            );

                            verify_argument_type(
                                context,
                                None,
                                element_type,
                                &final_parameter_type,
                                parameter_position,
                                argument_expression,
                                invocation_target,
                            );
                        }
                    }
                } else {
                    let element_type = list.get_element_type();
                    let min_size = list.known_count.unwrap_or(usize::MAX);
                    let max_parameters_to_check = std::cmp::min(
                        min_size,
                        invocation_target.parameter_count().saturating_sub(starting_parameter_position),
                    );

                    for i in 0..max_parameters_to_check {
                        let parameter_position = starting_parameter_position + i;
                        if let Some(parameter_ref) = invocation_target.get_parameter(parameter_position) {
                            let base_parameter_type = get_parameter_type(
                                context,
                                Some(parameter_ref),
                                base_class_metadata,
                                calling_class_like_metadata,
                                calling_instance_type,
                                method_class_type,
                                true,
                            );

                            let final_parameter_type = resolve_parameter_type_for_invocation(
                                context,
                                invocation,
                                template_result,
                                parameter_types,
                                base_class_metadata,
                                base_parameter_type,
                            );

                            if list.known_count.is_some()
                                || !union_comparator::can_be_identical(
                                    context.codebase,
                                    element_type,
                                    &final_parameter_type,
                                )
                            {
                                verify_argument_type(
                                    context,
                                    None,
                                    element_type,
                                    &final_parameter_type,
                                    parameter_position,
                                    argument_expression,
                                    invocation_target,
                                );
                            }
                        }
                    }
                }
            }
            TArray::Keyed(keyed_array) => {
                validate_keyed_array_elements(
                    context,
                    keyed_array,
                    argument_expression,
                    base_class_metadata,
                    calling_class_like_metadata,
                    calling_instance_type,
                    method_class_type,
                    invocation,
                    template_result,
                    parameter_types,
                    starting_parameter_position,
                    target_kind_str,
                    target_name_str,
                );
            }
        }
    }
}

fn validate_keyed_array_elements<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    keyed_array: &mago_codex::ttype::atomic::array::keyed::TKeyedArray,
    argument_expression: &Expression<'arena>,
    base_class_metadata: Option<&'ctx ClassLikeMetadata>,
    calling_class_like_metadata: Option<&'ctx ClassLikeMetadata>,
    calling_instance_type: Option<&TAtomic>,
    method_class_type: Option<&StaticClassType>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    template_result: &TemplateResult,
    parameter_types: &WordMap<TUnion>,
    starting_parameter_position: usize,
    target_kind_str: &str,
    target_name_str: &str,
) where
    A: Arena,
{
    use mago_word::concat_word;

    let invocation_target = &invocation.target;
    let Some(known_items) = &keyed_array.known_items else {
        return;
    };

    for (array_key, (_, element_type)) in renumber_unpacked_items(context, known_items) {
        let element_type = &element_type;
        let parameter_name = match array_key {
            ArrayKey::String(key_str) => concat_word!(b"$", key_str.as_bytes()),
            ArrayKey::Integer(key_int) => {
                let Ok(key_offset) = usize::try_from(key_int) else {
                    continue;
                };
                if let Some(parameter_ref) = invocation_target.get_parameter(starting_parameter_position + key_offset) {
                    if let Some(param_name) = parameter_ref.get_name() {
                        param_name.0
                    } else {
                        continue;
                    }
                } else {
                    continue;
                }
            }
            ArrayKey::ClassLikeConstant { .. } => {
                continue;
            }
        };

        if let Some((parameter_position, parameter_ref)) = invocation_target
            .iter_parameters()
            .enumerate()
            .find(|(_, p)| p.get_name().is_some_and(|param_name| param_name.0 == parameter_name))
        {
            let base_parameter_type = get_parameter_type(
                context,
                Some(parameter_ref),
                base_class_metadata,
                calling_class_like_metadata,
                calling_instance_type,
                method_class_type,
                true,
            );

            let final_parameter_type = resolve_parameter_type_for_invocation(
                context,
                invocation,
                template_result,
                parameter_types,
                base_class_metadata,
                base_parameter_type,
            );

            verify_argument_type(
                context,
                None,
                element_type,
                &final_parameter_type,
                parameter_position,
                argument_expression,
                invocation_target,
            );
        } else if let ArrayKey::String(key_str) = array_key {
            let argument_name = BytesDisplay(key_str.as_bytes());

            // For variadic functions, allow extra named arguments
            let has_variadic_parameter = invocation_target
                .parameter_count()
                .checked_sub(1)
                .and_then(|idx| invocation_target.get_parameter(idx))
                .is_some_and(|parameter| parameter.is_variadic())
                && (!invocation_target
                    .get_function_like_metadata()
                    .is_some_and(|metadata| metadata.flags.is_built_in())
                    || forwards_named_arguments(invocation_target));

            if !has_variadic_parameter {
                context.collector.report_with_code(
                    IssueCode::InvalidNamedArgument,
                    Issue::error(format!(
                        "Invalid named argument `${argument_name}` for {target_kind_str} `{target_name_str}`"
                    ))
                    .with_annotation(
                        Annotation::primary(argument_expression.span())
                            .with_message(format!("Unknown argument name `${argument_name}` in unpacked array")),
                    )
                    .with_annotation(
                        Annotation::secondary(invocation_target.span())
                            .with_message(format!("Call to {target_kind_str} is here")),
                    )
                    .with_help(if !invocation_target.allows_named_arguments() {
                        format!("The {target_kind_str} `{target_name_str}` does not support named arguments.")
                    } else if invocation_target.parameter_count() > 0 {
                        let available_params: Vec<String> = invocation_target
                            .iter_parameters()
                            .filter_map(|p| {
                                p.get_name().map(|name| {
                                    let stripped = trim_start_byte(name.0.as_bytes(), b'$');
                                    format!("${}", BytesDisplay(stripped))
                                })
                            })
                            .collect();

                        if available_params.is_empty() {
                            format!("The {target_kind_str} `{target_name_str}` does not accept any named arguments.")
                        } else {
                            format!("Available named arguments are: {}.", available_params.join(", "))
                        }
                    } else {
                        format!("The {target_kind_str} `{target_name_str}` does not accept any arguments.")
                    }),
                );
            }
        }
    }
}

/// Detects if the current invocation is a `Closure::bind` or `Closure::bindTo` call
/// and extracts the bound scope information from its arguments.
///
/// Returns `Some(ClosureBindScope)` if this is a Closure::bind/bindTo call with extractable scope,
/// `None` otherwise.
fn detect_closure_bind_scope<'ctx, 'arena, A>(
    context: &Context<'ctx, 'arena, A>,
    invocation: &Invocation<'ctx, '_, 'arena>,
    analyzed_argument_types: &[Option<(Rc<TUnion>, Span)>],
) -> Option<ClosureBindScope>
where
    A: Arena,
{
    let identifier = invocation.target.get_function_like_identifier()?;

    let FunctionLikeIdentifier::Method(class_id, method_id) = identifier else {
        return None;
    };

    if !class_id.as_bytes().eq_ignore_ascii_case(b"closure") {
        return None;
    }

    let method_name = method_id.as_bytes().to_ascii_lowercase();

    let (new_this_offset, new_scope_offset) = if method_name.eq_ignore_ascii_case(b"bind") {
        (1, 2)
    } else {
        return None;
    };

    let new_this_type = analyzed_argument_types.get(new_this_offset).and_then(Option::as_ref).map(|(t, _)| t.as_ref());
    let has_this = new_this_type.is_some_and(|t| !t.is_null());

    let class_name = analyzed_argument_types
        .get(new_scope_offset)
        .and_then(Option::as_ref)
        .and_then(|(scope_type, _)| extract_class_name_from_scope_arg(context, scope_type))
        .or_else(|| new_this_type.and_then(extract_class_name_from_type));

    if class_name.is_some() || has_this { Some(ClosureBindScope { class_name, has_this }) } else { None }
}

/// Extracts a class name from a scope argument (typically the 3rd argument to Closure::bind).
/// This handles cases like `Foo::class`, `'Foo'`, or a class instance type.
fn extract_class_name_from_scope_arg<A>(context: &Context<'_, '_, A>, scope_type: &TUnion) -> Option<Word>
where
    A: Arena,
{
    for atomic in scope_type.types.as_ref() {
        match atomic {
            TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Literal { value })) => {
                return Some(*value);
            }
            TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::OfType { constraint, .. }))
                if let Some(name) = extract_class_name_from_atomic(constraint) =>
            {
                return Some(name);
            }
            TAtomic::Scalar(TScalar::String(TString { literal: Some(TStringLiteral::Value(value)), .. }))
                if context.codebase.get_class_like(value.as_bytes()).is_some() =>
            {
                return Some(*value);
            }
            TAtomic::Object(TObject::Named(named)) => {
                return Some(named.name);
            }
            TAtomic::Object(TObject::Enum(enum_obj)) => {
                return Some(enum_obj.name);
            }
            _ => {}
        }
    }

    None
}

/// Builds the bind scope for a `@param-closure-this` type: `$this` is bound (non-static) to the
/// extracted class. Returns `None` when no concrete class can be extracted from the type.
fn closure_this_bind_scope(closure_this_type: &TUnion) -> Option<ClosureBindScope> {
    extract_class_name_from_type(closure_this_type)
        .map(|class_name| ClosureBindScope { class_name: Some(class_name), has_this: true })
}

/// Extracts a class name from a type union (typically for $this type).
fn extract_class_name_from_type(t: &TUnion) -> Option<Word> {
    for atomic in t.types.as_ref() {
        if let Some(name) = extract_class_name_from_atomic(atomic) {
            return Some(name);
        }
    }
    None
}

/// Extracts a class name from an atomic type.
fn extract_class_name_from_atomic(atomic: &TAtomic) -> Option<Word> {
    match atomic {
        TAtomic::Object(TObject::Named(named)) => Some(named.name),
        TAtomic::Object(TObject::Enum(enum_obj)) => Some(enum_obj.name),
        _ => None,
    }
}

/// Filters the callable parameter type for `array_filter` based on the `mode` argument.
/// For `array_filter`, narrows the callback parameter type to only the callable signature
/// matching the `mode` argument, so closure parameters get the correct inferred type.
///
/// mode 0 (default) → `callable(V): mixed`, mode 1 → `callable(V, K): mixed`, mode 2 → `callable(K): mixed`
fn is_array_filter(target: &InvocationTarget<'_>) -> bool {
    target.get_function_like_identifier().is_some_and(
        |id| matches!(id, FunctionLikeIdentifier::Function(name) if name.as_bytes().eq_ignore_ascii_case(b"array_filter")),
    )
}

/// The offset of `array_filter()`'s `$mode` argument: named `mode:`, or the third.
fn array_filter_mode_offset(invocation: &Invocation<'_, '_, '_>) -> usize {
    invocation
        .arguments_source
        .get_arguments()
        .iter()
        .position(|argument| argument.get_named_argument().is_some_and(|named| named.name.value == b"mode"))
        .unwrap_or(2)
}

fn filter_array_filter_callback_type(
    invocation: &Invocation<'_, '_, '_>,
    parameter_type: &mut TUnion,
    analyzed_argument_types: &[Option<(Rc<TUnion>, Span)>],
) {
    if !is_array_filter(&invocation.target) {
        return;
    }

    let mode = analyzed_argument_types
        .get(array_filter_mode_offset(invocation))
        .and_then(Option::as_ref)
        .and_then(|(mode_type, _)| mode_type.get_single_literal_int_value())
        .unwrap_or(0);

    let expected_params: usize = if mode == 1 { 2 } else { 1 };

    let value_type_id = if expected_params == 1 {
        parameter_type.types.as_ref().iter().find_map(|atomic| {
            if let TAtomic::Callable(TCallable::Signature(sig)) = atomic
                && sig.parameters.len() == 2
            {
                sig.parameters.first().and_then(|p| p.get_type_signature()).map(|t| t.get_id())
            } else {
                None
            }
        })
    } else {
        None
    };

    let mut kept_one = false;
    parameter_type.types.to_mut().retain(|atomic| {
        let TAtomic::Callable(TCallable::Signature(sig)) = atomic else {
            return true;
        };

        if sig.parameters.len() != expected_params {
            return false;
        }

        if expected_params == 2 {
            return if kept_one {
                false
            } else {
                kept_one = true;
                true
            };
        }

        let is_value = sig.parameters.first().and_then(|p| p.get_type_signature()).map(|t| t.get_id()) == value_type_id;

        let want_value = mode != 2;
        if is_value == want_value && !kept_one {
            kept_one = true;
            true
        } else {
            false
        }
    });
}

fn is_array_map(target: &InvocationTarget<'_>) -> bool {
    target.get_function_like_identifier().is_some_and(
        |id| matches!(id, FunctionLikeIdentifier::Function(name) if name.as_bytes().eq_ignore_ascii_case(b"array_map")),
    )
}

fn place_array_map_callback_parameters(
    codebase: &CodebaseMetadata,
    target: &InvocationTarget<'_>,
    parameter_type: &mut TUnion,
    analyzed_argument_types: &[Option<(Rc<TUnion>, Span)>],
) {
    if analyzed_argument_types.len() < 3 || !is_array_map(target) {
        return;
    }

    let values: Vec<_> = analyzed_argument_types[2..]
        .iter()
        .map(|argument| {
            Arc::new(
                argument.as_ref().and_then(|(array, _)| get_array_values(array, codebase)).unwrap_or_else(get_mixed),
            )
        })
        .collect();

    for atomic in parameter_type.types.to_mut() {
        if let TAtomic::Callable(TCallable::Signature(signature)) = atomic
            && let [_, rest] = signature.parameters.as_slice()
        {
            let rest = rest.clone();

            signature.parameters.truncate(1);
            signature
                .parameters
                .extend(values.iter().map(|value| rest.clone().with_type_signature(Some(Arc::clone(value)))));
        }
    }
}

/// `array_map()` passes `null` for the missing values of the shorter arrays.
fn pad_array_map_callback_type(
    target: &InvocationTarget<'_>,
    parameter_type: &mut TUnion,
    analyzed_argument_types: &[Option<(Rc<TUnion>, Span)>],
    certain_only: bool,
) {
    if analyzed_argument_types.len() < 3 || !is_array_map(target) {
        return;
    }

    let arrays: Vec<_> =
        analyzed_argument_types[1..].iter().map(|argument| argument.as_ref().map(|(array, _)| &**array)).collect();

    for atomic in parameter_type.types.to_mut() {
        if let TAtomic::Callable(TCallable::Signature(signature)) = atomic {
            let values = signature.get_parameters_mut().iter_mut().map(TCallableParameter::get_type_signature_mut);

            pad_values_of_shorter_arrays(&arrays, values, certain_only);
            if certain_only && let Some(return_type) = signature.get_return_type_mut() {
                *return_type = get_mixed();
            }
        }
    }
}

pub(crate) fn pad_values_of_shorter_arrays<'ty>(
    arrays: &[Option<&TUnion>],
    values: impl Iterator<Item = Option<&'ty mut TUnion>>,
    certain_only: bool,
) {
    let sizes: Vec<_> = arrays
        .iter()
        .map(|array| array.map_or((0, None), |array| (minimum_unpacked_count(array), get_maximum_array_size(array))))
        .collect();

    let longest = sizes.iter().try_fold(0, |longest: usize, (_, maximum)| maximum.map(|size| longest.max(size)));
    if longest == Some(0) {
        return;
    }

    let least = sizes.iter().map(|(minimum, _)| *minimum).max().unwrap_or(0).max(1);
    let length = longest.filter(|_| !certain_only).unwrap_or(least);

    for (value, (_, maximum)) in values.zip(&sizes) {
        if let (Some(value), Some(maximum)) = (value, *maximum)
            && maximum < length
        {
            *value = if maximum == 0 { get_null() } else { std::mem::replace(value, get_mixed()).as_nullable() };
        }
    }
}

pub(crate) fn get_array_values(array_type: &TUnion, codebase: &CodebaseMetadata) -> Option<TUnion> {
    array_type.types.iter().try_fold(None, |values: Option<TUnion>, atomic| match atomic {
        TAtomic::Array(array) => {
            Some(Some(add_optional_union_type(get_array_parameters(array, codebase).1, values.as_ref(), codebase)))
        }
        _ => None,
    })?
}

pub(crate) fn get_maximum_array_size(array_type: &TUnion) -> Option<usize> {
    array_type.types.iter().try_fold(0, |longest, atomic| {
        let TAtomic::Array(array) = atomic else {
            return None;
        };

        let size = match array {
            _ if array.is_empty() => 0,
            TArray::List(list) if list.element_type.is_never() => list.known_elements.as_ref()?.len(),
            TArray::Keyed(keyed) if keyed.parameters.is_none() => keyed.known_items.as_ref()?.len(),
            _ => return None,
        };

        Some(longest.max(size))
    })
}

fn filter_array_map_callback_type(target: &InvocationTarget<'_>, parameter_type: &mut TUnion, argument_count: usize) {
    if !is_array_map(target) {
        return;
    }

    let parameter_count = if argument_count == 2 { 1 } else { 2 };
    parameter_type.types.to_mut().retain(|atomic| {
        !matches!(atomic, TAtomic::Callable(TCallable::Signature(signature)) if signature.parameters.len() != parameter_count)
    });
}

/// In `callable(I, V): I` the parameter typed like the return is an accumulator: its first value
/// is not its type on later calls, so the closure keeps its own declared type for it.
fn drop_accumulator_parameter_hints(base_parameter_type: &TUnion, parameter_type: &mut TUnion) {
    for (base_atomic, atomic) in base_parameter_type.types.iter().zip(parameter_type.types.to_mut().iter_mut()) {
        let (
            TAtomic::Callable(TCallable::Signature(base_signature)),
            TAtomic::Callable(TCallable::Signature(signature)),
        ) = (base_atomic, atomic)
        else {
            continue;
        };

        let Some(base_return_type) = base_signature.get_return_type() else {
            continue;
        };

        if !base_return_type.is_single() || !matches!(base_return_type.get_single(), TAtomic::GenericParameter(_)) {
            continue;
        }

        for (index, base_parameter) in base_signature.get_parameters().iter().enumerate() {
            if base_parameter.get_type_signature() == Some(base_return_type)
                && let Some(parameter) = signature.get_parameters_mut().get_mut(index)
            {
                *parameter = parameter.clone().with_type_signature(None);
            }
        }
    }
}

/// Whether the target is a native that passes the named arguments its variadic collects on to the code it calls.
fn forwards_named_arguments(target: &InvocationTarget<'_>) -> bool {
    match target.get_function_like_identifier() {
        Some(FunctionLikeIdentifier::Function(name)) => {
            name.as_bytes().eq_ignore_ascii_case(b"call_user_func")
                || name.as_bytes().eq_ignore_ascii_case(b"forward_static_call")
        }
        Some(FunctionLikeIdentifier::Method(class_name, method_name)) => {
            let is = |class: &[u8], method: &[u8]| {
                class_name.as_bytes().eq_ignore_ascii_case(class) && method_name.as_bytes().eq_ignore_ascii_case(method)
            };

            is(b"ReflectionClass", b"newInstance")
                || is(b"ReflectionMethod", b"invoke")
                || is(b"ReflectionFunction", b"invoke")
                || is(b"Fiber", b"start")
                || is(b"Closure", b"call")
        }
        _ => false,
    }
}

/// Reports an unpacked array whose keys may be strings, passed to a native variadic that takes no unknown named arguments.
fn report_unpacked_string_keys<A>(
    context: &mut Context<'_, '_, A>,
    argument_type: &TUnion,
    argument_expression: &Expression<'_>,
    target: &InvocationTarget<'_>,
    fills_fixed_parameters: bool,
) where
    A: Arena,
{
    fn may_be_string(key: &TAtomic) -> bool {
        match key {
            TAtomic::GenericParameter(parameter) => parameter.constraint.types.iter().any(may_be_string),
            _ => key.is_any_string() || key.is_array_key() || key.is_mixed(),
        }
    }

    if argument_type.is_never() {
        return;
    }

    let key_types = argument_type.types.iter().map(|atomic| match atomic {
        TAtomic::Array(TArray::Keyed(keyed)) => keyed.get_generic_parameters().map(|(key_type, _)| key_type),
        _ => None,
    });

    let all_strings = key_types.clone().all(|key_type| key_type.is_some_and(TUnion::is_any_string));
    if all_strings && target.get_function_like_metadata().is_some_and(|m| m.flags.forbids_named_arguments()) {
        return;
    }

    let (code, issue) = if fills_fixed_parameters && all_strings {
        (IssueCode::InvalidNamedArgument, Issue::error("Unpacked array passes its string keys as named arguments."))
    } else if key_types.flatten().any(|key_type| key_type.types.iter().any(may_be_string)) {
        (
            IssueCode::PossiblyInvalidNamedArgument,
            Issue::warning("Unpacked array may pass string keys as named arguments."),
        )
    } else {
        return;
    };

    let target_name = target.guess_name(context);
    context.collector.report_with_code(
        code,
        issue
            .with_annotation(
                Annotation::primary(argument_expression.span()).with_message(format!(
                    "This array has type `{}`",
                    argument_type.get_id()
                )),
            )
            .with_note(format!(
                "PHP passes string keys of an unpacked array as named arguments, and `{target_name}` accepts none here: it throws an `ArgumentCountError` for any such key."
            ))
            .with_help("Unpack a list instead, for example `...array_values($array)`."),
    );
}
