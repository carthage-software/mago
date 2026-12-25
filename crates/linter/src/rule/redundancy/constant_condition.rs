use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::IfBody;
use mago_syntax::cst::IfColonDelimitedBody;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Terminator;
use mago_syntax::utils::condition::is_falsy;
use mago_syntax::utils::condition::is_free_of_side_effects;
use mago_syntax::utils::condition::is_truthy;
use mago_syntax::utils::definition::statement_contains_only_definitions;
use mago_syntax::utils::definition::statement_sequence_contains_only_definitions;
use mago_text_edit::TextEdit;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct ConstantConditionRule {
    meta: &'static RuleMeta,
    cfg: ConstantConditionConfig,
}

level_config!(ConstantConditionConfig, Level::Help);

impl LintRule for ConstantConditionRule {
    type Config = ConstantConditionConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "Constant Condition",
            code: "constant-condition",
            description: indoc! {"
                Detects `if` statements where the condition is a constant that always
                evaluates to `true` or `false`.

                Such statements are redundant. If the condition is always `true`, the `if`
                wrapper is unnecessary. If it's always `false`, the enclosed code is dead
                and can be removed or refactored.
            "},
            good_example: indoc! {r#"
                <?php
                if ($variable > 10) {
                    echo "Greater than 10";
                }
            "#},
            bad_example: indoc! {r#"
                <?php
                if (true) {
                    echo "This will always run";
                }

                if (false) {
                    echo "This is dead code";
                }
            "#},
            category: Category::Redundancy,

            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::If]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::If(r#if) = node else {
            return;
        };

        let contents = ctx.source_file.contents.as_ref();
        let is_braceless_body = matches!(
            ctx.get_nth_parent(1),
            Some(
                Node::WhileBody(_)
                    | Node::ForBody(_)
                    | Node::ForeachBody(_)
                    | Node::DeclareBody(_)
                    | Node::DoWhile(_)
                    | Node::IfStatementBody(_)
                    | Node::IfStatementBodyElseIfClause(_)
                    | Node::IfStatementBodyElseClause(_)
            )
        );

        if is_truthy(r#if.condition) {
            let issue = Issue::new(self.cfg.level, "Redundant `if` statement.")
                .with_code(self.meta.code)
                .with_annotation(
                    Annotation::primary(r#if.condition.span()).with_message("This condition is always `true`"),
                )
                .with_note("The `if` wrapper is unnecessary as this code block will always be executed.")
                .with_help("Remove the `if` statement and unwrap the code block.");

            if !is_free_of_side_effects(r#if.condition) {
                ctx.collector.report(issue);

                return;
            }

            ctx.collector.propose(issue, |edits| {
                edits.push(TextEdit::delete(r#if.r#if.span.join(r#if.right_parenthesis)));

                match &r#if.body {
                    IfBody::Statement(body) => {
                        for clause in &body.else_if_clauses {
                            edits.push(delete_statement(contents, clause.span()));
                        }

                        if let Some(else_clause) = &body.else_clause {
                            edits.push(delete_statement(contents, else_clause.span()));
                        }
                    }
                    IfBody::ColonDelimited(body) => {
                        edits.push(open_statements(body.colon, is_braceless_body));

                        for clause in &body.else_if_clauses {
                            edits.push(TextEdit::delete(clause.span()));
                        }

                        if let Some(else_clause) = &body.else_clause {
                            edits.push(TextEdit::delete(else_clause.span()));
                        }

                        edits.push(close_statements(body, is_braceless_body));
                    }
                }
            });

            return;
        }

        if is_falsy(r#if.condition) {
            // Exclude `if (false)` blocks used for IDE stubs.
            match &r#if.body {
                IfBody::Statement(body)
                    if body.else_if_clauses.is_empty()
                        && body.else_clause.is_none()
                        && statement_contains_only_definitions(body.statement) =>
                {
                    return;
                }
                IfBody::ColonDelimited(body)
                    if body.else_if_clauses.is_empty()
                        && body.else_clause.is_none()
                        && statement_sequence_contains_only_definitions(&body.statements) =>
                {
                    return;
                }
                _ => {}
            }

            let issue = Issue::new(self.cfg.level, "Redundant `if` statement.")
                .with_code(self.meta.code)
                .with_annotation(
                    Annotation::primary(r#if.condition.span()).with_message("This condition is always `false`"),
                )
                .with_note("The body of this `if` is dead code as the condition is never met.")
                .with_help("Remove the `if` statement. The `else` or `elseif` branches may need to be promoted.");

            if !is_free_of_side_effects(r#if.condition) {
                ctx.collector.report(issue);

                return;
            }

            ctx.collector.propose(issue, |edits| match &r#if.body {
                IfBody::Statement(body) => {
                    if let Some(else_if_clause) = body.else_if_clauses.first() {
                        let span = r#if.r#if.span.join(else_if_clause.elseif.span());

                        edits.push(TextEdit::delete(span.start_offset()..(span.end_offset() - 2)));
                    } else if let Some(else_clause) = &body.else_clause {
                        let span = r#if.r#if.span.join(else_clause.r#else.span());

                        edits.push(TextEdit::delete(span));
                    } else {
                        edits.push(if is_braceless_body {
                            replace_statement(contents, r#if.span(), "{}")
                        } else {
                            delete_statement(contents, r#if.span())
                        });
                    }
                }
                IfBody::ColonDelimited(body) => {
                    if let Some(else_if_clause) = body.else_if_clauses.first() {
                        let span = r#if.r#if.span.join(else_if_clause.elseif.span());

                        edits.push(TextEdit::delete(span.start_offset()..(span.end_offset() - 2)));
                    } else if let Some(else_clause) = &body.else_clause {
                        edits.push(open_statements(r#if.r#if.span.join(else_clause.colon.span()), is_braceless_body));
                        edits.push(close_statements(body, is_braceless_body));
                    } else {
                        edits.push(if is_braceless_body {
                            replace_statement(contents, r#if.span(), "{}")
                        } else {
                            delete_statement(contents, r#if.span())
                        });
                    }
                }
            });
        }
    }
}

/// Deletes a statement, except for a closing tag at its end.
fn delete_statement(contents: &[u8], span: Span) -> TextEdit {
    replace_statement(contents, span, "")
}

/// Replaces a statement, except for a closing tag at its end.
fn replace_statement(contents: &[u8], span: Span, replacement: &str) -> TextEdit {
    let range = span.to_range();
    let end = if contents[span.to_range_usize()].ends_with(b"?>") { range.end - 2 } else { range.end };

    TextEdit::replace(range.start..end, replacement)
}

/// Replaces the start of an alternative syntax body, up to its colon.
///
/// The parent keeps only one statement of the body when it has no braces of its own.
fn open_statements(span: Span, is_braceless_body: bool) -> TextEdit {
    TextEdit::replace(span, if is_braceless_body { "{" } else { "" })
}

/// Replaces the `endif` of an alternative syntax body, and its terminator unless that is a closing tag.
fn close_statements(body: &IfColonDelimitedBody<'_>, is_braceless_body: bool) -> TextEdit {
    let span = match &body.terminator {
        Terminator::Semicolon(semicolon) => body.endif.span().join(*semicolon),
        _ => body.endif.span(),
    };

    TextEdit::replace(span, if is_braceless_body { "}" } else { "" })
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::ConstantConditionRule;
    use crate::rule::tests::collect_issues;
    use crate::settings::Settings;
    use crate::test_lint_fix;
    use crate::test_lint_success;

    test_lint_success! {
        name = condition_is_not_constant,
        rule = ConstantConditionRule,
        code = indoc! {r"
            <?php

            if ($a xor true) {}
            if (false xor $a) {}
            if ($a ??= []) {}
            if ($a ??= true) {}
            if ($a |= false) {}
            if ([...$a]) {}
            if ([...$a, ...$b]) {}
        "}
    }

    #[test]
    fn condition_with_side_effects_has_no_fix() {
        let issues = collect_issues::<ConstantConditionRule, fn(&mut Settings)>(
            indoc! {r"
                <?php

                if ($a = [1, 2]) {}
                if ($a = false) {}
                if ([foo()]) {}
                if (foo() || true) {}
                if (foo() && false) {}
                if (['a' => $i++]) {}
            "},
            None,
            None,
        );

        assert_eq!(issues.len(), 6);

        for issue in issues.iter() {
            assert!(issue.edits.is_empty());
        }
    }

    test_lint_fix! {
        name = fix_constant_conditions,
        rule = ConstantConditionRule,
        code = indoc! {r"
            <?php

            if (true) { a(); } elseif ($a) { b(); } else { c(); }
            if (false) { a(); } elseif ($a) { b(); } else { c(); }
            if (false) { a(); } else { b(); }
            if (true || foo()) { a(); }
            if (false && foo()) { a(); }
            if (true): a(); else: b(); endif;
            if (false): a(); else: b(); endif;
        "},
        fixed = indoc! {r"
            <?php

             { a(); }  
            if ($a) { b(); } else { c(); }
             { b(); }
             { a(); }

             a();  
             b(); 
        "}
    }

    test_lint_fix! {
        name = fix_keeps_a_body_for_a_braceless_parent,
        rule = ConstantConditionRule,
        code = indoc! {r"
            <?php

            if ($a) { a(); } else if (false) { b(); }
            c();
            if ($a) if (false) a();
            c();
            foreach ($a as $b) if (false): a(); endif;
            c();
            while ($a) if (true): a(); b(); endif;
            while ($a) if (false): a(); else: b(); c(); endif;
            while ($a) if (true) a(); else b();
        "},
        fixed = indoc! {r"
            <?php

            if ($a) { a(); } else {}
            c();
            if ($a) {}
            c();
            foreach ($a as $b) {}
            c();
            while ($a) { a(); b(); }
            while ($a) { b(); c(); }
            while ($a)  a(); 
        "}
    }

    test_lint_fix! {
        name = fix_keeps_the_closing_tag,
        rule = ConstantConditionRule,
        code = indoc! {r"
            <?php if (false): ?>
            <p>1</p>
            <?php endif ?>
            <?php if (true): ?>
            <p>2</p>
            <?php endif ?>
            <?php if (false) a() ?>
            <?php if (true) a(); else b() ?>
            <p>3</p>
        "},
        fixed = indoc! {r"
            <?php ?>
            <?php  ?>
            <p>2</p>
            <?php  ?>
            <?php ?>
            <?php  a(); ?>
            <p>3</p>
        "}
    }
}
