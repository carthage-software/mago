use mago_bytes::BytesDisplay;
use mago_names::kind::NameKind;
use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Declare;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Global;
use mago_syntax::cst::Goto;
use mago_syntax::cst::Inline;
use mago_syntax::cst::InlineKind;
use mago_syntax::cst::Literal;
use mago_syntax::cst::LiteralInteger;
use mago_syntax::cst::Namespace;
use mago_syntax::cst::NamespaceBody;
use mago_syntax::cst::Node;
use mago_syntax::cst::Program;
use mago_syntax::cst::Sequence;
use mago_syntax::cst::Statement;
use mago_syntax::cst::Static;
use mago_syntax::cst::StaticItem;
use mago_syntax::cst::Unset;
use mago_syntax::cst::UseItem;
use mago_syntax::cst::UseItems;
use mago_syntax::cst::UseType;
use mago_syntax::cst::Variable;
use mago_syntax::walker::Walker;

use crate::internal::checker::check_this_variable;
use crate::internal::checker::globals::check_globals_write;
use crate::internal::consts::DECLARE_DIRECTIVES;
use crate::internal::consts::ENCODING_DECLARE_DIRECTIVE;
use crate::internal::consts::STRICT_TYPES_DECLARE_DIRECTIVE;
use crate::internal::consts::TICKS_DECLARE_DIRECTIVE;
use crate::internal::context::Context;

struct NamespaceCollector;

impl<'ast, 'arena> Walker<'ast, 'arena, Vec<&'ast Namespace<'arena>>> for NamespaceCollector {
    fn walk_out_namespace(&self, namespace: &'ast Namespace<'arena>, namespaces: &mut Vec<&'ast Namespace<'arena>>) {
        namespaces.push(namespace);
    }
}

#[inline]
pub fn check_top_level_statements<'ast, 'arena>(
    program: &'ast Program<'arena>,
    context: &mut Context<'_, 'ast, 'arena>,
) {
    let allow_empty_statements = context.version.is_supported(Feature::EmptyStatementsBeforeStrictTypes);
    let mut index = 0;
    let mut before = vec![];
    let mut previous = None;

    for statement in &program.statements {
        let is_empty = allow_empty_statements && is_empty_statement(statement, previous);
        previous = Some(statement);

        if !is_empty
            && !matches!(
                statement,
                Statement::Declare(_)
                    | Statement::OpeningTag(_)
                    | Statement::Inline(Inline { kind: InlineKind::Shebang, .. })
            )
        {
            index += 1;

            before.push(statement.span());

            continue;
        }

        if index == 0 {
            continue;
        }

        if let Statement::Declare(declare) = statement {
            for item in &declare.items {
                if item.name.value.eq_ignore_ascii_case(STRICT_TYPES_DECLARE_DIRECTIVE) {
                    context.report(
                        Issue::error("Strict type declaration must be the first statement in the file.")
                            .with_annotation(
                                Annotation::primary(declare.span()).with_message("Strict type declaration found here."),
                            )
                            .with_annotations(before.iter().map(|span| {
                                Annotation::secondary(*span)
                                    .with_message("This statement appears before the strict type declaration.")
                            }))
                            .with_help("Move all statements before the strict type declaration to after it."),
                    );
                }
            }
        }
    }

    let mut index = 0;
    let mut before = vec![];
    let mut previous = None;

    for statement in &program.statements {
        let is_empty = is_empty_statement(statement, previous);
        previous = Some(statement);

        if !is_empty
            && !matches!(
                statement,
                Statement::Declare(_)
                    | Statement::Namespace(_)
                    | Statement::OpeningTag(_)
                    | Statement::Inline(Inline { kind: InlineKind::Shebang, .. })
            )
        {
            index += 1;

            before.push(statement.span());

            continue;
        }

        if index == 0 {
            continue;
        }

        if let Statement::Namespace(namespace) = statement {
            context.report(
                Issue::error("Namespace must be the first statement in the file.")
                    .with_annotation(
                        Annotation::primary(namespace.span()).with_message("Namespace statement found here."),
                    )
                    .with_annotations(before.iter().map(|span| {
                        Annotation::secondary(*span)
                            .with_message("This statement appears before the namespace declaration.")
                    }))
                    .with_help("Move all statements before the namespace declaration to after it."),
            );
        }
    }

    check_use_statements(&program.statements, context);

    let mut namespaces = vec![];
    NamespaceCollector.walk_program(program, &mut namespaces);

    let mut last_unbraced = None;
    let mut last_braced = None;

    for namespace in namespaces {
        let mut namespace_span = namespace.namespace.span();
        if let Some(name) = &namespace.name {
            namespace_span = namespace_span.join(name.span());
        }

        match &namespace.body {
            NamespaceBody::Implicit(body) => {
                if namespace.name.is_none() {
                    context.report(
                        Issue::error("Unbraced namespace must be named.")
                            .with_annotation(
                                Annotation::primary(namespace.span().join(body.terminator.span()))
                                    .with_message("Unnamed unbraced namespace."),
                            )
                            .with_annotation(
                                Annotation::secondary(body.span()).with_message("Namespace body without a name."),
                            )
                            .with_help("Add a name to the unbraced namespace."),
                    );
                }

                last_unbraced = Some((namespace_span, body.span()));
                if let Some((last_namespace_span, last_body_span)) = last_braced {
                    context.report(
                        Issue::error("Cannot mix unbraced namespace declarations with braced namespace declarations.")
                            .with_annotation(
                                Annotation::primary(namespace_span)
                                    .with_message("This is an unbraced namespace declaration."),
                            )
                            .with_annotations([
                                Annotation::primary(last_namespace_span)
                                    .with_message("Previous braced namespace declaration."),
                                Annotation::secondary(last_body_span).with_message("Braced namespace body."),
                                Annotation::secondary(body.span()).with_message("Unbraced namespace body."),
                            ])
                            .with_help(
                                "Use consistent namespace declaration styles: either all braced or all unbraced.",
                            ),
                    );
                }
            }
            NamespaceBody::BraceDelimited(body) => {
                last_braced = Some((namespace_span, body.span()));

                if let Some((last_namespace_span, last_body_span)) = last_unbraced {
                    context.report(
                        Issue::error("Cannot mix braced namespace declarations with unbraced namespace declarations.")
                            .with_annotation(
                                Annotation::primary(namespace_span)
                                    .with_message("This is a braced namespace declaration."),
                            )
                            .with_annotations([
                                Annotation::primary(last_namespace_span)
                                    .with_message("Previous unbraced namespace declaration."),
                                Annotation::secondary(last_body_span).with_message("Unbraced namespace body."),
                                Annotation::secondary(body.span()).with_message("Braced namespace body."),
                            ])
                            .with_help(
                                "Use consistent namespace declaration styles: either all braced or all unbraced.",
                            ),
                    );
                }
            }
        }
    }
}

#[inline]
fn is_empty_statement(statement: &Statement<'_>, previous: Option<&Statement<'_>>) -> bool {
    match statement {
        Statement::Noop(_) | Statement::ClosingTag(_) => true,
        Statement::Inline(inline) => {
            matches!(previous, Some(Statement::ClosingTag(_)))
                && matches!(inline.value, [b'\n'] | [b'\r', b'\n'] | [b'\r'])
        }
        _ => false,
    }
}

#[inline]
pub fn check_declare(declare: &Declare, context: &mut Context<'_, '_, '_>) {
    for item in &declare.items {
        let name = item.name.value;
        let lowered = name.to_ascii_lowercase();

        match lowered.as_slice() {
            STRICT_TYPES_DECLARE_DIRECTIVE => {
                let value = match &item.value {
                    Expression::Literal(Literal::Integer(LiteralInteger { value, .. })) => *value,
                    _ => None,
                };

                if !matches!(value, Some(0 | 1)) {
                    context.report(
                        Issue::error("The `strict_types` directive must be set to either `0` or `1`.")
                            .with_annotation(
                                Annotation::primary(item.value.span())
                                    .with_message("Invalid value assigned to the directive."),
                            )
                            .with_note("The `strict_types` directive controls strict type enforcement and only accepts `0` (disabled) or `1` (enabled).")
                            .with_help("Set the directive value to either `0` or `1`."),
                    );
                }

                if context.ancestors.len() > 2 {
                    // get the span of the parent, and label it.
                    let parent = context.ancestors[context.ancestors.len() - 2];

                    context.report(
                        Issue::error("The `strict_types` directive must be declared at the top level.")
                            .with_annotation(
                                Annotation::primary(declare.span()).with_message("Directive declared here."),
                            )
                            .with_annotation(
                                Annotation::secondary(parent)
                                    .with_message("This statement should follow the `strict_types` directive."),
                            )
                            .with_help("Move the `strict_types` declaration to the top level of the file."),
                    );
                }
            }
            TICKS_DECLARE_DIRECTIVE => {
                if !matches!(item.value, Expression::Literal(Literal::Integer(_))) {
                    context.report(
                        Issue::error("The `ticks` directive must be set to a literal integer.")
                            .with_annotation(
                                Annotation::primary(item.value.span())
                                    .with_message("Invalid value assigned to the directive."),
                            )
                            .with_note(
                                "The `ticks` directive requires a literal integer value to specify the tick interval.",
                            )
                            .with_help("Provide a literal integer value for the `ticks` directive."),
                    );
                }
            }
            ENCODING_DECLARE_DIRECTIVE => {
                if !matches!(item.value, Expression::Literal(Literal::String(_))) {
                    context.report(
                        Issue::error("The `encoding` declare directive must be set to a literal string")
                            .with_annotation(
                                Annotation::primary(item.value.span())
                                    .with_message("Invalid value assigned to the directive."),
                            )
                            .with_note("The `encoding` directive requires a literal string value to specify the character encoding.")
                            .with_help("Provide a literal string value for the `encoding` directive."),
                    );
                }
            }
            _ => {
                let mut directives = Vec::new();
                for (i, d) in DECLARE_DIRECTIVES.iter().enumerate() {
                    if i > 0 {
                        directives.extend_from_slice(b"`, `");
                    }
                    directives.extend_from_slice(d);
                }
                let directives = BytesDisplay(&directives);
                let name = BytesDisplay(name);

                context.report(
                    Issue::error(format!(
                        "`{name}` is not a supported `declare` directive. Supported directives are: `{directives}`."
                    ))
                    .with_annotation(
                        Annotation::primary(item.name.span()).with_message("Unsupported directive used here."),
                    )
                    .with_note("Only specific directives are allowed in `declare` statements.")
                    .with_help(format!("Use one of the supported directives: `{directives}`.")),
                );
            }
        }
    }
}

#[inline]
pub fn check_namespace(namespace: &Namespace, context: &mut Context<'_, '_, '_>) {
    if context.ancestors.len() > 2 {
        // get the span of the parent, and label it.
        let parent = context.ancestors[context.ancestors.len() - 2];

        context.report(
            Issue::error("Namespace declaration must be at the top level.")
                .with_annotation(Annotation::primary(namespace.span()).with_message("Namespace declared here."))
                .with_annotation(
                    Annotation::secondary(parent)
                        .with_message("This statement should come after the namespace declaration."),
                )
                .with_note(
                    "Namespace declarations define the scope of the code and should always appear at the top level.",
                )
                .with_help("Move the namespace declaration to the top level of the file."),
        );
    }

    check_use_statements(namespace.statements(), context);
}

#[inline]
fn check_use_statements(statements: &Sequence<'_, Statement<'_>>, context: &mut Context<'_, '_, '_>) {
    let mut imports: Vec<(NameKind, &[u8], Span)> = vec![];

    for statement in statements {
        let Statement::Use(r#use) = statement else {
            continue;
        };

        let items: Vec<(NameKind, &UseItem)> = match &r#use.items {
            UseItems::Sequence(sequence) => sequence.items.iter().map(|item| (NameKind::Default, item)).collect(),
            UseItems::TypedSequence(sequence) => {
                sequence.items.iter().map(|item| (use_type_kind(&sequence.r#type), item)).collect()
            }
            UseItems::TypedList(list) => list.items.iter().map(|item| (use_type_kind(&list.r#type), item)).collect(),
            UseItems::MixedList(list) => list
                .items
                .iter()
                .map(|mixed| (mixed.r#type.as_ref().map_or(NameKind::Default, use_type_kind), &mixed.item))
                .collect(),
        };

        for (kind, item) in items {
            let alias = match &item.alias {
                Some(alias) => {
                    if item.name.last_segment().eq_ignore_ascii_case(b"AllowDynamicProperties") {
                        context.allow_dynamic_properties_aliased = true;
                    }

                    alias.identifier.value
                }
                None => item.name.last_segment(),
            };

            let previous = imports.iter().find_map(|(previous_kind, previous_alias, span)| {
                let same_alias = if kind.is_case_sensitive() {
                    alias == *previous_alias
                } else {
                    alias.eq_ignore_ascii_case(previous_alias)
                };

                (*previous_kind == kind && same_alias).then_some(*span)
            });

            let Some(previous) = previous else {
                imports.push((kind, alias, item.span()));

                continue;
            };

            let kind = if kind.is_function() {
                "function "
            } else if kind.is_constant() {
                "const "
            } else {
                ""
            };
            let name = BytesDisplay(context.get_name(item.name.span().start));
            let alias = BytesDisplay(alias);

            context.report(
                Issue::error(format!("Cannot use {kind}`{name}` as `{alias}` because the name is already in use."))
                    .with_annotation(
                        Annotation::primary(item.span()).with_message(format!("`{alias}` is imported again here.")),
                    )
                    .with_annotation(
                        Annotation::secondary(previous).with_message(format!("`{alias}` is first imported here.")),
                    )
                    .with_help("Remove one of the imports, or import one of them under a different alias."),
            );
        }
    }
}

#[inline]
fn use_type_kind(r#type: &UseType) -> NameKind {
    match r#type {
        UseType::Function(_) => NameKind::Function,
        UseType::Const(_) => NameKind::Constant,
    }
}

#[inline]
pub fn check_goto<'ast, 'arena>(goto: &'ast Goto<'arena>, context: &mut Context<'_, 'ast, 'arena>) {
    let program = context.program;
    let (label_names, all_labels) = context.labels.get_or_insert_with(|| {
        let labels =
            Node::Program(program).filter_map(|node| if let Node::Label(label) = node { Some(*label) } else { None });
        (labels.iter().map(|label| label.name.value).collect(), labels)
    });

    if label_names.contains(goto.label.value) {
        return;
    }

    // If we reach this point, the label was not found.
    // Attempt to find a label with the same name but different case.
    // If found, suggest the correct label.
    let going_to = goto.label.value;
    let mut suggestions = vec![];

    for label in all_labels {
        let label_name = label.name.value;
        if label.name.value.eq_ignore_ascii_case(going_to) {
            suggestions.push((label_name, label.name.span));
        }
    }

    let going_to_display = BytesDisplay(going_to);
    let mut issue = Issue::error(format!("Undefined `goto` label `{going_to_display}`."))
        .with_annotation(Annotation::primary(goto.label.span).with_message("This `goto` label is not defined."))
        .with_annotations(suggestions.iter().map(|(name, span)| {
            Annotation::secondary(*span).with_message(format!("Did you mean `{}`?", BytesDisplay(name)))
        }));

    if suggestions.len() == 1 {
        issue = issue.with_note(format!(
            "The `goto` label `{}` was not found. Did you mean `{}`?",
            going_to_display,
            BytesDisplay(suggestions[0].0)
        ));
    } else if !suggestions.is_empty() {
        let names =
            suggestions.iter().map(|(name, _)| format!("`{}`", BytesDisplay(name))).collect::<Vec<_>>().join(", ");
        issue = issue.with_note(format!(
            "The `goto` label `{going_to_display}` was not found. Did you mean one of the following: {names}?"
        ));
    }

    context.report(issue);
}

#[inline]
pub fn check_global(global: &Global, context: &mut Context<'_, '_, '_>) {
    for variable in &global.variables {
        if let Variable::Direct(variable) = variable {
            check_this_variable(variable, "Cannot use `$this` as a global variable.", context);
        }
    }
}

#[inline]
pub fn check_static(r#static: &Static, context: &mut Context<'_, '_, '_>) {
    for item in &r#static.items {
        check_this_variable(item.variable(), "Cannot use `$this` as a static variable.", context);

        if let StaticItem::Concrete(item) = item
            && !context.version.is_supported(Feature::NonConstantStaticVariableInitializers)
            && !item.value.is_constant(&context.version, true)
        {
            context.report(
                Issue::error("Before PHP 8.3, a static variable can only start as a constant expression.")
                    .with_annotation(
                        Annotation::primary(item.value.span()).with_message("This is not a constant expression."),
                    )
                    .with_help("Use a constant expression. It may contain `new` since PHP 8.1."),
            );
        }
    }
}

#[inline]
pub fn check_unset(unset: &Unset, context: &mut Context<'_, '_, '_>) {
    for value in &unset.values {
        if let Expression::Variable(Variable::Direct(variable)) = value {
            check_this_variable(variable, "Cannot unset `$this`.", context);
        }

        check_globals_write(value, context);
    }
}
