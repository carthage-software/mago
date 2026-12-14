use indoc::indoc;
use mago_allocator::Arena;
use schemars::JsonSchema;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Expression;
use mago_syntax::cst::ForBody;
use mago_syntax::cst::ForeachBody;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Statement;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::WhileBody;
use mago_text_edit::Safety;
use mago_text_edit::TextEdit;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct NoEmptyLoopRule {
    meta: &'static RuleMeta,
    cfg: NoEmptyLoopConfig,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, JsonSchema)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, rename_all = "kebab-case", deny_unknown_fields))]
pub struct NoEmptyLoopConfig {
    pub level: Level,
}

impl Default for NoEmptyLoopConfig {
    fn default() -> Self {
        Self { level: Level::Note }
    }
}

impl Config for NoEmptyLoopConfig {
    fn level(&self) -> Level {
        self.level
    }
}

impl LintRule for NoEmptyLoopRule {
    type Config = NoEmptyLoopConfig;

    fn meta() -> &'static RuleMeta {
        const META: RuleMeta = RuleMeta {
            name: "No Empty Loop",
            code: "no-empty-loop",
            description: indoc! {r"
                Detects loops (`for`, `foreach`, `while`, `do-while`) that have an empty body. An empty
                loop body does not perform any actions and is likely a mistake or redundant code.

                The fix is marked as unsafe because removing the loop also removes the evaluation of its
                header (function calls, assignments, increments), which can change behavior.
            "},
            good_example: indoc! {r"
                <?php

                foreach ($items as $item) {
                    process($item);
                }
            "},
            bad_example: indoc! {r"
                <?php

                while (should_wait()) {
                    // Empty loop body
                }
            "},
            category: Category::Redundancy,

            requirements: RuleRequirements::None,
        };

        &META
    }

    fn targets() -> &'static [NodeKind] {
        const TARGETS: &[NodeKind] = &[NodeKind::For, NodeKind::Foreach, NodeKind::While, NodeKind::DoWhile];

        TARGETS
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let is_empty = match node {
            Node::For(for_loop) => match &for_loop.body {
                ForBody::Statement(stmt) => is_statement_empty(stmt),
                ForBody::ColonDelimited(body) => are_statements_empty(body.statements.as_slice()),
            },
            Node::Foreach(foreach) => {
                if matches!(
                    foreach.target.value(),
                    Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::Reference(_), .. })
                ) {
                    return;
                }

                match &foreach.body {
                    ForeachBody::Statement(stmt) => is_statement_empty(stmt),
                    ForeachBody::ColonDelimited(body) => are_statements_empty(body.statements.as_slice()),
                }
            }
            Node::While(while_loop) => match &while_loop.body {
                WhileBody::Statement(stmt) => is_statement_empty(stmt),
                WhileBody::ColonDelimited(body) => are_statements_empty(body.statements.as_slice()),
            },
            Node::DoWhile(do_while) => is_statement_empty(do_while.statement),
            _ => return,
        };

        if !is_empty {
            return;
        }

        let issue = Issue::new(self.cfg.level, "Loop body is empty.")
            .with_code(self.meta.code)
            .with_annotation(
                Annotation::primary(node.span()).with_message("This loop body is empty and performs no actions"),
            )
            .with_note("Empty loops are often a sign of a logic error or dead code.")
            .with_help("Consider removing this loop or adding meaningful logic to its body.");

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

        ctx.collector.propose(issue, |edits| {
            let edit =
                if is_braceless_body { TextEdit::replace(node.span(), "{}") } else { TextEdit::delete(node.span()) };

            edits.push(edit.with_safety(Safety::Unsafe));
        });
    }
}

#[inline]
fn is_statement_empty(statement: &Statement) -> bool {
    match statement {
        Statement::Block(block) => are_statements_empty(block.statements.as_slice()),
        Statement::Noop(_) => true,
        _ => false,
    }
}

#[inline]
fn are_statements_empty(statements: &[Statement]) -> bool {
    statements.is_empty() || statements.iter().all(is_statement_empty)
}

#[cfg(test)]
mod tests {
    use indoc::indoc;
    use mago_text_edit::Safety;

    use super::NoEmptyLoopRule;
    use crate::rule::tests::collect_issues;
    use crate::settings::Settings;
    use crate::test_lint_failure;
    use crate::test_lint_fix;
    use crate::test_lint_success;

    test_lint_success! {
        name = empty_foreach_by_reference_binds_references,
        rule = NoEmptyLoopRule,
        code = indoc! {r"
            <?php

            foreach ($arguments as $key => &$value);
        "}
    }

    test_lint_failure! {
        name = empty_foreach_by_value,
        rule = NoEmptyLoopRule,
        code = indoc! {r"
            <?php

            foreach ($arguments as $key => $value);
        "}
    }

    #[test]
    fn fix_is_marked_unsafe() {
        let issues = collect_issues::<NoEmptyLoopRule, fn(&mut Settings)>(
            indoc! {r"
                <?php

                function drain($reader, $pool, array $items): void {
                    while ($reader->advance()) {}
                    while ($pool->addPending() && $pool->advanceIterator()) {}
                    for ($i = 0; $i < 10; $i++) {}
                    do {} while ($reader->advance());
                    foreach ($items as $item) {}
                }
            "},
            None,
            None,
        );

        assert_eq!(issues.len(), 5);

        for issue in issues.iter() {
            let edits: Vec<_> = issue.edits.values().collect();
            assert_eq!(edits.len(), 1);
            assert_eq!(edits[0].len(), 1);
            assert_eq!(edits[0][0].safety, Safety::Unsafe);
        }
    }

    test_lint_fix! {
        name = fix_keeps_a_body_for_a_braceless_parent,
        rule = NoEmptyLoopRule,
        code = indoc! {r"
            <?php

            foreach ([] as $x);
            while ($a) while (false);
            for ($i = 0; $i < 1; $i++) for (; false;);
            foreach ($items as $item) foreach ([] as $x);
            declare(ticks=1) while (false);
            do while (false); while ($a);
            if ($a) while (false);
            elseif ($b) while (false);
            else while (false);
        "},
        fixed = indoc! {r"
            <?php


            while ($a) {}
            for ($i = 0; $i < 1; $i++) {}
            foreach ($items as $item) {}
            declare(ticks=1) {}
            do {} while ($a);
            if ($a) {}
            elseif ($b) {}
            else {}
        "}
    }
}
