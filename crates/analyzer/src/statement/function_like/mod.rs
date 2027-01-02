use mago_allocator::Arena;
use std::borrow::Cow;
use std::rc::Rc;
use std::sync::Arc;

use foldhash::HashMap;

use mago_word::Word;
use mago_word::concat_word;
use mago_word::word;

use mago_codex::context::ScopeContext;
use mago_codex::identifier::function_like::FunctionLikeIdentifier;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::function_like::FunctionLikeMetadata;
use mago_codex::metadata::parameter::FunctionLikeParameterMetadata;
use mago_codex::metadata::property_hook::PropertyHookMetadata;
use mago_codex::metadata::ttype::TypeMetadata;
use mago_codex::misc::GenericParent;
use mago_codex::ttype::TType;
use mago_codex::ttype::TypeRef;
use mago_codex::ttype::add_optional_union_type;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::callable::TCallable;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::object::r#enum::TEnum;
use mago_codex::ttype::atomic::object::named::TNamedObject;
use mago_codex::ttype::atomic::reference::TReference;
use mago_codex::ttype::atomic::reference::TReferenceMemberSelector;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::atomic_comparator;
use mago_codex::ttype::comparator::union_comparator;
use mago_codex::ttype::expander;
use mago_codex::ttype::expander::StaticClassType;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::expander::contains_parameter_variable;
use mago_codex::ttype::expander::get_signature_of_function_like_metadata;
use mago_codex::ttype::get_arraykey;
use mago_codex::ttype::get_keyed_array;
use mago_codex::ttype::get_list;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_null;
use mago_codex::ttype::get_void;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::wrap_atomic;
use mago_php_version::feature::Feature;
use mago_phpdoc_syntax::PHPDocParser;
use mago_phpdoc_syntax::cst::TagValue;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::comments::docblock::PrecedingDocblocks;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionLikeParameterList;
use mago_syntax::cst::Node;
use mago_syntax::cst::Statement;
use mago_text_edit::Safety;
use mago_text_edit::TextEdit;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block::ReferenceConstraint;
use crate::context::block::ReferenceConstraintSource;
use crate::error::AnalysisError;
use crate::invocation::arguments::holds_closure;
use crate::invocation::arguments::register_closure_hints;
use crate::resolver::property::get_trait_user;
use crate::resolver::property::localize_property_type;
use crate::resolver::property::resolve_declared_property;
use crate::statement::analyze_statements;
use crate::statement::attributes::AttributeTarget;
use crate::statement::attributes::analyze_attributes;
use crate::statement::class_like::property::analyze_property_hook;
use crate::statement::function_like::purity::PurityChecker;
use crate::statement::r#return::handle_return_value;
use crate::statement::r#static::add_captured_types;
use crate::statement::r#static::infer_static_local_types;
use crate::utils::docblock::report_docblock_type_mismatch;
use crate::utils::exception::get_throw_type_object_names;
use crate::utils::expected_type::infer_for_expected_type;
use crate::utils::expression::get_variable_id;
use crate::utils::template::check_template_arguments;
use crate::utils::template::check_template_definitions;

pub mod function;
mod purity;
pub mod unused_parameter;

#[derive(Debug, Clone, Copy)]
pub enum FunctionLikeBody<'ast, 'arena> {
    Statements(&'ast [Statement<'arena>], Span),
    Expression(&'ast Expression<'arena>),
}

impl HasSpan for FunctionLikeBody<'_, '_> {
    fn span(&self) -> Span {
        match self {
            FunctionLikeBody::Statements(_, span) => *span,
            FunctionLikeBody::Expression(expr) => expr.span(),
        }
    }
}

pub fn resolve_closure_like_type<A>(
    context: &Context<'_, '_, A>,
    closure_span: Span,
    function_metadata: &FunctionLikeMetadata,
    scope: &ScopeContext<'_>,
    inner_has_returned: bool,
    inner_artifacts: AnalysisArtifacts,
    captures_by_reference: bool,
) -> TUnion
where
    A: Arena,
{
    let function_identifier = FunctionLikeIdentifier::for_closure(context.source_file, closure_span);

    let mut signature = get_signature_of_function_like_metadata(
        &function_identifier,
        function_metadata,
        context.codebase,
        &TypeExpansionOptions {
            self_class: scope.get_class_like_name(),
            static_class_type: scope.get_class_like_name().map_or(StaticClassType::None, StaticClassType::Name),
            ..Default::default()
        },
    )
    .with_pure_body(inner_artifacts.has_pure_body && !captures_by_reference);

    if function_metadata.template_types.is_empty()
        && !function_metadata
            .return_type_metadata
            .as_ref()
            .is_some_and(|ty| contains_parameter_variable(&ty.type_union))
    {
        if function_metadata.flags.has_yield() && function_metadata.return_type_metadata.is_none() {
            let mut key_type = None;
            for k in inner_artifacts.inferred_yield_key_types {
                key_type = Some(add_optional_union_type(k, key_type.as_ref(), context.codebase));
            }

            let mut value_type = None;
            for v in inner_artifacts.inferred_yield_value_types {
                value_type = Some(add_optional_union_type(v, value_type.as_ref(), context.codebase));
            }

            let mut return_type = None;
            for r in inner_artifacts.inferred_return_types {
                return_type = Some(add_optional_union_type((*r).clone(), return_type.as_ref(), context.codebase));
            }

            let end_is_reachable = !inner_has_returned || inner_artifacts.has_bare_return;
            let return_type = match return_type {
                Some(return_type) if end_is_reachable => {
                    Some(add_optional_union_type(get_null(), Some(&return_type), context.codebase))
                }
                None if !end_is_reachable => Some(get_never()),
                return_type => return_type,
            };

            let generator = TNamedObject::new_with_type_parameters(
                word("Generator"),
                Some(vec![
                    key_type.unwrap_or_else(get_never),
                    value_type.unwrap_or_else(get_never),
                    get_mixed(),
                    return_type.unwrap_or_else(get_void),
                ]),
            );

            signature.return_type = Some(Arc::new(TUnion::from_atomic(TAtomic::Object(TObject::Named(generator)))));
        } else if !function_metadata.flags.has_yield() {
            let mut inferred_return_type = None;
            for inferred_return in inner_artifacts.inferred_return_types {
                inferred_return_type = Some(add_optional_union_type(
                    (*inferred_return).clone(),
                    inferred_return_type.as_ref(),
                    context.codebase,
                ));
            }

            if let Some(mut inferred_return_type) = inferred_return_type {
                if function_metadata.return_type_metadata.is_none()
                    && (!inner_has_returned || inner_artifacts.has_bare_return)
                {
                    inferred_return_type = inferred_return_type.as_nullable();
                }

                let fits_declared = function_metadata.return_type_metadata.is_none()
                    || !captures_by_reference
                        && signature.return_type.as_deref().is_none_or(|declared| {
                            !(declared.has_float()
                                && !declared.types.iter().any(TAtomic::is_int)
                                && inferred_return_type.types.iter().any(TAtomic::is_int))
                                && union_comparator::is_contained(context.codebase, &inferred_return_type, declared)
                        });

                if fits_declared {
                    signature.return_type = Some(Arc::new(inferred_return_type));
                }
            } else if inner_has_returned && !inner_artifacts.has_bare_return {
                signature.return_type = Some(Arc::new(get_never()));
            } else {
                signature.return_type = Some(Arc::new(get_void()));
            }
        }
    }

    TUnion::from_atomic(TAtomic::Callable(TCallable::Signature(signature)))
}

pub fn analyze_function_like<'ctx, 'ast, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    parent_artifacts: &mut AnalysisArtifacts,
    block_context: &mut BlockContext<'ctx>,
    function_like_metadata: &'ctx FunctionLikeMetadata,
    parameter_list: &'ast FunctionLikeParameterList<'arena>,
    body: FunctionLikeBody<'ast, 'arena>,
    inferred_parameter_types: Option<HashMap<usize, TUnion>>,
    inferred_return_type: Option<TUnion>,
) -> Result<AnalysisArtifacts, AnalysisError>
where
    A: Arena,
{
    let mut previous_type_resolution_context = std::mem::replace(
        &mut context.type_resolution_context,
        function_like_metadata.type_resolution_context.clone().unwrap_or_default(),
    );

    let mut artifacts = AnalysisArtifacts::new()
        .with_retained_expression_types(parent_artifacts.should_retain_completed_expression_types())
        .with_variable_definedness_targets(parent_artifacts.variable_definedness_targets())
        .with_editor_artifacts(parent_artifacts.editor.is_some());
    artifacts.expected_return_type = inferred_return_type;

    check_function_like_types(context, function_like_metadata, block_context.scope.get_class_like_name());

    if let Some(return_type) = &function_like_metadata.return_type_metadata {
        add_symbol_references(&return_type.type_union, &block_context.scope, &mut artifacts);

        // Only check native declaration if effective type is from docblock (to avoid duplicates)
        if return_type.from_docblock
            && let Some(native_return) = &function_like_metadata.return_type_declaration_metadata
        {
            add_symbol_references(&native_return.type_union, &block_context.scope, &mut artifacts);
        }
    }

    if let Some(effective_return) = &function_like_metadata.return_type_metadata
        && effective_return.from_docblock
        && !effective_return.inferred
        && let Some(native_return) = &function_like_metadata.return_type_declaration_metadata
    {
        let expanded_docblock =
            expand_type_metadata_with(context, block_context, &mut artifacts, false, effective_return, true);
        let expanded_native =
            expand_type_metadata_with(context, block_context, &mut artifacts, false, native_return, true);

        let mut docblock_atomics = Vec::with_capacity(expanded_docblock.types.len());
        flatten_template_conditionals(context.codebase, &expanded_docblock, &mut docblock_atomics);

        if !union_comparator::is_contained_by_with_erased_template_arguments(
            context.codebase,
            &expanded_docblock.clone_with_types(docblock_atomics),
            &expanded_native,
            &mut ComparisonResult::default(),
        ) {
            report_docblock_return_type_mismatch(context, effective_return, native_return);
        }
    }

    let is_anonymous = function_like_metadata.kind.is_closure() || function_like_metadata.kind.is_arrow_function();
    let captured: Vec<Word> = if is_anonymous { block_context.locals.keys().copied().collect() } else { Vec::new() };

    add_parameter_types_to_context(
        context,
        block_context,
        &mut artifacts,
        function_like_metadata,
        parameter_list,
        inferred_parameter_types,
    )?;

    if !block_context.scope.is_static()
        && let Some(class_like_metadata) = block_context.scope.get_class_like()
    {
        block_context.locals.entry(Word::from("$this")).or_insert_with(|| {
            Rc::new(wrap_atomic(TAtomic::Object(get_this_type(
                context,
                class_like_metadata,
                Some(function_like_metadata),
                &mut Vec::new(),
            ))))
        });
    }

    if let FunctionLikeBody::Statements(statements, _) = body {
        for statement in statements {
            let Statement::Global(global) = statement else {
                if statement.is_noop() {
                    continue;
                }
                break;
            };

            for variable in &global.variables {
                if let Some(var_id) = get_variable_id(variable) {
                    block_context.conditionally_referenced_variable_ids.insert(Word::from(var_id));
                }
            }
        }
    }

    if let Some(calling_class) = block_context.scope.get_class_like_name()
        && let Some(class_like_metadata) = context.codebase.get_class_like(calling_class.as_bytes())
    {
        add_properties_to_context(context, block_context, class_like_metadata, Some(function_like_metadata))?;
    }

    if !function_like_metadata.flags.is_unchecked() {
        match body {
            FunctionLikeBody::Statements(statements, _) => {
                artifacts.static_local_types =
                    infer_static_local_types(context, block_context, &artifacts, statements)?;
                if let Some(static_local_types) = &artifacts.static_local_types {
                    add_captured_types(context, block_context, static_local_types);
                }

                let inferred_types = artifacts.static_local_types.clone();
                analyze_statements(statements, context, block_context, &mut artifacts)?;
                artifacts.static_local_types = inferred_types;
            }
            FunctionLikeBody::Expression(value) => {
                block_context.flags.set_inside_return(true);
                hint_returned_closure(context, block_context, &mut artifacts, value);
                value.analyze(context, block_context, &mut artifacts)?;
                block_context.flags.set_inside_return(false);
                block_context.conditionally_referenced_variable_ids.clear();

                let value_type =
                    artifacts.get_rc_expression_type(value).cloned().unwrap_or_else(|| Rc::new(get_mixed()));

                handle_return_value(context, block_context, &mut artifacts, Some(value), value_type, value.span());
            }
        }
    }

    if let Some(function_metadata) = block_context.scope.get_function_like()
        && !block_context.flags.has_returned()
        && let Some(return_type) = &function_metadata.return_type_metadata
        && !return_type.type_union.types.iter().any(TAtomic::is_void)
        && !function_like_metadata.flags.has_yield()
        && !function_like_metadata
            .return_type_declaration_metadata
            .as_ref()
            .is_some_and(|d| d.type_union.is_void() && !return_type.type_union.is_never())
    {
        let expanded_type =
            expand_type_metadata(context, block_context, &mut artifacts, function_like_metadata, return_type);

        let may_return_nothing = function_like_metadata.return_type_declaration_metadata.is_none()
            && (expanded_type.has_null() || expanded_type.has_nullable_mixed());

        // A conditional return type whose branches are all `void`/`never` erases to `void`, which
        // the check above cannot see through since it only sees the unexpanded conditional.
        if !expanded_type.is_void() && !may_return_nothing {
            let expected_return_type_id = expanded_type.get_id();

            let help_message = if expanded_type.is_nullable() {
                "Ensure all code paths end with a `return` statement. You may need to add `return null;` to the paths that currently don't return a value.".to_string()
            } else {
                format!(
                    "Add a `return` statement that provides a value of type '{expected_return_type_id}' to all paths, or change the function's return type to '{expected_return_type_id}|null' and return `null` explicitly."
                )
            };

            context.collector.report_with_code(
                IssueCode::MissingReturnStatement,
                Issue::error(format!("Missing return statement in function `{}`", function_metadata.original_name))
                    .with_annotation(
                        Annotation::primary(function_metadata.name_span.unwrap_or(function_metadata.span))
                            .with_message(format!(
                                "This function is declared to return '{expected_return_type_id}'..."
                            )),
                    )
                    .with_annotation(
                        Annotation::secondary(body.span())
                            .with_message("...but this path can exit without returning a value."),
                    )
                    .with_note("A function that does not explicitly return a value will implicitly return `null`.")
                    .with_help(help_message),
            );
        }
    }

    if function_like_metadata.flags.has_yield()
        && !block_context.flags.has_returned()
        && let Some(return_type) = &function_like_metadata.return_type_metadata
    {
        let expanded_type =
            expand_type_metadata(context, block_context, &mut artifacts, function_like_metadata, return_type);

        if let [TAtomic::Object(TObject::Named(generator))] = expanded_type.types.as_ref()
            && generator.name.as_bytes().eq_ignore_ascii_case(b"Generator")
            && let Some([_, _, _, generator_return]) = generator.get_type_parameters()
            && !generator_return.accepts_null()
            && !generator_return.is_mixed()
            && !generator_return.is_never()
            && !generator_return.is_void()
        {
            let name = function_like_metadata.original_name;
            context.collector.report_with_code(
                IssueCode::MissingReturnStatement,
                Issue::error(format!("Missing return statement in generator `{name}`"))
                    .with_annotation(
                        Annotation::primary(function_like_metadata.name_span.unwrap_or(function_like_metadata.span))
                            .with_message(format!(
                                "This generator is declared to return '{}'...",
                                generator_return.get_id()
                            )),
                    )
                    .with_annotation(
                        Annotation::secondary(body.span()).with_message("...but this path can end without a `return`."),
                    )
                    .with_note("A generator that ends without `return` gives `null` from `getReturn()`.")
                    .with_help("Return a value on every path, or make the generator's return type nullable."),
            );
        }
    }

    if is_anonymous && !function_like_metadata.parameters.iter().any(|parameter| parameter.flags.is_by_reference()) {
        let checker = PurityChecker {
            context,
            artifacts: &artifacts,
            class_name: block_context.scope.get_class_like_name(),
            captured: &captured,
        };

        artifacts.has_pure_body = checker.is_pure(match body {
            FunctionLikeBody::Statements(statements, _) => statements.iter().map(Node::Statement).collect(),
            FunctionLikeBody::Expression(expression) => vec![Node::Expression(expression)],
        });
    }

    check_return_type_width(context, block_context, &mut artifacts, function_like_metadata);
    let class_like_metadata = block_context.scope.get_class_like().filter(|_| function_like_metadata.kind.is_method());
    check_thrown_types(
        context,
        block_context,
        &mut artifacts,
        ThrowingScope::FunctionLike(class_like_metadata, function_like_metadata),
    );

    std::mem::swap(&mut context.type_resolution_context, &mut previous_type_resolution_context);
    let expression_types = std::mem::take(&mut artifacts.expression_types);
    if parent_artifacts.should_retain_completed_expression_types() {
        parent_artifacts.extend_expression_types(expression_types);
    }
    parent_artifacts.variable_definedness.extend(std::mem::take(&mut artifacts.variable_definedness));
    parent_artifacts.resolved_method_calls.append(&mut artifacts.resolved_method_calls);
    if let Some(editor) = &mut parent_artifacts.editor
        && let Some(child) = artifacts.editor.take()
    {
        editor.methods.extend(child.methods);
        editor.members.extend(child.members);
    }
    parent_artifacts.symbol_references.extend(std::mem::take(&mut artifacts.symbol_references));
    parent_artifacts.pending_readonly_property_writes.append(&mut artifacts.pending_readonly_property_writes);
    parent_artifacts.constructor_returns.extend(std::mem::take(&mut artifacts.constructor_returns));

    Ok(artifacts)
}

fn add_parameter_types_to_context<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    function_like_metadata: &'ctx FunctionLikeMetadata,
    parameter_list: &FunctionLikeParameterList<'arena>,
    mut inferred_parameter_types: Option<HashMap<usize, TUnion>>,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let is_overriding_method = function_like_metadata.kind.is_method()
        && block_context.scope.get_class_like_name().is_some_and(|class_name| {
            context.codebase.method_is_overriding(class_name.as_bytes(), function_like_metadata.name.as_bytes())
        });

    for (i, parameter_metadata) in function_like_metadata.parameters.iter().enumerate() {
        let parameter_variable_str = parameter_metadata.get_name().0;

        let declared_parameter_type = if let Some(parameter_type) = parameter_metadata.get_type_metadata() {
            let effective_type =
                expand_type_metadata(context, block_context, artifacts, function_like_metadata, parameter_type);
            let mut narrows_native_type = parameter_type.from_docblock;

            if parameter_type.from_docblock
                && !parameter_type.inferred
                && let Some(native_type) = parameter_metadata.get_type_declaration_metadata()
            {
                let expanded_native =
                    expand_type_metadata(context, block_context, artifacts, function_like_metadata, native_type);

                narrows_native_type = effective_type != expanded_native;

                let is_compatible = union_comparator::is_contained_by_with_erased_template_arguments(
                    context.codebase,
                    &effective_type,
                    &expanded_native,
                    &mut ComparisonResult::default(),
                );

                if !is_compatible {
                    let subject = format!("parameter `{}`", parameter_metadata.name.0);

                    report_docblock_type_mismatch(context, &subject, &effective_type, parameter_type.span, native_type);
                } else if !is_overriding_method
                    && !effective_type.has_template_types()
                    && !expanded_native.has_template_types()
                    && !expanded_native
                        .any_child_node(|node| matches!(node, TypeRef::Union(union) if union.from_template_fallback()))
                {
                    let dropped: Vec<&TAtomic> = expanded_native
                        .types
                        .iter()
                        .filter(|native_atomic| {
                            !effective_type.types.iter().any(|docblock_atomic| {
                                atomic_comparator::is_contained(context.codebase, native_atomic, docblock_atomic)
                                    || atomic_comparator::is_contained(context.codebase, docblock_atomic, native_atomic)
                            })
                        })
                        .collect();

                    if !dropped.is_empty() {
                        let docblock_type_str = effective_type.get_id();
                        let native_type_str = expanded_native.get_id();
                        let param_name = parameter_metadata.name.0;
                        let dropped_list =
                            dropped.iter().map(|a| a.get_id().to_string()).collect::<Vec<_>>().join("`, `");

                        let issue = Issue::error(format!(
                            "Docblock type `{docblock_type_str}` for parameter `{param_name}` drops part of native type `{native_type_str}`."
                        ))
                            .with_annotation(
                                Annotation::primary(native_type.span)
                                    .with_message(format!("Native type accepts `{native_type_str}`, including `{dropped_list}`...")),
                            )
                            .with_annotation(
                                Annotation::secondary(parameter_type.span)
                                    .with_message(format!("...but docblock only covers `{docblock_type_str}`")),
                            )
                            .with_note("Callers can still pass values of the excluded branches.")
                            .with_note("The docblock tells the analyzer those branches are impossible.")
                            .with_note("Narrowing checks can then collapse to `never` in the body.")
                            .with_help(format!(
                                "Widen the docblock to `{native_type_str}`, or tighten the native type."
                            ))
                        ;

                        context.collector.report_with_code(IssueCode::DocblockParameterNarrowing, issue);
                    }
                }
            }

            effective_type.with_from_docblock(narrows_native_type)
        } else {
            get_mixed()
        };

        // TODO(azjezz): consider comparing declared and inferred types instead
        // and choosing the more specific one, this current solution is a bit naive.
        let declared_type_is_specific = parameter_metadata.get_type_metadata().is_some_and(|tm| {
            let union = &tm.type_union;

            !union.is_vanilla_array()
                && !union.is_vanilla_mixed()
                && !matches!(
                    union.types.as_ref(),
                    [TAtomic::Iterable(iterable)] if iterable.key_type.is_vanilla_mixed()
                        && iterable.value_type.is_vanilla_mixed()
                        && iterable.intersection_types.is_none()
                )
        });

        let reference_type = (parameter_metadata.flags.is_by_reference()
            && parameter_metadata.get_type_metadata().is_some())
        .then(|| declared_parameter_type.clone());

        let mut final_parameter_type = if declared_type_is_specific {
            inferred_parameter_types
                .as_ref()
                .and_then(|inferred_map| inferred_map.get(&i))
                .filter(|_| {
                    parameter_metadata.get_type_metadata().is_some_and(|type_metadata| !type_metadata.from_docblock)
                })
                .and_then(|inferred_type| with_inferred_type_parameters(&declared_parameter_type, inferred_type))
                .unwrap_or(declared_parameter_type)
        } else if let Some(inferred_map) = inferred_parameter_types.as_mut()
            && let Some(inferred_type) = inferred_map.remove(&i).or_else(|| {
                inferred_map
                    .keys()
                    .all(|index| *index == usize::MAX || *index < i)
                    .then(|| inferred_map.get(&usize::MAX).cloned())
                    .flatten()
            })
            && !is_unresolved_template_with_mixed_bound(&inferred_type)
            && (parameter_metadata.get_type_metadata().is_none()
                || union_comparator::is_contained_by(
                    context.codebase,
                    &inferred_type,
                    &declared_parameter_type,
                    true,
                    true,
                    false,
                    &mut ComparisonResult::default(),
                ))
        {
            if parameter_metadata.get_type_metadata().is_some()
                && !declared_parameter_type.can_be_null()
                && inferred_type.is_nullable()
            {
                inferred_type.to_non_nullable()
            } else if parameter_metadata.get_type_metadata().is_none()
                && parameter_metadata.get_default_type().is_some_and(|default_type| default_type.type_union.is_null())
            {
                inferred_type.as_nullable()
            } else {
                inferred_type
            }
        } else {
            declared_parameter_type
        };

        if parameter_metadata.flags.is_by_reference() {
            final_parameter_type.set_by_reference(parameter_metadata.flags.is_by_reference());

            let constraint_type = parameter_metadata
                .out_type
                .as_ref()
                .map(|type_metadata| {
                    expand_type_metadata(context, block_context, artifacts, function_like_metadata, type_metadata)
                })
                .or(reference_type);

            block_context.by_reference_constraints.insert(
                parameter_variable_str,
                ReferenceConstraint::new(
                    parameter_metadata.span,
                    ReferenceConstraintSource::Parameter,
                    constraint_type.map(Rc::new),
                ),
            );
        }

        let Some(parameter_node) = parameter_list.parameters.get(i) else {
            continue;
        };

        analyze_attributes(
            context,
            block_context,
            artifacts,
            parameter_node.attribute_lists.as_slice(),
            if parameter_node.is_promoted_property() {
                AttributeTarget::PromotedProperty
            } else {
                AttributeTarget::Parameter
            },
        )?;

        if let Some(default_value) = parameter_node.default_value.as_ref() {
            default_value.value.analyze(context, block_context, artifacts)?;

            if !parameter_metadata.flags.is_variadic()
                && let Some(parameter_type_metadata) = parameter_metadata.get_type_metadata()
                && !parameter_type_metadata.type_union.is_mixed()
            {
                let expected_type = expand_type_metadata(
                    context,
                    block_context,
                    artifacts,
                    function_like_metadata,
                    parameter_type_metadata,
                );

                check_parameter_default_value(
                    context,
                    parameter_metadata,
                    &expected_type,
                    default_value.value,
                    artifacts,
                );
            }
        }

        let final_parameter_type = if parameter_metadata.flags.is_variadic() {
            if function_like_metadata.flags.forbids_named_arguments() {
                get_list(final_parameter_type).with_from_docblock(true)
            } else {
                get_keyed_array(get_arraykey(), final_parameter_type)
            }
        } else {
            final_parameter_type
        };

        block_context.locals.insert(parameter_variable_str, Rc::new(final_parameter_type));

        if parameter_node.is_promoted_property()
            && let Some(hook_list) = &parameter_node.hooks
        {
            let property_name = word(parameter_node.variable.name);
            for hook in &hook_list.hooks {
                analyze_property_hook(hook, property_name, context, block_context, artifacts)?;
            }
        }
    }

    Ok(())
}

fn with_inferred_type_parameters(declared: &TUnion, inferred: &TUnion) -> Option<TUnion> {
    if let [TAtomic::GenericParameter(parameter)] = inferred.types.as_ref()
        && let [TAtomic::Object(TObject::Named(declared_named))] = declared.types.as_ref()
        && parameter.constraint.types.iter().any(|atomic| {
            matches!(atomic, TAtomic::Object(TObject::Named(constraint)) if constraint.name.as_bytes().eq_ignore_ascii_case(declared_named.name.as_bytes()))
        })
    {
        return Some(inferred.clone());
    }

    let inferred_type_parameters = |named: &TNamedObject| {
        inferred.types.iter().find_map(|atomic| match atomic {
            TAtomic::Object(TObject::Named(inferred_named))
                if inferred_named.name.as_bytes().eq_ignore_ascii_case(named.name.as_bytes()) =>
            {
                inferred_named.type_parameters.as_ref()
            }
            _ => None,
        })
    };

    if !declared.types.iter().any(
        |atomic| matches!(atomic, TAtomic::Object(TObject::Named(named)) if inferred_type_parameters(named).is_some()),
    ) {
        return None;
    }

    Some(
        declared.clone_with_types(
            declared
                .types
                .iter()
                .map(|atomic| match atomic {
                    TAtomic::Object(TObject::Named(named)) => match inferred_type_parameters(named) {
                        Some(type_parameters) => TAtomic::Object(TObject::Named(TNamedObject {
                            type_parameters: Some(type_parameters.clone()),
                            ..named.clone()
                        })),
                        None => atomic.clone(),
                    },
                    _ => atomic.clone(),
                })
                .collect(),
        ),
    )
}

/// Checks if a type is a single unresolved template parameter with a mixed bound.
/// Such types shouldn't override explicit type hints as they provide no additional information.
fn is_unresolved_template_with_mixed_bound(union: &TUnion) -> bool {
    if union.types.len() != 1 {
        return false;
    }

    if let Some(TAtomic::GenericParameter(param)) = union.types.first() {
        param.constraint.is_mixed() || param.constraint.is_vanilla_mixed()
    } else {
        false
    }
}

fn expand_type_metadata<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    function_like_metadata: &FunctionLikeMetadata,
    type_metadata: &TypeMetadata,
) -> TUnion
where
    A: Arena,
{
    let function_is_final =
        function_like_metadata.method_metadata.as_ref().is_some_and(|method_metadata| method_metadata.is_final);

    expand_type_metadata_with(context, block_context, artifacts, function_is_final, type_metadata, false)
}

fn expand_type_metadata_with<'ctx, A>(
    context: &Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    function_is_final: bool,
    type_metadata: &TypeMetadata,
    signature_check: bool,
) -> TUnion
where
    A: Arena,
{
    add_symbol_references(&type_metadata.type_union, &block_context.scope, artifacts);

    let mut signature_union = type_metadata.type_union.clone();

    let calling_class = block_context.scope.get_class_like_name();

    expander::expand_union(
        context.codebase,
        &mut signature_union,
        &TypeExpansionOptions {
            self_class: calling_class,
            static_class_type: if let Some(calling_class) = calling_class {
                StaticClassType::Name(calling_class)
            } else {
                StaticClassType::None
            },
            function_is_final: !signature_check && function_is_final,
            preserve_template_conditionals: signature_check,
            ..Default::default()
        },
    );

    signature_union
}

fn flatten_template_conditionals(codebase: &CodebaseMetadata, union: &TUnion, atomics: &mut Vec<TAtomic>) {
    for atomic in union.types.iter() {
        let TAtomic::Conditional(conditional) = atomic else {
            atomics.push(atomic.clone());
            continue;
        };

        let narrowed = match conditional.subject.types.as_ref() {
            [TAtomic::GenericParameter(parameter)]
                if union_comparator::is_contained(codebase, &conditional.target, &parameter.constraint) =>
            {
                Some(parameter)
            }
            _ => None,
        };

        for (branch, narrows) in
            [(&conditional.then, !conditional.negated), (&conditional.otherwise, conditional.negated)]
        {
            let Some(parameter) = narrowed.filter(|_| narrows) else {
                flatten_template_conditionals(codebase, branch, atomics);
                continue;
            };

            let mut narrowed_types = Vec::with_capacity(branch.types.len());
            for atomic in branch.types.iter() {
                match atomic {
                    TAtomic::GenericParameter(branch_parameter)
                        if branch_parameter.parameter_name == parameter.parameter_name
                            && branch_parameter.defining_entity == parameter.defining_entity =>
                    {
                        narrowed_types.extend(conditional.target.types.iter().cloned());
                    }
                    _ => narrowed_types.push(atomic.clone()),
                }
            }

            flatten_template_conditionals(codebase, &branch.clone_with_types(narrowed_types), atomics);
        }
    }
}

pub(super) fn add_properties_to_context<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    class_like_metadata: &'ctx ClassLikeMetadata,
    function_like_metadata: Option<&'ctx FunctionLikeMetadata>,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let Some(calling_class) = block_context.scope.get_class_like_name() else {
        return Ok(());
    };

    let method_metadata = function_like_metadata.and_then(|metadata| metadata.method_metadata.as_ref());
    let function_is_final = method_metadata.is_some_and(|metadata| metadata.is_final);
    let cacheable = class_like_metadata.name == calling_class
        && method_metadata.is_none_or(|metadata| metadata.where_constraints.is_empty());
    let cache_key = (calling_class, function_is_final);
    if cacheable && let Some(property_types) = context.property_types.get(&cache_key) {
        for (expression_id, property_type) in property_types {
            if !block_context.scope.is_static() || !expression_id.as_bytes().starts_with(b"$this->") {
                block_context.locals.entry(*expression_id).or_insert_with(|| Rc::clone(property_type));
            }
        }

        return Ok(());
    }

    let mut property_types = cacheable.then(Vec::new);

    // Seed every property name reachable on this class: all real declarations, plus magic
    // `@property*` annotations for names without one.
    let property_names = class_like_metadata.declaring_property_ids.keys().chain(
        class_like_metadata
            .magic_property_ids
            .keys()
            .filter(|name| !class_like_metadata.declaring_property_ids.contains_key(name)),
    );

    for property_name in property_names {
        // These types seed `$this->prop`, i.e. internal access: the real property when it is
        // visible from within this class, the `@property*` annotation otherwise.
        let Some(resolution) = resolve_declared_property(
            context.codebase,
            class_like_metadata,
            *property_name,
            true, // `instance_access`
            Some(calling_class),
        ) else {
            return Err(AnalysisError::InternalError(
                format!(
                    "Could not load property metadata for `{property_name}` in class-like `{}`.",
                    class_like_metadata.name,
                ),
                class_like_metadata.span,
            ));
        };

        let property_metadata = resolution.property;
        let property_class_metadata = resolution.declaring_class;

        if !property_metadata.hooks.is_empty()
            && property_metadata.hooks.contains_key(&word(b"set"))
            && !property_metadata.hooks.contains_key(&word(b"get"))
        {
            continue;
        }

        let (mut property_type, from_docblock) = resolution.declared_type_borrowed(context.codebase);
        if let Some(trait_user) = get_trait_user(context.codebase, class_like_metadata.name, property_class_metadata)
            && property_type.types.iter().any(|atomic| matches!(atomic, TAtomic::Object(TObject::Named(named)) if named.name.as_bytes().eq_ignore_ascii_case(property_class_metadata.name.as_bytes())))
        {
            for atomic in property_type.to_mut().types.to_mut() {
                if let TAtomic::Object(TObject::Named(named)) = atomic
                    && named.name.as_bytes().eq_ignore_ascii_case(property_class_metadata.name.as_bytes())
                {
                    named.name = trait_user;
                }
            }
        }

        let property_name_bytes = property_name.as_bytes();
        let raw_property_name = property_name_bytes.trim_prefix(b"$");

        let expression_id = if property_metadata.flags.is_static() {
            concat_word!(class_like_metadata.name.as_bytes(), b"::$", raw_property_name)
        } else {
            let this_type = get_this_type(context, class_like_metadata, function_like_metadata, &mut Vec::new());

            property_type = Cow::Owned(localize_property_type(
                context,
                &property_type,
                this_type.get_type_parameters().unwrap_or_default(),
                class_like_metadata,
                property_class_metadata,
            ));

            concat_word!(b"$this->", raw_property_name)
        };

        let mut property_type = property_type.into_owned();

        if resolution.is_magic()
            || (property_metadata.type_declaration_metadata.is_some() && !property_metadata.flags.has_default())
        {
            property_type.set_possibly_undefined(true, None);
        }

        expander::expand_union(
            context.codebase,
            &mut property_type,
            &TypeExpansionOptions {
                self_class: Some(calling_class),
                static_class_type: StaticClassType::Name(calling_class),
                function_is_final,
                ..Default::default()
            },
        );

        let property_type = Rc::new(property_type.with_from_docblock(from_docblock));
        if !block_context.scope.is_static() || property_metadata.flags.is_static() {
            block_context.locals.entry(expression_id).or_insert_with(|| Rc::clone(&property_type));
        }

        if let Some(property_types) = &mut property_types {
            property_types.push((expression_id, property_type));
        }
    }

    if let Some(property_types) = property_types {
        context.property_types.insert(cache_key, property_types);
    }

    Ok(())
}

/// Constructs the `$this` type for instance methods/hooks.
///
/// This handles:
/// - Enum types (returns `TEnum`)
/// - Class template parameters (preserves generics)
/// - Required interfaces and parent classes (intersection types)
/// - Method-level where constraints (when `function_like_metadata` is provided)
pub fn get_this_type<A>(
    context: &Context<'_, '_, A>,
    class_like_metadata: &ClassLikeMetadata,
    function_like_metadata: Option<&FunctionLikeMetadata>,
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
            get_this_type(context, interface_metadata, function_like_metadata, requiring)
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
        let Some(parent_class_metadata) = context.codebase.get_class_like(required_class.as_bytes()) else {
            continue;
        };

        if requiring.contains(&parent_class_metadata.name) {
            continue;
        }

        let TObject::Named(mut parent_type) =
            get_this_type(context, parent_class_metadata, function_like_metadata, requiring)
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

    let mut type_parameters = vec![];
    for (template_name, template) in &class_like_metadata.template_types {
        // Check for method-level where constraints if function_like_metadata is provided
        if let Some(constraint) = function_like_metadata
            .and_then(|flm| flm.method_metadata.as_ref())
            .and_then(|method_metadata| method_metadata.where_constraints.get(template_name))
        {
            type_parameters.push(constraint.type_union.clone());
        } else {
            let defining_entity = &template.defining_entity;
            let constraint = &template.constraint;

            type_parameters.push(wrap_atomic(TAtomic::GenericParameter(TGenericParameter {
                parameter_name: *template_name,
                constraint: Arc::new(constraint.clone()),
                defining_entity: *defining_entity,
                intersection_types: None,
            })));
        }
    }

    TObject::Named(TNamedObject {
        name: class_like_metadata.original_name,
        type_parameters: if type_parameters.is_empty() { None } else { Some(type_parameters.into_boxed_slice()) },
        variances: None,
        is_static: true,
        is_this: true,
        intersection_types: if intersections.is_empty() { None } else { Some(Box::new(intersections)) },
        remapped_parameters: false,
    })
}

fn add_symbol_references(parameter_type: &TUnion, scope: &ScopeContext<'_>, artifacts: &mut AnalysisArtifacts) {
    let in_signature = !matches!(scope.get_function_like_identifier(), Some(FunctionLikeIdentifier::Closure(_)));
    parameter_type.any_child_node(|type_node| {
        let reference = match type_node {
            TypeRef::Atomic(TAtomic::Reference(TReference::Symbol { name, .. }))
            | TypeRef::Atomic(TAtomic::Object(TObject::Named(TNamedObject { name, .. })))
            | TypeRef::Atomic(TAtomic::Object(TObject::Enum(TEnum { name, .. })))
            | TypeRef::Atomic(TAtomic::Callable(TCallable::Alias(FunctionLikeIdentifier::Function(name)))) => {
                (name.to_ascii_lowercase(), mago_word::empty_word())
            }
            TypeRef::Atomic(TAtomic::Callable(TCallable::Alias(FunctionLikeIdentifier::Method(class, method)))) => {
                (class.to_ascii_lowercase(), method.to_ascii_lowercase())
            }
            _ => return false,
        };
        artifacts.symbol_references.add_reference(scope.get_reference_origin(), reference, in_signature);
        false
    });
}

/// Flags declared return types that are strictly wider than the union of every
/// value the body actually returns.
fn check_return_type_width<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    function_like_metadata: &'ctx FunctionLikeMetadata,
) where
    A: Arena,
{
    if !context.settings.find_overly_wide_return_types {
        return;
    }

    if function_like_metadata.flags.has_yield()
        || function_like_metadata.flags.is_abstract()
        || function_like_metadata.flags.is_unchecked()
    {
        return;
    }

    let Some(return_type_metadata) = function_like_metadata.return_type_metadata.as_ref() else {
        return;
    };

    let is_overriding_or_overridden_method = function_like_metadata.kind.is_method()
        && block_context.scope.get_class_like_name().is_some_and(|class_name| {
            context.codebase.method_is_overriding(class_name.as_bytes(), function_like_metadata.name.as_bytes())
                || is_overridden_by_descendant(context.codebase, class_name, function_like_metadata.name)
        });

    if is_overriding_or_overridden_method {
        return;
    }

    if artifacts.inferred_return_types.is_empty() {
        return;
    }

    let any_return_is_uninformative = artifacts.inferred_return_types.iter().any(|ret| {
        ret.is_mixed() || ret.is_never() || ret.is_void() || ret.has_template_types() || ret.is_generic_parameter()
    });

    if any_return_is_uninformative {
        return;
    }

    check_return_type_metadata_width(context, block_context, artifacts, function_like_metadata, return_type_metadata);

    // The effective (docblock) type and the native hint are separate declarations
    // with separate source spans, so each overly-wide one needs its own fix. When
    // a docblock overrides the return type, check the native hint too; without an
    // override `return_type_metadata` already *is* the native declaration, so this
    // would just be a duplicate check.
    if return_type_metadata.from_docblock
        && let Some(native_return_type_metadata) = function_like_metadata.return_type_declaration_metadata.as_ref()
    {
        check_return_type_metadata_width(
            context,
            block_context,
            artifacts,
            function_like_metadata,
            native_return_type_metadata,
        );
    }
}

fn is_overridden_by_descendant(codebase: &CodebaseMetadata, class_name: Word, method_name: Word) -> bool {
    let is_class = |name: &Word| name.as_bytes().eq_ignore_ascii_case(class_name.as_bytes());

    codebase.get_all_descendants(class_name.as_bytes()).iter().any(|descendant| {
        codebase.get_class_like(descendant.as_bytes()).is_some_and(|descendant| {
            descendant.declaring_method_ids.get(&method_name).is_some_and(|id| !is_class(&id.get_class_name()))
                && descendant
                    .overridden_method_ids
                    .get(&method_name)
                    .is_some_and(|parents| parents.keys().any(is_class))
        })
    })
}

fn check_return_type_metadata_width<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    function_like_metadata: &'ctx FunctionLikeMetadata,
    return_type_metadata: &TypeMetadata,
) where
    A: Arena,
{
    let declared = &return_type_metadata.type_union;
    if declared.is_mixed()
        || declared.is_void()
        || declared.is_never()
        || declared.has_template_types()
        || declared.is_generic_parameter()
    {
        return;
    }

    let expanded_declared =
        expand_type_metadata(context, block_context, artifacts, function_like_metadata, return_type_metadata);

    let any_inferred_matches = |declared_atomic: &TAtomic| -> bool {
        artifacts.inferred_return_types.iter().any(|ret| {
            ret.types.iter().any(|inferred_atomic| {
                atomic_comparator::is_contained(context.codebase, inferred_atomic, declared_atomic)
                    || atomic_comparator::is_contained(context.codebase, declared_atomic, inferred_atomic)
            })
        })
    };

    let inferred_fully_in_declared = artifacts.inferred_return_types.iter().all(|ret| {
        ret.types.iter().all(|inferred_atomic| {
            expanded_declared.types.iter().any(|declared_atomic| {
                atomic_comparator::is_contained(context.codebase, inferred_atomic, declared_atomic)
            })
        })
    });

    if !inferred_fully_in_declared {
        return;
    }

    let unused_atomics = expanded_declared
        .types
        .iter()
        .filter(|declared_atomic| !any_inferred_matches(declared_atomic))
        .filter(|declared_atomic| {
            !(return_type_metadata.from_docblock
                && declared_atomic.is_null()
                && function_like_metadata
                    .return_type_declaration_metadata
                    .as_ref()
                    .is_some_and(|n| n.type_union.has_null()))
        })
        .collect::<Vec<_>>();
    if unused_atomics.is_empty() {
        return;
    }

    let unused_list = unused_atomics.iter().map(|a| a.get_id().to_string()).collect::<Vec<_>>().join("`, `");

    let declared_str = expanded_declared.get_id();
    let return_span = return_type_metadata.span;
    let function_label = function_like_metadata.original_name;

    let narrowed_type_text = get_narrowed_return_type_text(context, return_span, &unused_atomics);

    let mut issue = Issue::help(format!(
        "Declared return type `{declared_str}` for `{function_label}` has unused branches: `{unused_list}`."
    ))
    .with_annotation(
        Annotation::primary(return_span)
            .with_message(format!("Declared as `{declared_str}`, but `{unused_list}` is never returned.")),
    )
    .with_annotation(
        Annotation::secondary(function_like_metadata.name_span.unwrap_or(function_like_metadata.span))
            .with_message("No path in this body produces that value."),
    )
    .with_note("A return type wider than the body produces is misleading.")
    .with_note("Callers must handle branches the function never actually returns.")
    .with_note("It can hide dead code paths meant to produce the missing variant.");

    issue = if let Some(narrowed_type_text) = &narrowed_type_text {
        issue.with_help(format!("Remove `{unused_list}` from the return type, giving `{narrowed_type_text}`."))
    } else {
        issue.with_help(format!("Remove `{unused_list}` from the return type, or add a branch that returns it."))
    };

    context.collector.propose_with_code(IssueCode::OverlyWideReturnType, issue, |edits| {
        if let Some(narrowed_type_text) = narrowed_type_text {
            edits.push(
                TextEdit::replace(return_span.to_range(), narrowed_type_text).with_safety(Safety::PotentiallyUnsafe),
            );
        }
    });
}

/// Attempts to compute replacement source text for `return_span` with the given
/// atomics removed from the union, by re-slicing the original declaration text
/// rather than re-rendering the type from scratch.
///
/// This preserves the author's original formatting (spacing, generic parameters,
/// docblock-only syntax, etc.) for the branches that remain, and only gives up
/// (returning `None`) when a branch we need to remove can't be unambiguously
/// located in the source text, e.g. because it's expressed differently than its
/// canonical id (a type alias, a differently-cased keyword, ...).
fn get_narrowed_return_type_text<A>(
    context: &Context<'_, '_, A>,
    return_span: Span,
    unused_atomics: &[&TAtomic],
) -> Option<String>
where
    A: Arena,
{
    let start = return_span.start_offset() as usize;
    let end = return_span.end_offset() as usize;
    let source_text = std::str::from_utf8(context.source_file.contents.get(start..end)?).ok()?;

    let (mut leading_nullable, rest) = match source_text.strip_prefix('?') {
        Some(rest) => (true, rest),
        None => (false, source_text),
    };

    let mut segments = split_top_level_union_members(rest);

    for atomic in unused_atomics {
        if atomic.is_null() {
            if leading_nullable {
                leading_nullable = false;
                continue;
            }

            let position = segments.iter().position(|segment| segment.trim().eq_ignore_ascii_case("null"))?;
            segments.remove(position);
        } else {
            let atomic_id = atomic.get_id().to_string();
            let position = segments.iter().position(|segment| segment_matches_atomic(segment.trim(), &atomic_id))?;
            segments.remove(position);
        }
    }

    if segments.is_empty() {
        // Everything but the implicit `null` from the `?` prefix was removed, so
        // the narrowed type is spelled `null` rather than a bare, invalid `?`.
        // If nothing at all remains, give up.
        return leading_nullable.then(|| "null".to_string());
    }

    let mut result = if leading_nullable { "?".to_string() } else { String::new() };
    result.push_str(&segments.iter().map(|segment| segment.trim()).collect::<Vec<_>>().join("|"));

    Some(result)
}

/// Whether a source-text `segment` denotes the same type as the canonical
/// `atomic_id`.
///
/// A bare collection keyword like `array` carries no generic parameters in the
/// source, whereas its canonical id always spells them out (bare `array` becomes
/// `array<array-key, mixed>`; the same goes for `iterable`). A native return type
/// hint can only ever be such a bare keyword, since native syntax has no generics
/// at all. So an unparameterized segment matches on its base keyword alone, while
/// anything the author did parameterize must still match verbatim (ignoring case).
fn segment_matches_atomic(segment: &str, atomic_id: &str) -> bool {
    if segment.eq_ignore_ascii_case(atomic_id) {
        return true;
    }

    let is_bare = !segment.contains(['<', '{', '(']);
    is_bare && segment.eq_ignore_ascii_case(base_keyword(atomic_id))
}

/// The leading type keyword of a canonical id, i.e. the part before any generic
/// parameters, shape body, or callable signature (`array<array-key, mixed>` -> `array`).
fn base_keyword(atomic_id: &str) -> &str {
    match atomic_id.find(['<', '{', '(']) {
        Some(index) => &atomic_id[..index],
        None => atomic_id,
    }
}

/// Splits a type hint's source text on top-level `|` characters, i.e. those not
/// nested inside generic parameters, shapes, or callable signatures.
fn split_top_level_union_members(text: &str) -> Vec<&str> {
    let mut segments = Vec::new();
    let mut depth: i32 = 0;
    let mut start = 0;
    for (i, ch) in text.char_indices() {
        match ch {
            '<' | '(' | '[' | '{' => depth += 1,
            '>' | ')' | ']' | '}' => depth -= 1,
            '|' if depth == 0 => {
                segments.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    segments.push(&text[start..]);
    segments
}

#[derive(Clone, Copy)]
pub(crate) enum ThrowingScope<'ctx> {
    FunctionLike(Option<&'ctx ClassLikeMetadata>, &'ctx FunctionLikeMetadata),
    PropertyHook(&'ctx ClassLikeMetadata, Word, &'ctx PropertyHookMetadata),
}

impl<'ctx> ThrowingScope<'ctx> {
    fn declared_types(self) -> &'ctx [TypeMetadata] {
        match self {
            Self::FunctionLike(_, function_like) => &function_like.thrown_types,
            Self::PropertyHook(_, _, hook) => &hook.thrown_types,
        }
    }

    fn expected_types(self, codebase: &'ctx CodebaseMetadata) -> &'ctx [TypeMetadata] {
        match self {
            Self::FunctionLike(class_like, function_like) => {
                codebase.get_function_like_thrown_types(class_like, function_like)
            }
            Self::PropertyHook(class_like, property_name, hook) => {
                codebase.get_property_hook_thrown_types(class_like, property_name, hook)
            }
        }
    }

    fn is_final(self) -> bool {
        matches!(self, Self::FunctionLike(_, function_like)
            if function_like.method_metadata.as_ref().is_some_and(|method_metadata| method_metadata.is_final))
    }

    fn span(self) -> Span {
        match self {
            Self::FunctionLike(_, function_like) => function_like.span,
            Self::PropertyHook(_, _, hook) => hook.span,
        }
    }

    fn kind(self) -> &'static str {
        match self {
            Self::FunctionLike(Some(_), _) => "method",
            Self::FunctionLike(None, _) => "function",
            Self::PropertyHook(..) => "hook",
        }
    }

    fn name(self) -> Word {
        match self {
            Self::FunctionLike(Some(class_like), function_like) => {
                concat_word!(&class_like.original_name, "::", &function_like.original_name)
            }
            Self::FunctionLike(None, function_like) => function_like.original_name,
            Self::PropertyHook(class_like, property_name, hook) => {
                concat_word!(&class_like.original_name, "::", &property_name, "::", &hook.name)
            }
        }
    }
}

pub(crate) fn check_thrown_types<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    scope: ThrowingScope<'ctx>,
) where
    A: Arena,
{
    if context.settings.find_overly_wide_throw_types {
        check_too_wide_throw_types(context, block_context, artifacts, scope);
    }

    if !context.settings.check_throws
        || (block_context.possibly_thrown_exceptions.is_empty()
            && block_context.possibly_thrown_generic_exceptions.is_empty())
    {
        return;
    }

    let expected_throw_types = scope
        .expected_types(context.codebase)
        .iter()
        .map(|thrown_type| {
            expand_type_metadata_with(context, block_context, artifacts, scope.is_final(), thrown_type, false)
        })
        .map(|thrown_type| TUnion::from_vec(thrown_type.types.iter().map(erase_throw_type_parameters).collect()))
        .collect::<Vec<_>>();

    report_unhandled_thrown_types(context, block_context, &expected_throw_types, scope);
}

fn report_unhandled_thrown_types<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    expected_throw_types: &[TUnion],
    scope: ThrowingScope<'ctx>,
) where
    A: Arena,
{
    let mut unhandled_thrown_exceptions = HashMap::<Word, Vec<Span>>::default();

    for (thrown_type, thrown_spans) in &block_context.possibly_thrown_exceptions {
        // Skip if exception is in unchecked lists
        if is_exception_unchecked(context, *thrown_type) {
            continue;
        }

        let thrown_type_union = TUnion::from_atomic(TAtomic::Object(TObject::new_named(*thrown_type)));

        let mut is_expected = false;
        for expected_type in expected_throw_types {
            if union_comparator::is_contained(context.codebase, &thrown_type_union, expected_type) {
                is_expected = true;
                break;
            }
        }

        if !is_expected {
            unhandled_thrown_exceptions.insert(*thrown_type, thrown_spans.iter().copied().collect());
        }
    }

    for generic_throw in &block_context.possibly_thrown_generic_exceptions {
        let is_expected = expected_throw_types
            .iter()
            .flat_map(|expected_type| expected_type.types.iter())
            .any(|expected_atomic| throw_atomic_is_contained_by(context, &generic_throw.atomic_type, expected_atomic));

        if is_expected {
            continue;
        }

        for object_name in &generic_throw.object_names {
            if is_exception_unchecked(context, *object_name) {
                continue;
            }

            let spans = unhandled_thrown_exceptions.entry(*object_name).or_default();
            if !spans.contains(&generic_throw.span) {
                spans.push(generic_throw.span);
            }
        }
    }

    if unhandled_thrown_exceptions.is_empty() {
        return;
    }

    let function_name = scope.name();
    let function_kind = scope.kind();

    // The types and their spans come from hash tables, so sort them to report the throw sites in source
    // order; pragmas are matched against the first primary annotation of each issue, in reporting order.
    let mut unhandled_thrown_exceptions: Vec<_> = unhandled_thrown_exceptions.into_iter().collect();
    for (_, thrown_spans) in &mut unhandled_thrown_exceptions {
        thrown_spans.sort_unstable();
    }
    unhandled_thrown_exceptions.sort_unstable_by(|(left, left_spans), (right, right_spans)| {
        left_spans.first().cmp(&right_spans.first()).then_with(|| left.as_bytes().cmp(right.as_bytes()))
    });

    for (thrown_type, thrown_spans) in unhandled_thrown_exceptions {
        let mut issue = Issue::error(format!("Potentially unhandled exception `{thrown_type}` in `{function_name}`."));

        for span in thrown_spans {
            issue = issue.with_annotation(Annotation::primary(span).with_message("Exception may be thrown here"));
        }

        issue = issue
            .with_annotation(
                Annotation::secondary(scope.span())
                    .with_message(format!("This {function_kind} does not declare that it throws `{thrown_type}`")),
            )
            .with_note(format!(
                "All possible exceptions must be caught or declared in a `@throws` tag in the {function_kind}'s docblock.",
            ))
            .with_help(format!(
                "You can add `@throws {thrown_type}` to the {function_kind}'s docblock or wrap the throwing code in a `try-catch` block."
            ));

        context.collector.report_with_code(IssueCode::UnhandledThrownType, issue);
    }
}

fn check_too_wide_throw_types<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    scope: ThrowingScope<'ctx>,
) where
    A: Arena,
{
    for declared_type in
        scope.declared_types().iter().filter(|thrown_type| thrown_type.from_docblock && !thrown_type.inferred)
    {
        let expanded_type =
            expand_type_metadata_with(context, block_context, artifacts, scope.is_final(), declared_type, false);

        for atomic_type in expanded_type.types.iter() {
            match atomic_type {
                TAtomic::Object(_) => {}
                TAtomic::GenericParameter(_) if atomic_type.extends_or_implements(context.codebase, b"Throwable") => {}
                _ => continue,
            }

            let exception_names = get_throw_type_object_names(context.codebase, atomic_type);
            if !exception_names.is_empty()
                && exception_names.iter().all(|exception_name| is_exception_unchecked(context, *exception_name))
            {
                continue;
            }

            let erased_atomic_type = erase_throw_type_parameters(atomic_type);
            let declared_exception = TUnion::from_atomic(erased_atomic_type);
            let is_thrown_by_name = block_context
                .possibly_thrown_exceptions
                .keys()
                .chain(block_context.possibly_thrown_exceptions_for_too_wide.keys())
                .any(|thrown_type| {
                    let thrown_exception = TUnion::from_atomic(TAtomic::Object(TObject::new_named(*thrown_type)));

                    union_comparator::is_contained(context.codebase, &thrown_exception, &declared_exception)
                });

            let is_thrown_as_generic = block_context
                .possibly_thrown_generic_exceptions
                .iter()
                .chain(block_context.possibly_thrown_generic_exceptions_for_too_wide.iter())
                .any(|generic_throw| {
                    if generic_throw.object_names.is_empty()
                        || generic_throw.object_names.iter().all(|name| is_exception_unchecked(context, *name))
                    {
                        return false;
                    }

                    throw_atomic_is_contained_by(context, &generic_throw.atomic_type, atomic_type)
                });

            let is_thrown = is_thrown_by_name || is_thrown_as_generic;

            if is_thrown {
                continue;
            }

            let exception_name = atomic_type.get_id();
            let issue =
                Issue::error(format!("Declared exception `{exception_name}` in `{}` is never thrown.", scope.name()))
                    .with_annotation(
                        Annotation::primary(declared_type.span)
                            .with_message(format!("`{exception_name}` is not thrown from this {}", scope.kind())),
                    )
                    .with_annotation(
                        Annotation::secondary(scope.span())
                            .with_message(format!("This {} does not throw `{exception_name}`", scope.kind())),
                    )
                    .with_note(
                        "An exception documented with `@throws` should be able to escape this function or method.",
                    )
                    .with_help(format!("Remove `@throws {exception_name}` or add a reachable path that throws it."));

            context.collector.report_with_code(IssueCode::TooWideThrowType, issue);
        }
    }
}

fn throw_atomic_is_contained_by<A>(context: &Context<'_, '_, A>, thrown_type: &TAtomic, expected_type: &TAtomic) -> bool
where
    A: Arena,
{
    if let (TAtomic::GenericParameter(thrown_parameter), TAtomic::GenericParameter(expected_parameter)) =
        (thrown_type, expected_type)
        && !generic_parameter_is_same_or_extends(thrown_parameter, expected_parameter, &mut Vec::new())
    {
        return false;
    }

    union_comparator::is_contained(
        context.codebase,
        &TUnion::from_atomic(thrown_type.clone()),
        &TUnion::from_atomic(expected_type.clone()),
    )
}

fn generic_parameter_is_same_or_extends(
    thrown_parameter: &TGenericParameter,
    expected_parameter: &TGenericParameter,
    visited: &mut Vec<(Word, GenericParent)>,
) -> bool {
    if thrown_parameter.parameter_name == expected_parameter.parameter_name
        && thrown_parameter.defining_entity == expected_parameter.defining_entity
    {
        return true;
    }

    let identity = (thrown_parameter.parameter_name, thrown_parameter.defining_entity);
    if visited.contains(&identity) {
        return false;
    }

    visited.push(identity);

    thrown_parameter.constraint.types.iter().chain(thrown_parameter.intersection_types.iter().flatten()).any(|bound| {
        match bound {
            TAtomic::GenericParameter(bound_parameter) => {
                generic_parameter_is_same_or_extends(bound_parameter, expected_parameter, visited)
            }
            _ => false,
        }
    })
}

fn erase_throw_type_parameters(atomic_type: &TAtomic) -> TAtomic {
    // The tracked exception set stores class names without generic arguments.
    let mut erased = atomic_type.clone();
    if let TAtomic::Object(TObject::Named(named_object)) = &mut erased {
        named_object.type_parameters = None;
    }

    erased
}

/// Checks if an exception should be ignored based on the unchecked exception settings.
///
/// Returns `true` if the exception is:
/// - In `unchecked_exception_classes` (exact match only)
/// - In `unchecked_exceptions` or is a subclass of any exception in that set (hierarchy-aware)
fn is_exception_unchecked<A>(context: &Context<'_, '_, A>, exception_name: Word) -> bool
where
    A: Arena,
{
    // Check exact match in unchecked_exception_classes
    if context
        .settings
        .unchecked_exception_classes
        .iter()
        .any(|unchecked| exception_name.as_bytes().eq_ignore_ascii_case(unchecked.as_bytes()))
    {
        return true;
    }

    if context.settings.unchecked_exceptions.iter().any(|unchecked| {
        exception_name.as_bytes().eq_ignore_ascii_case(unchecked.as_bytes())
            || context.codebase.is_instance_of(exception_name.as_bytes(), unchecked.as_bytes())
    }) {
        return true;
    }

    false
}

/// Checks if a type union contains a reference to a specific function-level template parameter.
fn type_contains_function_template_param(
    type_union: &TUnion,
    param_name: Word,
    function_identifier: (Word, Word),
) -> bool {
    type_union.types.iter().any(|atomic| {
        if let TAtomic::GenericParameter(gp) = atomic
            && gp.parameter_name == param_name
            && let GenericParent::FunctionLike(fn_id) = gp.defining_entity
            && fn_id == function_identifier
        {
            return true;
        }

        if let TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Generic {
            parameter_name: name,
            defining_entity: GenericParent::FunctionLike(fn_id),
            ..
        })) = atomic
            && *name == param_name
            && *fn_id == function_identifier
        {
            return true;
        }

        atomic.get_all_child_nodes().iter().any(|node| match node {
            TypeRef::Atomic(TAtomic::GenericParameter(gp)) => {
                gp.parameter_name == param_name
                    && matches!(gp.defining_entity, GenericParent::FunctionLike(fn_id) if fn_id == function_identifier)
            }
            TypeRef::Atomic(TAtomic::Scalar(TScalar::ClassLikeString(TClassLikeString::Generic {
                parameter_name: name,
                defining_entity: GenericParent::FunctionLike(fn_id),
                ..
            }))) => *name == param_name && *fn_id == function_identifier,
            TypeRef::Union(u) => type_contains_function_template_param(u, param_name, function_identifier),
            _ => false,
        })
    })
}

/// Checks for unused template parameters in a function-like declaration.
///
/// A template parameter is considered "used" if it appears in:
/// - A parameter type
/// - The return type
pub fn check_unused_function_template_parameters<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    function_like_metadata: &'ctx FunctionLikeMetadata,
    name_span: Span,
    kind_str: &str,
    display_name: impl Fn() -> Word,
) where
    A: Arena,
{
    if !context.settings.find_unused_definitions {
        return;
    }

    if function_like_metadata.template_types.is_empty() {
        return;
    }

    let Some((_, template)) = function_like_metadata.template_types.first() else {
        return;
    };

    let GenericParent::FunctionLike(function_identifier) = template.defining_entity else {
        return;
    };

    'templates: for (template_name, _) in &function_like_metadata.template_types {
        if template_name.as_bytes().starts_with(b"_") {
            continue;
        }

        for param in &function_like_metadata.parameters {
            if let Some(type_metadata) = &param.type_metadata
                && type_contains_function_template_param(&type_metadata.type_union, *template_name, function_identifier)
            {
                continue 'templates;
            }
        }

        if let Some(return_type_metadata) = &function_like_metadata.return_type_metadata
            && type_contains_function_template_param(
                &return_type_metadata.type_union,
                *template_name,
                function_identifier,
            )
        {
            continue;
        }

        context.collector.report_with_code(
            IssueCode::UnusedTemplateParameter,
            Issue::warning(format!(
                "Template parameter `{template_name}` is never used in {kind_str} `{}`.",
                display_name()
            ))
            .with_annotation(
                Annotation::primary(name_span)
                    .with_message(format!("Template `{template_name}` is defined on this {kind_str} but never referenced")),
            )
            .with_help(format!(
                "Remove the unused `@template {template_name}` from the docblock, or use it in a parameter or return type."
            )),
        );
    }
}

/// Verifies that a parameter's default value is assignable to the parameter's declared type.
fn check_parameter_default_value<'ctx, 'arena, A>(
    context: &mut Context<'ctx, 'arena, A>,
    parameter_metadata: &'ctx FunctionLikeParameterMetadata,
    declared_type: &TUnion,
    default_expression: &Expression<'arena>,
    artifacts: &AnalysisArtifacts,
) where
    A: Arena,
{
    if declared_type.is_mixed() || declared_type.has_template_types() || declared_type.is_generic_parameter() {
        return;
    }

    let Some(default_type) = artifacts.get_expression_type(default_expression) else {
        return;
    };

    if default_type.is_never() {
        return;
    }

    if !default_type.is_null()
        && parameter_metadata.type_declaration_metadata.as_ref().is_some_and(|native| {
            native.type_union.types.iter().any(|atomic| matches!(atomic, TAtomic::Callable(_)))
                && native.type_union.types.iter().all(|atomic| matches!(atomic, TAtomic::Callable(_) | TAtomic::Null))
        })
    {
        context.collector.report_with_code(
            IssueCode::InvalidParameterDefaultValue,
            Issue::error(format!("A `callable` parameter `{}` can only default to `null`.", parameter_metadata.name.0))
                .with_annotation(
                    Annotation::primary(default_expression.span())
                        .with_message(format!("This default value has type `{}`", default_type.get_id())),
                )
                .with_note("PHP refuses to compile a `callable` parameter with any default other than `null`.")
                .with_help("Default to `null` and fall back to the callable inside the function."),
        );

        return;
    }

    let allow_implicit_null_default =
        default_type.is_null() && context.settings.version.is_supported(Feature::ImplicitlyNullableParameterTypes);

    let mut comparison_result = ComparisonResult::new();
    if union_comparator::is_contained_by(
        context.codebase,
        default_type,
        declared_type,
        allow_implicit_null_default,
        false,
        false,
        &mut comparison_result,
    ) || infer_for_expected_type(context, artifacts, default_expression, declared_type).is_some()
    {
        return;
    }

    let default_type_str = default_type.get_id();
    let declared_type_str = declared_type.get_id();
    let param_name = parameter_metadata.name.0;

    let issue = Issue::error(format!(
        "Default value for parameter `{param_name}` is not assignable to its declared type."
    ))
    .with_annotation(
        Annotation::primary(default_expression.span())
            .with_message(format!("This default value has type `{default_type_str}`")),
    )
    .with_annotation(
        Annotation::secondary(parameter_metadata.span)
            .with_message(format!("Parameter `{param_name}` is declared with type `{declared_type_str}`")),
    )
    .with_note("A parameter's default value must be assignable to the parameter's declared type.")
    .with_help(
        "Change the default value to match the declared type, or widen the parameter type to accept the default.",
    );

    context.collector.report_with_code(IssueCode::InvalidParameterDefaultValue, issue);
}

fn report_docblock_return_type_mismatch<A>(
    context: &mut Context<'_, '_, A>,
    docblock_type: &TypeMetadata,
    native_type: &TypeMetadata,
) where
    A: Arena,
{
    let docblock_type_str = docblock_type.type_union.get_id();
    let native_type_str = native_type.type_union.get_id();

    let issue = Issue::error(format!(
        "Docblock return type `{docblock_type_str}` is incompatible with native return type `{native_type_str}`."
    ))
    .with_annotation(
        Annotation::primary(native_type.span).with_message(format!("Native return type is `{native_type_str}`...")),
    )
    .with_annotation(
        Annotation::secondary(docblock_type.span)
            .with_message(format!("...but docblock declares `{docblock_type_str}`")),
    )
    .with_note("The docblock return type must be compatible with the native return type declaration.")
    .with_help(format!(
        "Either change the docblock return type to match `{native_type_str}`, or update the native return type to be compatible with `{docblock_type_str}`."
    ));

    context.collector.report_with_code(IssueCode::DocblockTypeMismatch, issue);
}

pub fn check_function_like_types<A>(
    context: &mut Context<'_, '_, A>,
    metadata: &FunctionLikeMetadata,
    self_class: Option<Word>,
) where
    A: Arena,
{
    let comments = context.comments;
    let is_declared = |ty: &TypeMetadata| {
        !ty.from_docblock
            || PrecedingDocblocks::new(comments, metadata.span.start.offset)
                .any(|docblock| docblock.span.contains(&ty.span))
    };

    if let Some(return_type) = &metadata.return_type_metadata {
        check_type_metadata(context, return_type);

        if return_type.from_docblock
            && let Some(native_return) = &metadata.return_type_declaration_metadata
        {
            check_type_metadata(context, native_return);
        }
    }

    if let Some(docblock_type) = &metadata.overruled_return_docblock_type
        && let Some(native_type) = &metadata.return_type_declaration_metadata
    {
        check_type_metadata(context, docblock_type);
        report_docblock_return_type_mismatch(context, docblock_type, native_type);
    }

    for parameter in &metadata.parameters {
        if let Some(docblock_type) = &parameter.overruled_docblock_type
            && let Some(native_type) = &parameter.type_declaration_metadata
        {
            let subject = format!("parameter `{}`", parameter.name.0);
            let mut expanded_docblock = docblock_type.type_union.clone();
            expander::expand_union(
                context.codebase,
                &mut expanded_docblock,
                &TypeExpansionOptions { self_class, ..Default::default() },
            );

            check_type_metadata(context, docblock_type);
            report_docblock_type_mismatch(context, &subject, &expanded_docblock, docblock_type.span, native_type);
        }

        if let Some(parameter_type) = &parameter.type_metadata {
            check_type_metadata(context, parameter_type);

            if parameter_type.from_docblock
                && let Some(native_type) = &parameter.type_declaration_metadata
            {
                check_type_metadata(context, native_type);
            }
        }

        for parameter_type in [&parameter.out_type, &parameter.closure_this_type].into_iter().flatten() {
            if is_declared(parameter_type) {
                check_template_arguments(context, TypeRef::Union(&parameter_type.type_union), parameter_type.span);
            }
        }
    }

    for thrown_type in &metadata.thrown_types {
        if is_declared(thrown_type) {
            check_template_arguments(context, TypeRef::Union(&thrown_type.type_union), thrown_type.span);
        }
    }

    if let Some(method) = &metadata.method_metadata {
        for constraint in method.where_constraints.values() {
            check_template_arguments(context, TypeRef::Union(&constraint.type_union), constraint.span);
        }
    }

    let span = metadata.name_span.unwrap_or(metadata.span);
    check_template_definitions(context, &metadata.template_types, span);

    if metadata.has_docblock
        && (!metadata.assertions.is_empty()
            || (!metadata.assertions_inferred
                && (!metadata.if_true_assertions.is_empty() || !metadata.if_false_assertions.is_empty())))
    {
        let mut declared = [false; 3];
        for trivia in PrecedingDocblocks::new(comments, metadata.span.start.offset).important_only(&[b"assert"]) {
            let document = PHPDocParser::parse_without_trivia(context.arena, trivia.value, trivia.span);
            for tag in document.tags() {
                match tag.value {
                    TagValue::Assert(_) => declared[0] = true,
                    TagValue::AssertIfTrue(_) => declared[1] = true,
                    TagValue::AssertIfFalse(_) => declared[2] = true,
                    _ => {}
                }
            }
        }

        for (is_declared, assertions) in declared.into_iter().zip([
            &metadata.assertions,
            &metadata.if_true_assertions,
            &metadata.if_false_assertions,
        ]) {
            if !is_declared {
                continue;
            }

            for assertions in assertions.values() {
                for assertion in assertions {
                    if let Some(asserted_type) = assertion.get_type() {
                        let mut asserted_union = TUnion::from_atomic(asserted_type.clone());
                        if self_class.is_some() {
                            expander::expand_union(
                                context.codebase,
                                &mut asserted_union,
                                &TypeExpansionOptions { self_class, ..Default::default() },
                            );
                        }

                        check_type_metadata(context, &TypeMetadata::from_docblock(asserted_union, span));
                    }
                }
            }
        }
    }
}

pub fn check_type_metadata<A>(context: &mut Context<'_, '_, A>, type_metadata: &TypeMetadata)
where
    A: Arena,
{
    if type_metadata.inferred {
        return;
    }

    if type_metadata.from_docblock {
        check_template_arguments(context, TypeRef::Union(&type_metadata.type_union), type_metadata.span);
    }

    type_metadata.type_union.any_child_node(|type_ref| {
        if let TypeRef::Atomic(TAtomic::Reference(TReference::Member { class_like_name, member_selector })) = type_ref
            && !matches!(class_like_name.to_ascii_lowercase().as_bytes(), b"self" | b"static" | b"parent" | b"$this")
            && let Some(class_like) = context.codebase.get_class_like_by_name(*class_like_name)
        {
            let found = class_like.constants.keys().any(|name| member_selector.matches(*name))
                || class_like.enum_cases.keys().any(|name| member_selector.matches(*name))
                || matches!(member_selector, TReferenceMemberSelector::Identifier(name) if name.as_bytes().eq_ignore_ascii_case(b"class") || class_like.type_aliases.contains_key(name));

            if !found {
                context.collector.report_with_code(
                    IssueCode::NonExistentClassConstant,
                    Issue::error(format!("No constant of `{}` matches `{}`.", class_like.original_name, match member_selector {
                        TReferenceMemberSelector::Wildcard => "*".to_string(),
                        TReferenceMemberSelector::Identifier(name) | TReferenceMemberSelector::Pattern(name) => {
                            name.to_string()
                        }
                        TReferenceMemberSelector::StartsWith(prefix) => format!("{prefix}*"),
                        TReferenceMemberSelector::EndsWith(suffix) => format!("*{suffix}"),
                        TReferenceMemberSelector::Contains(infix) => format!("*{infix}*"),
                    }))
                        .with_annotation(Annotation::primary(type_metadata.span).with_message("This type names a constant that does not exist")),
                );
            }

            return false;
        }

        let name = match type_ref {
            TypeRef::Atomic(TAtomic::Reference(TReference::Symbol { name, .. }))
                if context.codebase.get_constant_name_of_type_reference(name.as_bytes()).is_none() =>
            {
                name
            }
            TypeRef::Atomic(TAtomic::Reference(TReference::Member { class_like_name: name, .. }))
                if !matches!(name.to_ascii_lowercase().as_bytes(), b"self" | b"static" | b"parent" | b"$this") => name,
            TypeRef::Atomic(TAtomic::Object(TObject::Named(TNamedObject { name, .. }) | TObject::Enum(TEnum { name, .. })))
                if !matches!(name.as_bytes(), b"self" | b"static" | b"parent" | b"$this")
                    && context.codebase.get_class_like_by_name(*name).is_none() => name,
            _ => return false,
        };

        context.collector.report_with_code(
            IssueCode::NonExistentClassLike,
            Issue::error(format!("Cannot find class, interface, enum, or type alias `{name}`."))
                .with_annotation(
                    Annotation::primary(type_metadata.span)
                        .with_message(format!("`{name}` is not defined in the current codebase")),
                )
                .with_note("This error occurs when a type is referenced but not found in any analyzed source files or stubs.")
                .with_note("If this type comes from an optional dependency or extension, you can safely suppress this issue using `@mago-ignore` or `@mago-expect`.")
                .with_help("Verify the type name is spelled correctly, the file containing it is included in analysis, and any required `use` statements are present."),
        );

        false
    });
}

pub(crate) fn hint_returned_closure<A>(
    context: &Context<'_, '_, A>,
    block_context: &BlockContext<'_>,
    artifacts: &mut AnalysisArtifacts,
    value: &Expression<'_>,
) where
    A: Arena,
{
    if !holds_closure(value) {
        return;
    }

    let declared_type =
        block_context.scope.get_function_like().and_then(|function_like| function_like.return_type_metadata.as_ref());
    let expected_type = match declared_type {
        Some(declared) if declared.from_docblock || artifacts.expected_return_type.is_none() => {
            let mut declared_type = declared.type_union.clone();
            expander::expand_union(
                context.codebase,
                &mut declared_type,
                &TypeExpansionOptions { self_class: block_context.scope.get_class_like_name(), ..Default::default() },
            );
            Some(declared_type)
        }
        _ => artifacts.expected_return_type.clone(),
    };

    if let Some(expected_type) = expected_type {
        register_closure_hints(context, artifacts, value, &expected_type, &mut Vec::new());
    }
}
