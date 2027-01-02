use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::IfBody;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Statement;
use mago_syntax::utils::condition::is_falsy;
use mago_syntax::utils::condition::is_free_of_side_effects;
use mago_syntax::utils::condition::is_truthy;
use mago_syntax::utils::definition::statement_contains_only_definitions;
use mago_syntax::utils::definition::statement_sequence_contains_only_definitions;
use mago_syntax::utils::statement_has_yield;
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

        if is_truthy(r#if.condition) {
            if r#if.body.else_if_statements().into_iter().chain(r#if.body.else_statements()).any(has_yield) {
                return;
            }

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
                            edits.push(TextEdit::delete(clause.span()));
                        }

                        if let Some(else_clause) = &body.else_clause {
                            edits.push(TextEdit::delete(else_clause.span()));
                        }
                    }
                    IfBody::ColonDelimited(body) => {
                        edits.push(TextEdit::delete(body.colon));

                        for clause in &body.else_if_clauses {
                            edits.push(TextEdit::delete(clause.span()));
                        }

                        if let Some(else_clause) = &body.else_clause {
                            edits.push(TextEdit::delete(else_clause.span()));
                        }

                        edits.push(TextEdit::delete(body.endif.span()));
                        edits.push(TextEdit::delete(body.terminator.span()));
                    }
                }
            });

            return;
        }

        if is_falsy(r#if.condition) {
            if has_yield(r#if.body.statements()) {
                return;
            }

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
                        edits.push(TextEdit::delete(r#if.span()));
                    }
                }
                IfBody::ColonDelimited(body) => {
                    if let Some(else_if_clause) = body.else_if_clauses.first() {
                        let span = r#if.r#if.span.join(else_if_clause.elseif.span());

                        edits.push(TextEdit::delete(span.start_offset()..(span.end_offset() - 2)));
                    } else if let Some(else_clause) = &body.else_clause {
                        edits.push(TextEdit::delete(r#if.r#if.span.join(else_clause.colon.span())));
                        edits.push(TextEdit::delete(body.endif.span()));
                        edits.push(TextEdit::delete(body.terminator.span()));
                    } else {
                        edits.push(TextEdit::delete(r#if.span()));
                    }
                }
            });
        }
    }
}

#[inline]
fn has_yield(statements: &[Statement<'_>]) -> bool {
    statements.iter().any(statement_has_yield)
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::ConstantConditionRule;
    use crate::rule::tests::collect_issues;
    use crate::settings::Settings;
    use crate::test_lint_failure;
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

    test_lint_success! {
        name = yield_that_never_runs_makes_a_generator,
        rule = ConstantConditionRule,
        code = indoc! {r"
            <?php

            function a(): Generator { if (false) { yield; } }
            function b(): Generator { if (false) yield 1; return 3; }
            function c(): Generator { if (false): yield; endif; }
            function d(): Generator { if (true) { return; } else { yield; } }
            function e(): Generator { if (true) { return; } elseif ($a) { yield; } }
        "}
    }

    test_lint_failure! {
        name = yield_that_stays_or_belongs_to_a_closure,
        rule = ConstantConditionRule,
        count = 3,
        code = indoc! {r"
            <?php

            function a(): Generator { if (true) { yield 1; } }
            function b(): Generator { if (false) { a(); } else { yield 1; } }
            function c(): void { if (false) { $a = function () { yield 1; }; } }
        "}
    }
}
