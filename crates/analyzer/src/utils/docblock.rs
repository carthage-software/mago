use mago_allocator::Arena;
use std::rc::Rc;

use mago_codex::metadata::ttype::TypeMetadata;
use mago_codex::ttype::TType;
use mago_codex::ttype::TypeRef;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::reference::TReference;
use mago_codex::ttype::builder::get_union_from_type;
use mago_codex::ttype::builder::reject_unresolvable_tag_variable;
use mago_codex::ttype::comparator::ComparisonResult;
use mago_codex::ttype::comparator::union_comparator::can_expression_types_be_identical;
use mago_codex::ttype::comparator::union_comparator::is_contained_by;
use mago_codex::ttype::expander;
use mago_codex::ttype::expander::TypeExpansionOptions;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::union::populate_union_type;
use mago_phpdoc_syntax::cst::Element;
use mago_phpdoc_syntax::cst::TagValue;
use mago_phpdoc_syntax::cst::VarTagValue;
use mago_phpdoc_syntax::cst::VariablePathSegment;
use mago_phpdoc_syntax::cst::r#type::Type;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::comments::docblock::PrecedingDocblocks;
use mago_syntax::cst::Expression;
use mago_syntax_core::utils::parse_literal_string_in;
use mago_word::Word;
use mago_word::concat_word;
use mago_word::word;

use crate::artifacts::AnalysisArtifacts;
use crate::code::IssueCode;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::context::block::find_accessor_separator;
use crate::invocation::arguments::holds_closure;
use crate::utils::expression::quote_key;
use crate::utils::template::check_template_arguments;
use mago_bytes::BytesDisplay;

/// Populates the context with variable types defined in the docblock.
///
/// This function retrieves all `@var`, `@psalm-var`, and `@phpstan-var` tags from the docblock
/// of the current statement in the context, parses their variable types, and inserts them
/// into the current block context.
///
/// # Arguments
///
/// * `context`: The main analysis context, providing access to the docblock parser and error collector.
/// * `block_context`: The current block context, which holds local variables and their types.
/// * `artifacts`: The analysis artifacts, which may be used to store or retrieve additional information.
/// * `override_existing`: A boolean indicating whether to override existing variable types in the block context.
pub fn populate_docblock_variables<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    override_existing: bool,
) where
    A: Arena,
{
    populate_docblock_variables_excluding(context, block_context, artifacts, override_existing, &[]);
}

/// Same as `populate_docblock_variables`, but allows excluding a specific variable.
///
/// This is useful for assignment statements where we want to populate all @var annotations
/// except the one for the assignment target (which is handled by the assignment analyzer).
pub fn populate_docblock_variables_excluding<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    override_existing: bool,
    excluded: &[Word],
) where
    A: Arena,
{
    populate_docblock_variables_with(context, block_context, artifacts, |variable_name| {
        (!excluded.contains(&variable_name)).then_some(override_existing)
    });
}

pub fn populate_docblock_variables_keeping<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    kept: &[Word],
) where
    A: Arena,
{
    populate_docblock_variables_with(context, block_context, artifacts, |variable_name| {
        Some(!kept.contains(&variable_name))
    });
}

fn populate_docblock_variables_with<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    override_existing: impl Fn(Word) -> Option<bool>,
) where
    A: Arena,
{
    if PrecedingDocblocks::new(context.comments, context.statement_span.start.offset).next().is_none() {
        return;
    }

    for (name, variable_type, variable_type_span) in get_docblock_variables(context, block_context, artifacts, true) {
        // Check for undefined type references in ALL @var types, regardless of variable name.
        for type_ref in variable_type.get_all_child_nodes() {
            let TypeRef::Atomic(TAtomic::Reference(TReference::Symbol { name: ref_name, .. })) = type_ref else {
                continue;
            };

            if context.codebase.get_constant_name_of_type_reference(ref_name.as_bytes()).is_some() {
                continue;
            }

            context.collector.report_with_code(
                IssueCode::NonExistentClassLike,
                Issue::error(format!("Cannot find class, interface, enum, or type alias `{ref_name}`."))
                    .with_annotation(
                        Annotation::primary(variable_type_span)
                            .with_message(format!("`{ref_name}` is not defined in the current codebase")),
                    )
                    .with_note("This error occurs when a type is referenced but not found in any analyzed source files or stubs.")
                    .with_note("If this type comes from an optional dependency or extension, you can safely suppress this issue using `@mago-ignore` or `@mago-expect`.")
                    .with_help("Verify the type name is spelled correctly, the file containing it is included in analysis, and any required `use` statements are present."),
            );
        }

        let Some(variable_name) = name else {
            continue;
        };

        let Some(override_existing) = override_existing(variable_name) else {
            continue;
        };

        insert_variable_from_docblock(
            context,
            block_context,
            variable_name,
            variable_type,
            variable_type_span,
            override_existing,
        );
    }
}

/// Retrieves all `@var`, `@psalm-var`, and `@phpstan-var` tags from the docblocks preceding the
/// current statement in the context, parsing their variable types.
///
/// This function scans the docblocks associated with the current statement in the context,
/// extracting all variable type declarations. It returns a vector of tuples, each containing:
///
/// - An optional variable name (if specified in the tag)
/// - The parsed type as a `TUnion`
/// - The span of the tag in the source code.
///
/// # Arguments
///
/// * `context`: The main analysis context, providing access to the docblock parser and error collector.
/// * `block_context`: The current block context, which may influence the parsing of docblocks.
/// * `artifacts`: The analysis artifacts, which may be used to store or retrieve additional information.
///
/// # Returns
///
/// A vector of tuples, where each tuple contains:
///
/// - `Option<String>`: The variable name if specified, or `None` if the tag is unnamed.
/// - `TUnion`: The parsed type from the tag.
/// - `Span`: The span of the tag in the source code.
pub fn get_docblock_variables<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    allow_tracing: bool,
) -> Vec<(Option<mago_word::Word>, TUnion, Span)>
where
    A: Arena,
{
    context.get_parsed_docblocks(allow_tracing)
        .into_iter()
        // Filter out non-tag elements
        .filter_map(|element| match element {
            Element::Tag(tag) => Some(tag),
            _ => None,
        })
        .filter_map(|tag| {
            if allow_tracing && let TagValue::Trace(trace) = &tag.value {
                let variable_name_bytes = trace.variable.value;
                let variable_atom = mago_word::word(variable_name_bytes);
                let variable_name = BytesDisplay(variable_name_bytes);
                match block_context.locals.get(&variable_atom) {
                    Some(variable_type) => {
                        let variable_type_str = variable_type.get_id();


                        context.collector.report_with_code(
                            IssueCode::PsalmTrace,
                            Issue::note(format!(
                                "Trace: Type of `{variable_name}` is `{variable_type_str}`"
                            ))
                            .with_annotation(
                                Annotation::primary(trace.variable.span)
                                    .with_message(format!("Type is: `{variable_type_str}`")),
                            )
                            .with_note(
                                "Spotted a `@psalm-trace` tag! While this works for compatibility, Mago has a more powerful way to inspect types.",
                            )
                            .with_help(
                                "For more flexible debugging, try using `Mago\\inspect()` directly in your code. It can inspect any expression, not just variables (e.g., `Mago\\inspect($foo->bar());`)."
                            ),
                        );
                    }
                    None => {
                        context.collector.report_with_code(
                            IssueCode::InvalidDocblock,
                            Issue::error(format!(
                                "Invalid `@psalm-trace`: Variable `{variable_name}` not found in this scope."
                            ))
                            .with_annotation(Annotation::primary(trace.variable.span).with_message(
                                "This variable is not defined or is out of scope here",
                            ))
                            .with_help(
                                "Check for typos or ensure the variable is defined on a path that reaches this docblock.",
                            ),
                        );
                    }
                }

                return None;
            }

            let TagValue::Var(var_tag) = &tag.value else {
                return None;
            };

            let variable_name = get_named_variable_id(context.arena, var_tag);

            // An inline `@var` has no parameter scope of its own, but it may copy the
            // type of an enclosing function parameter (`/** @var $x */ $y = ...`).
            // Anything else (`@var $label Label`) is a typo.
            let is_parameter_link =
                |name: &[u8]| block_context.scope.get_function_like().is_some_and(|f| f.get_parameter(word(name)).is_some());

            match reject_unresolvable_tag_variable(var_tag.r#type, is_parameter_link).and_then(|()| {
                get_union_from_type(
                    var_tag.r#type,
                    &context.scope,
                    &context.type_resolution_context,
                    block_context.scope.get_class_like().map(|class| class.original_name),
                )
            }) {
                Ok(mut variable_type) => {
                    populate_union_type(
                        &mut variable_type,
                        &context.codebase.symbols,
                        block_context.scope.get_reference_source().as_ref(),
                        &mut artifacts.symbol_references,
                        true,
                    );

                    if allow_tracing {
                        check_template_arguments(context, TypeRef::Union(&variable_type), var_tag.r#type.span());
                    }

                    expander::expand_union(
                        context.codebase,
                        &mut variable_type,
                        &TypeExpansionOptions {
                            self_class: block_context.scope.get_class_like_name(),
                            ..Default::default()
                        },
                    );

                    Some((variable_name, variable_type, var_tag.r#type.span()))
                }
                Err(type_error) if allow_tracing => {
                    context.collector.report_with_code(
                        IssueCode::InvalidDocblock,
                        Issue::error(match variable_name {
                            Some(w) => format!("Invalid type in `@var` tag for variable `{w}`."),
                            None => "Invalid type in `@var` tag for variable `expression`.".to_string(),
                        })
                        .with_annotation(Annotation::primary(type_error.span()).with_message(type_error.to_string()))
                        .with_note(type_error.note())
                        .with_help(type_error.help()),
                    );

                    None
                }
                Err(_) => None,
            }
        })
        .collect::<Vec<_>>()
}

/// Finds the last applicable `@var` tag for a given variable and parses its type string.
///
/// This function retrieves the docblock associated with the current statement from the
/// context. It then iterates through all `@var`, `@psalm-var`, and `@phpstan-var` tags
/// to find the last one that applies to the specified `variable_id`. If a matching
/// tag is found, it attempts to parse the type string into a `TUnion`.
///
/// If parsing fails, a detailed error is reported to the user.
///
/// # Arguments
///
/// * `context`: The main analysis context, providing access to the docblock parser and error collector.
/// * `variable_id`: The name of the variable (e.g., "$foo") for which to find a type hint.
/// * `variable_span`: The span of the variable's usage, used for error reporting context.
///
/// # Returns
///
/// An `Option<TUnion>` containing the parsed type if a valid, matching `@var` tag
/// was found and successfully parsed. Returns `None` otherwise.
pub fn get_type_from_var_docblock<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
    value_expression_variable_id: Option<&[u8]>,
    mut allow_unnamed: bool,
) -> Option<(TUnion, Span)>
where
    A: Arena,
{
    allow_unnamed =
        allow_unnamed && !block_context.flags.inside_return() && !block_context.flags.inside_loop_expressions();

    get_docblock_variables(context, block_context, artifacts, false)
        .into_iter()
        .rfind(|(var_name, _, _)| match var_name {
            None if allow_unnamed => true,
            Some(name) if Some(name.as_bytes()) == value_expression_variable_id => true,
            _ => false,
        })
        .map(|(_, variable_type, variable_type_span)| (variable_type, variable_type_span))
}

/// Inserts a variable type from a docblock into the current block context.
///
/// This function is used to handle `@var` tags in docblocks, allowing the
/// type of a variable to be defined or overridden based on the docblock's
/// annotations. It checks if the variable already exists in the block context,
/// and if so, it verifies that the new type is compatible with the existing type.
///
/// # Arguments
///
/// * `context`: The main analysis context, providing access to the error collector.
/// * `block_context`: The current block context, which holds local variables and their types.
/// * `variable_name`: The name of the variable as specified in the docblock.
/// * `variable_type`: The type of the variable as a `TUnion`, parsed from the docblock.
/// * `variable_type_span`: The span of the variable type in the source code, used for error reporting.
/// * `override_existing`: A boolean indicating whether to override an existing variable type
pub fn insert_variable_from_docblock<'ctx, A>(
    context: &mut Context<'ctx, '_, A>,
    block_context: &mut BlockContext<'ctx>,
    variable_name: mago_word::Word,
    variable_type: TUnion,
    variable_type_span: Span,
    override_existing: bool,
) where
    A: Arena,
{
    if !override_existing && block_context.locals.contains_key(&variable_name) {
        return;
    }

    let mut variable_type = variable_type;
    variable_type.set_from_docblock(true);

    if let Some(previous_type) = block_context.locals.remove(&variable_name) {
        let is_super = is_contained_by(
            context.codebase,
            &variable_type,
            &previous_type,
            false,
            false,
            false,
            &mut ComparisonResult::default(),
        );

        let is_sub = is_contained_by(
            context.codebase,
            &previous_type,
            &variable_type,
            false,
            false,
            false,
            &mut ComparisonResult::default(),
        );

        let is_redundant = is_super
            && is_sub
            && !previous_type.possibly_undefined()
            && !variable_type.is_mixed()
            && !previous_type.is_mixed()
            && !variable_type.is_generic_parameter()
            && !previous_type.is_generic_parameter()
            && !previous_type.contains_placeholder();

        let could_share_object_runtime_instance =
            unions_could_share_object_runtime_instance(&previous_type, &variable_type);

        let is_impossible = !is_redundant
            && !is_super
            && !is_sub
            && !could_share_object_runtime_instance
            && !can_expression_types_be_identical(context.codebase, &previous_type, &variable_type, false, false);

        if is_impossible {
            let variable_type_str = variable_type.get_id();
            let previous_type_str = previous_type.get_id();

            context.collector.report_with_code(
                IssueCode::DocblockTypeMismatch,
                Issue::error(format!("Docblock type mismatch for variable `{variable_name}`."))
                    .with_annotation(
                        Annotation::primary(variable_type_span)
                            .with_message(format!("This docblock asserts the type should be `{variable_type_str}`, but it was previously defined as `{previous_type_str}`.")),
                    )
                    .with_note("The type of the variable defined in the docblock does not match the previously defined type.")
                    .with_help(format!(
                        "Change the docblock type to match `{previous_type_str}`, or update the variable definition to a compatible type `{variable_type_str}`."
                    )),
            );
        } else if is_redundant {
            context.collector.report_with_code(
                IssueCode::RedundantDocblockType,
                Issue::warning(format!("Redundant docblock type for variable `{variable_name}`."))
                    .with_annotation(Annotation::primary(variable_type_span).with_message(format!(
                        "This docblock asserts the type should be `{}`, which is identical to the previously defined type.",
                        variable_type.get_id(),
                    )))
                    .with_help("You can remove this redundant `@var` docblock tag."),
            );
        }

        block_context.remove_descendants(context, variable_name, &previous_type, Some(&variable_type));
        block_context.locals.insert(variable_name, Rc::new(variable_type));
    } else if block_context.scope.get_function_like().is_none()
        || variable_name.as_bytes() == b"$this"
        || find_accessor_separator(variable_name.as_bytes()).is_some_and(|separator| {
            let root = &variable_name.as_bytes()[..separator];
            block_context.locals.contains_key(&word(root.strip_suffix(b"?").unwrap_or(root)))
        })
    {
        block_context.locals.insert(variable_name, Rc::new(variable_type));
    }
}

fn get_named_variable_id<A>(arena: &A, var_tag: &VarTagValue<'_>) -> Option<Word>
where
    A: Arena,
{
    let variable = word(var_tag.variable?.value);

    Some(var_tag.path.iter().fold(variable, |id, segment| match segment {
        VariablePathSegment::Property { question_mark, property, .. } => {
            concat_word!(id, if question_mark.is_some() { "?->" } else { "->" }, property.value)
        }
        VariablePathSegment::Method { question_mark, method, .. } => {
            concat_word!(id, if question_mark.is_some() { "?->" } else { "->" }, method.value, "()")
        }
        VariablePathSegment::Index { index: Type::LiteralString(key), .. } => {
            concat_word!(
                id,
                "[",
                quote_key(parse_literal_string_in(arena, key.raw, None, true).unwrap_or(key.value)),
                "]"
            )
        }
        VariablePathSegment::Index { index, .. } => concat_word!(id, "[", index.to_string(), "]"),
    }))
}

pub(crate) fn leaves_out_native_kind(docblock_type: &TUnion, native_type: &TUnion) -> bool {
    let describes_objects = docblock_type.has_object_type()
        || docblock_type.has_mixed()
        || (docblock_type.has_iterable()
            && native_type.has_array()
            && native_type.types.iter().all(|atomic| match atomic {
                TAtomic::Object(TObject::Named(named)) => named.name.as_bytes().eq_ignore_ascii_case(b"Traversable"),
                TAtomic::Object(_) => false,
                _ => true,
            }));

    (native_type.has_object_type() && !describes_objects)
        || (native_type.is_void() && !docblock_type.is_void())
        || (native_type.is_array()
            && !docblock_type.is_array()
            && !docblock_type.is_list()
            && !docblock_type.has_iterable()
            && !docblock_type.has_mixed())
}

pub(crate) fn report_docblock_type_mismatch<A>(
    context: &mut Context<'_, '_, A>,
    subject: &str,
    docblock_type: &TUnion,
    docblock_type_span: Span,
    native_type: &TypeMetadata,
) where
    A: Arena,
{
    let docblock_type_str = docblock_type.get_id();
    let native_type_str = native_type.type_union.get_id();

    context.collector.report_with_code(
        IssueCode::DocblockTypeMismatch,
        Issue::error(format!(
            "Docblock type `{docblock_type_str}` for {subject} is incompatible with native type `{native_type_str}`."
        ))
        .with_annotation(
            Annotation::primary(native_type.span).with_message(format!("Native type is `{native_type_str}`...")),
        )
        .with_annotation(
            Annotation::secondary(docblock_type_span)
                .with_message(format!("...but docblock declares `{docblock_type_str}`")),
        )
        .with_note("The docblock type must be compatible with the native type declaration.")
        .with_help(format!(
            "Either change the docblock type to match `{native_type_str}`, or update the native type to be compatible with `{docblock_type_str}`."
        )),
    );
}

pub fn check_docblock_type_incompatibility<A>(
    context: &mut Context<'_, '_, A>,
    value_expression_variable_id: Option<&[u8]>,
    value_expression_span: Span,
    inferred_type: &TUnion,
    docblock_type: &TUnion,
    dockblock_type_span: Span,
    source_expression: Option<&Expression>,
) where
    A: Arena,
{
    let is_super = is_contained_by(
        context.codebase,
        docblock_type,
        inferred_type,
        false,
        false,
        false,
        &mut ComparisonResult::default(),
    );

    let is_sub = is_contained_by(
        context.codebase,
        inferred_type,
        docblock_type,
        false,
        false,
        false,
        &mut ComparisonResult::default(),
    );

    let is_redundant = is_super
        && is_sub
        && !docblock_type.is_mixed()
        && !inferred_type.is_mixed()
        && !docblock_type.is_generic_parameter()
        && !inferred_type.is_generic_parameter()
        && !inferred_type.contains_placeholder()
        && !source_expression.is_some_and(holds_closure);

    let is_impossible = !is_redundant
        && !is_super
        && !is_sub
        && !unions_could_share_object_runtime_instance(inferred_type, docblock_type)
        && !can_expression_types_be_identical(context.codebase, inferred_type, docblock_type, false, true);

    if is_impossible {
        let docblock_type_str = docblock_type.get_id();
        let inferred_type_str = inferred_type.get_id();

        let mut issue = if let Some(value_expression_variable_id) = value_expression_variable_id {
            let value_expression_variable_id = BytesDisplay(value_expression_variable_id);
            Issue::error(format!("Docblock type mismatch for variable `{value_expression_variable_id}`."))
                .with_annotation(
                    Annotation::primary(dockblock_type_span)
                        .with_message(format!("This docblock asserts the type should be `{docblock_type_str}`...")),
                )
        } else {
            Issue::error("Docblock type mismatch for expression.").with_annotation(
                Annotation::primary(dockblock_type_span)
                    .with_message(format!("This docblock asserts the type should be `{docblock_type_str}`...")),
            )
        };

        if let Some(value_expression_variable_id) = value_expression_variable_id {
            let value_expression_variable_id = BytesDisplay(value_expression_variable_id);
            if let Some(source_expression) = source_expression {
                issue = issue.with_annotation(Annotation::secondary(source_expression.span()).with_message(format!(
                    "...but this expression provides an incompatible type `{inferred_type_str}`."
                )));
            }

            issue = issue.with_annotation(
                Annotation::secondary(value_expression_span)
                    .with_message(format!("The assignment to `{value_expression_variable_id}` here is invalid.")),
            ) .with_note(
                "The type of the assigned value and the `@var` docblock type have no overlap, making this assignment impossible."
            )
            .with_help(format!(
                "Change the assigned value to match `{docblock_type_str}`, or update the `@var` tag to a compatible type."
            ));
        } else {
            issue = issue.with_annotation(
                Annotation::secondary(value_expression_span)
                    .with_message(format!("...but this expression provides an incompatible type `{inferred_type_str}`.")),
            )
            .with_note(
                "The type resolved from the docblock and the type of the expression have no overlap, making the docblock type invalid.",
            )
            .with_help(format!(
                "Change the expression to match `{docblock_type_str}`, or update the `@var` tag to a compatible type."
            ));
        }

        context.collector.report_with_code(IssueCode::DocblockTypeMismatch, issue);

        return;
    }

    if is_redundant {
        let docblock_type_str = docblock_type.get_id();
        let inferred_type_str = inferred_type.get_id();

        let mut issue = if let Some(value_expression_variable_id) = value_expression_variable_id {
            let value_expression_variable_id = BytesDisplay(value_expression_variable_id);
            Issue::warning(format!("Redundant docblock type for variable `{value_expression_variable_id}`."))
                .with_annotation(Annotation::primary(dockblock_type_span).with_message(format!(
                    "This docblock asserts the type should be `{docblock_type_str}`, which is identical to the inferred type."
                )))
        } else {
            Issue::warning("Redundant docblock type for expression.").with_annotation(
                Annotation::primary(dockblock_type_span).with_message(format!(
                    "This docblock asserts the type should be `{docblock_type_str}`, which is identical to the inferred type."
                )),
            )
        };

        if let Some(value_expression_variable_id) = value_expression_variable_id {
            let value_expression_variable_id = BytesDisplay(value_expression_variable_id);
            issue = issue
                .with_annotation(Annotation::secondary(value_expression_span).with_message(format!(
                    "The variable `{value_expression_variable_id}` type is known to be `{inferred_type_str}` here."
                )))
                .with_note("The type defined in this docblock is identical to the inferred type of the variable.")
                .with_help("You can remove this redundant `@var` docblock tag.");
        } else {
            issue = issue
                .with_annotation(
                    Annotation::secondary(value_expression_span)
                        .with_message(format!("This expression's type is already inferred as `{inferred_type_str}`.")),
                )
                .with_note("The type defined in this docblock is identical to the inferred type of the expression.")
                .with_help("You can remove this redundant `@var` docblock tag.");
        }

        context.collector.report_with_code(IssueCode::RedundantDocblockType, issue);
    }
}

fn unions_could_share_object_runtime_instance(inferred_type: &TUnion, docblock_type: &TUnion) -> bool {
    for inferred_atomic in inferred_type.types.iter() {
        let TAtomic::Object(TObject::Named(inferred_named)) = inferred_atomic else {
            continue;
        };

        for docblock_atomic in docblock_type.types.iter() {
            let TAtomic::Object(TObject::Named(docblock_named)) = docblock_atomic else {
                continue;
            };

            if inferred_named.name.as_bytes().eq_ignore_ascii_case(docblock_named.name.as_bytes()) {
                return true;
            }
        }
    }

    false
}

/// Moves an impossible or redundant check to its docblock code when only a docblock type makes it certain.
pub fn docblock_variant(code: IssueCode, issue: Issue, from_docblock: bool) -> (IssueCode, Issue) {
    if !from_docblock {
        return (code, issue);
    }

    let code = match code {
        IssueCode::ImpossibleCondition
        | IssueCode::ImpossibleTypeComparison
        | IssueCode::ImpossibleNullTypeComparison
        | IssueCode::ImpossibleKeyCheck
        | IssueCode::ImpossibleNonnullEntryCheck
        | IssueCode::NoValue => IssueCode::DocblockTypeContradiction,
        _ => IssueCode::RedundantConditionGivenDocblockType,
    };

    (code, issue.with_note("A docblock type makes this certain, and PHP does not check docblock types at runtime."))
}
