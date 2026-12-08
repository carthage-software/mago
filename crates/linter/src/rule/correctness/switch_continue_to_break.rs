use indoc::indoc;
use mago_allocator::Arena;
use schemars::JsonSchema;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Continue;
use mago_syntax::cst::DeclareBody;
use mago_syntax::cst::Expression;
use mago_syntax::cst::IfBody;
use mago_syntax::cst::Literal;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Statement;
use mago_text_edit::TextEdit;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct SwitchContinueToBreakRule {
    meta: &'static RuleMeta,
    cfg: SwitchContinueToBreakConfig,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, JsonSchema)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, rename_all = "kebab-case", deny_unknown_fields))]
pub struct SwitchContinueToBreakConfig {
    pub level: Level,
}

impl Default for SwitchContinueToBreakConfig {
    fn default() -> Self {
        Self { level: Level::Warning }
    }
}

impl Config for SwitchContinueToBreakConfig {
    fn default_enabled() -> bool {
        false
    }

    fn level(&self) -> Level {
        self.level
    }
}

impl LintRule for SwitchContinueToBreakRule {
    type Config = SwitchContinueToBreakConfig;

    fn meta() -> &'static RuleMeta {
        const META: RuleMeta = RuleMeta {
            name: "Switch Continue to Break",
            code: "switch-continue-to-break",
            description: indoc! {"
                Detects the use of `continue` inside a `switch` statement, which should
                be `break` instead.

                In PHP, `continue` inside a `switch` behaves the same as `break`, but
                using `continue` is misleading because it suggests continuing a loop.
                This also covers `continue N` when its target is a `switch`, which PHP
                warns about.
            "},
            good_example: indoc! {r"
                <?php

                switch ($value) {
                    case 1:
                        echo 'one';
                        break;
                }
            "},
            bad_example: indoc! {r"
                <?php

                switch ($value) {
                    case 1:
                        echo 'one';
                        continue;
                }
            "},
            category: Category::Correctness,
            requirements: RuleRequirements::None,
        };

        &META
    }

    fn targets() -> &'static [NodeKind] {
        const TARGETS: &[NodeKind] = &[NodeKind::Switch];

        TARGETS
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::Switch(switch) = node else {
            return;
        };

        for case in switch.body.cases() {
            for r#continue in find_switch_continues_in_statements(case.statements(), 1) {
                let issue =
                    Issue::new(self.cfg.level(), "Use `break` instead of `continue` inside a `switch` statement")
                        .with_code(self.meta.code)
                        .with_annotation(
                            Annotation::primary(r#continue.r#continue.span())
                                .with_message("`continue` behaves the same as `break` in a switch"),
                        )
                        .with_note("In PHP, `continue` inside a `switch` is equivalent to `break`, but is misleading.")
                        .with_help("Replace `continue` with `break`");

                ctx.collector.propose(issue, |edits| {
                    edits.push(TextEdit::replace(r#continue.r#continue.span(), "break"));
                });
            }
        }
    }
}

#[inline]
fn find_switch_continues_in_statements<'ast, 'arena>(
    statements: &'ast [Statement<'arena>],
    depth: u64,
) -> Vec<&'ast Continue<'arena>> {
    let mut continues = vec![];

    for statement in statements {
        continues.extend(find_switch_continues_in_statement(statement, depth));
    }

    continues
}

#[inline]
fn find_switch_continues_in_statement<'ast, 'arena>(
    statement: &'ast Statement<'arena>,
    depth: u64,
) -> Vec<&'ast Continue<'arena>> {
    match statement {
        Statement::Namespace(namespace) => {
            find_switch_continues_in_statements(namespace.statements().as_slice(), depth)
        }
        Statement::Block(block) => find_switch_continues_in_statements(block.statements.as_slice(), depth),
        Statement::Declare(declare) => match &declare.body {
            DeclareBody::Statement(statement) => find_switch_continues_in_statement(statement, depth),
            DeclareBody::ColonDelimited(body) => find_switch_continues_in_statements(body.statements.as_slice(), depth),
        },
        Statement::Try(r#try) => {
            let mut continues = find_switch_continues_in_statements(r#try.block.statements.as_slice(), depth);

            for catch_clause in &r#try.catch_clauses {
                continues.extend(find_switch_continues_in_statements(catch_clause.block.statements.as_slice(), depth));
            }

            if let Some(finally_clause) = &r#try.finally_clause {
                continues
                    .extend(find_switch_continues_in_statements(finally_clause.block.statements.as_slice(), depth));
            }

            continues
        }
        Statement::If(r#if) => match &r#if.body {
            IfBody::Statement(body) => {
                let mut continues = find_switch_continues_in_statement(body.statement, depth);

                for else_if_clause in &body.else_if_clauses {
                    continues.extend(find_switch_continues_in_statement(else_if_clause.statement, depth));
                }

                if let Some(else_clause) = &body.else_clause {
                    continues.extend(find_switch_continues_in_statement(else_clause.statement, depth));
                }

                continues
            }
            IfBody::ColonDelimited(body) => {
                let mut continues = find_switch_continues_in_statements(body.statements.as_slice(), depth);

                for else_if_clause in &body.else_if_clauses {
                    continues.extend(find_switch_continues_in_statements(else_if_clause.statements.as_slice(), depth));
                }

                if let Some(else_clause) = &body.else_clause {
                    continues.extend(find_switch_continues_in_statements(else_clause.statements.as_slice(), depth));
                }

                continues
            }
        },
        Statement::Continue(r#continue) if continue_level(r#continue) == Some(depth) => vec![r#continue],
        Statement::Foreach(foreach) => find_switch_continues_in_statements(foreach.body.statements(), depth + 1),
        Statement::For(r#for) => find_switch_continues_in_statements(r#for.body.statements(), depth + 1),
        Statement::While(r#while) => find_switch_continues_in_statements(r#while.body.statements(), depth + 1),
        Statement::DoWhile(do_while) => find_switch_continues_in_statement(do_while.statement, depth + 1),
        Statement::Switch(switch) => switch
            .body
            .cases()
            .iter()
            .flat_map(|case| find_switch_continues_in_statements(case.statements(), depth + 1))
            .collect(),
        _ => vec![],
    }
}

#[inline]
fn continue_level(r#continue: &Continue<'_>) -> Option<u64> {
    match r#continue.level {
        None => Some(1),
        Some(Expression::Literal(Literal::Integer(literal))) => literal.value,
        Some(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::SwitchContinueToBreakRule;
    use crate::test_lint_failure;
    use crate::test_lint_success;

    test_lint_success! {
        name = break_in_switch_is_ok,
        rule = SwitchContinueToBreakRule,
        code = indoc! {r"
            <?php

            switch ($value) {
                case 1:
                    echo 'one';
                    break;
                default:
                    echo 'other';
                    break;
            }
        "}
    }

    test_lint_failure! {
        name = continue_in_switch_is_bad,
        rule = SwitchContinueToBreakRule,
        code = indoc! {r"
            <?php

            switch ($value) {
                case 1:
                    echo 'one';
                    continue;
            }
        "}
    }

    test_lint_failure! {
        name = continue_1_in_switch_is_bad,
        rule = SwitchContinueToBreakRule,
        code = indoc! {r"
            <?php

            switch ($value) {
                case 1:
                    echo 'one';
                    continue 1;
            }
        "}
    }

    test_lint_success! {
        name = continue_2_in_switch_is_ok,
        rule = SwitchContinueToBreakRule,
        code = indoc! {r"
            <?php

            foreach ($items as $item) {
                switch ($item) {
                    case 1:
                        continue 2;
                }
            }
        "}
    }

    test_lint_failure! {
        name = nested_continue_in_switch_is_bad,
        rule = SwitchContinueToBreakRule,
        code = indoc! {r"
            <?php

            switch ($value) {
                case 1:
                    if ($cond) {
                        continue;
                    }
                    break;
            }
        "}
    }

    test_lint_failure! {
        name = continue_2_targeting_outer_switch_is_bad,
        rule = SwitchContinueToBreakRule,
        code = indoc! {r"
            <?php

            switch ($value) {
                case 1:
                    switch ($other) {
                        case 2:
                            continue 2;
                    }
                    break;
            }
        "}
    }

    test_lint_failure! {
        name = continue_2_from_loop_inside_switch_is_bad,
        rule = SwitchContinueToBreakRule,
        code = indoc! {r"
            <?php

            switch ($value) {
                case 1:
                    foreach ($items as $item) {
                        continue 2;
                    }
                    break;
            }
        "}
    }

    test_lint_success! {
        name = continue_3_past_switches_to_loop_is_ok,
        rule = SwitchContinueToBreakRule,
        code = indoc! {r"
            <?php

            foreach ($items as $item) {
                switch ($value) {
                    case 1:
                        switch ($other) {
                            case 2:
                                continue 3;
                        }
                        break;
                }
            }
        "}
    }

    test_lint_success! {
        name = continue_inside_nested_loop_is_ok,
        rule = SwitchContinueToBreakRule,
        code = indoc! {r"
            <?php

            switch ($value) {
                case 1:
                    while ($cond) {
                        continue;
                    }
                    break;
            }
        "}
    }
}
