use indoc::indoc;
use mago_allocator::Arena;
use schemars::JsonSchema;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::AnonymousClass;
use mago_syntax::cst::ArrowFunction;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Closure;
use mago_syntax::cst::Conditional;
use mago_syntax::cst::Expression;
use mago_syntax::cst::ForBody;
use mago_syntax::cst::ForeachBody;
use mago_syntax::cst::If;
use mago_syntax::cst::IfBody;
use mago_syntax::cst::MethodBody;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Statement;
use mago_syntax::cst::SwitchBody;
use mago_syntax::cst::SwitchCase;
use mago_syntax::cst::WhileBody;
use mago_syntax::walker::Walker;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

const DEFAULT_THRESHOLD: u64 = 200;

#[derive(Debug, Clone)]
pub struct ExcessiveNPathComplexityRule {
    meta: &'static RuleMeta,
    cfg: ExcessiveNPathComplexityConfig,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, JsonSchema)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, rename_all = "kebab-case", deny_unknown_fields))]
pub struct ExcessiveNPathComplexityConfig {
    pub level: Level,
    pub threshold: u64,
}

impl Default for ExcessiveNPathComplexityConfig {
    fn default() -> Self {
        Self { level: Level::Warning, threshold: DEFAULT_THRESHOLD }
    }
}

impl Config for ExcessiveNPathComplexityConfig {
    fn level(&self) -> Level {
        self.level
    }

    fn default_enabled() -> bool {
        false
    }
}

impl LintRule for ExcessiveNPathComplexityRule {
    type Config = ExcessiveNPathComplexityConfig;

    fn meta() -> &'static RuleMeta {
        const META: RuleMeta = RuleMeta {
            name: "Excessive NPath Complexity",
            code: "excessive-npath-complexity",
            description: indoc! {r"
                Detects functions and methods whose NPath complexity (the number of acyclic execution paths through the body) exceeds a configurable threshold.
            "},
            good_example: indoc! {r"
                <?php

                function greet(bool $formal, bool $loud): string {
                    if ($formal) {
                        return 'Good day';
                    }

                    return $loud ? 'HEY' : 'hi';
                }
            "},
            bad_example: indoc! {r"
                <?php

                function process(bool $a1, bool $a2, bool $a3, bool $a4, bool $a5, bool $a6, bool $a7, bool $a8): void {
                    if ($a1) { $x = 1; }
                    if ($a2) { $x = 2; }
                    if ($a3) { $x = 3; }
                    if ($a4) { $x = 4; }
                    if ($a5) { $x = 5; }
                    if ($a6) { $x = 6; }
                    if ($a7) { $x = 7; }
                    if ($a8) { $x = 8; }
                }
            "},
            category: Category::Maintainability,
            requirements: RuleRequirements::None,
        };

        &META
    }

    fn targets() -> &'static [NodeKind] {
        const TARGETS: &[NodeKind] = &[NodeKind::Method, NodeKind::Function];

        TARGETS
    }

    fn build(settings: &RuleSettings<ExcessiveNPathComplexityConfig>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let (kind, span, paths) = match node {
            Node::Function(function) => {
                ("function", function.span(), np_statements(function.body.statements.as_slice()))
            }
            Node::Method(method) => {
                let MethodBody::Concrete(body) = &method.body else {
                    return;
                };

                ("method", method.span(), np_statements(body.statements.as_slice()))
            }
            _ => return,
        };

        if paths <= self.cfg.threshold {
            return;
        }

        let issue = Issue::new(self.cfg.level, format!("The {kind} is too complex."))
            .with_code(self.meta.code)
            .with_annotation(Annotation::primary(span).with_message(format!(
                "This {kind} has an NPath complexity of {paths}, which exceeds the threshold of {}.",
                self.cfg.threshold
            )))
            .with_note("Each independent branch multiplies the number of paths that tests must cover.")
            .with_help(
                "Extract branches into well-named helper methods, or replace nested conditions with early returns.",
            );

        ctx.collector.report(issue);
    }
}

/// Number of acyclic paths through a sequence of statements (Nejmeh's NPath): the product of each statement's paths.
fn np_statements(statements: &[Statement<'_>]) -> u64 {
    statements.iter().fold(1, |paths, statement| paths.saturating_mul(np_statement(statement)))
}

fn np_statement(statement: &Statement<'_>) -> u64 {
    match statement {
        Statement::Block(block) => np_statements(block.statements.as_slice()),
        Statement::If(r#if) => np_if(r#if),
        Statement::While(r#while) => {
            let body = match &r#while.body {
                WhileBody::Statement(body) => np_statement(body),
                WhileBody::ColonDelimited(body) => np_statements(body.statements.as_slice()),
            };

            np_loop(logical_operators(r#while.condition), body)
        }
        Statement::DoWhile(r#do) => np_loop(logical_operators(r#do.condition), np_statement(r#do.statement)),
        Statement::For(r#for) => {
            let conditions: u64 = r#for.conditions.iter().map(|condition| logical_operators(condition)).sum();
            let body = match &r#for.body {
                ForBody::Statement(body) => np_statement(body),
                ForBody::ColonDelimited(body) => np_statements(body.statements.as_slice()),
            };

            np_loop(conditions, body)
        }
        Statement::Foreach(foreach) => {
            let body = match &foreach.body {
                ForeachBody::Statement(body) => np_statement(body),
                ForeachBody::ColonDelimited(body) => np_statements(body.statements.as_slice()),
            };

            np_loop(0, body)
        }
        Statement::Switch(switch) => {
            let cases = match &switch.body {
                SwitchBody::BraceDelimited(body) => body.cases.as_slice(),
                SwitchBody::ColonDelimited(body) => body.cases.as_slice(),
            };

            let has_default = cases.iter().any(SwitchCase::is_default);
            let paths: u64 = cases.iter().map(|case| np_statements(case.statements())).fold(0, u64::saturating_add);

            if has_default { paths } else { paths.saturating_add(1) }
        }
        Statement::Try(r#try) => {
            let try_paths = np_statements(r#try.block.statements.as_slice());
            let catch_paths = r#try
                .catch_clauses
                .iter()
                .map(|clause| np_statements(clause.block.statements.as_slice()))
                .fold(0, u64::saturating_add);
            let finally_paths =
                r#try.finally_clause.as_ref().map_or(1, |clause| np_statements(clause.block.statements.as_slice()));

            try_paths.saturating_add(catch_paths).saturating_mul(finally_paths)
        }
        Statement::Return(r#return) => r#return.value.map_or(1, |value| 1 + logical_operators(value)),
        Statement::Expression(expression) => 1 + logical_operators(expression.expression),
        _ => 1,
    }
}

fn np_if(r#if: &If<'_>) -> u64 {
    // Each branch is (condition, paths). The last else, when missing, is one empty path.
    let (branches, otherwise) = match &r#if.body {
        IfBody::Statement(body) => {
            let branches = std::iter::once((r#if.condition, np_statement(body.statement)))
                .chain(body.else_if_clauses.iter().map(|clause| (clause.condition, np_statement(clause.statement))))
                .collect::<Vec<_>>();
            let otherwise = body.else_clause.as_ref().map_or(1, |clause| np_statement(clause.statement));

            (branches, otherwise)
        }
        IfBody::ColonDelimited(body) => {
            let branches = std::iter::once((r#if.condition, np_statements(body.statements.as_slice())))
                .chain(
                    body.else_if_clauses
                        .iter()
                        .map(|clause| (clause.condition, np_statements(clause.statements.as_slice()))),
                )
                .collect::<Vec<_>>();
            let otherwise = body.else_clause.as_ref().map_or(1, |clause| np_statements(clause.statements.as_slice()));

            (branches, otherwise)
        }
    };

    // Folding from the last branch gives NP(if) = NP(cond) + NP(then) + NP(else), recursively for else-if chains.
    branches.into_iter().rev().fold(otherwise, |otherwise, (condition, paths)| {
        logical_operators(condition).saturating_add(paths).saturating_add(otherwise)
    })
}

/// A loop adds the empty path that skips it, on top of the body and the condition.
fn np_loop(condition: u64, body: u64) -> u64 {
    condition.saturating_add(body).saturating_add(1)
}

/// Counts the `&&`, `||`, `and`, `or` and ternary operators of an expression, which NPath adds as extra paths.
/// Closures, arrow functions and anonymous classes are separate scopes and are not counted.
fn logical_operators(expression: &Expression<'_>) -> u64 {
    let mut count = 0;
    LogicalOperatorCounter.walk_expression(expression, &mut count);

    count
}

struct LogicalOperatorCounter;

impl<'ast, 'arena> Walker<'ast, 'arena, u64> for LogicalOperatorCounter {
    fn walk_in_binary(&self, binary: &'ast Binary<'arena>, count: &mut u64) {
        if matches!(
            binary.operator,
            BinaryOperator::And(_) | BinaryOperator::Or(_) | BinaryOperator::LowAnd(_) | BinaryOperator::LowOr(_)
        ) {
            *count += 1;
        }
    }

    fn walk_in_conditional(&self, _: &'ast Conditional<'arena>, count: &mut u64) {
        *count += 1;
    }

    fn walk_closure(&self, _: &'ast Closure<'arena>, _: &mut u64) {}

    fn walk_arrow_function(&self, _: &'ast ArrowFunction<'arena>, _: &mut u64) {}

    fn walk_anonymous_class(&self, _: &'ast AnonymousClass<'arena>, _: &mut u64) {}
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::ExcessiveNPathComplexityRule;
    use crate::test_lint_failure;
    use crate::test_lint_success;

    macro_rules! threshold {
        ($n:expr) => {
            |s: &mut crate::settings::Settings| s.rules.excessive_npath_complexity.config.threshold = $n
        };
    }

    test_lint_success! {
        name = straight_line_code_has_one_path,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(1),
        code = indoc! {r"
            <?php

            function a() {
                $x = 1;
                return $x;
            }
        "}
    }

    test_lint_success! {
        name = if_without_else_has_two_paths,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a($c) {
                if ($c) { f(); }
            }
        "}
    }

    test_lint_failure! {
        name = if_without_else_over_threshold,
        rule = ExcessiveNPathComplexityRule,
        count = 1,
        settings = threshold!(1),
        code = indoc! {r"
            <?php

            function a($c) {
                if ($c) { f(); }
            }
        "}
    }

    test_lint_success! {
        name = if_else_has_two_paths,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a($c) {
                if ($c) { f(); } else { g(); }
            }
        "}
    }

    test_lint_success! {
        name = elseif_chain_has_three_paths,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(3),
        code = indoc! {r"
            <?php

            function a($c, $d) {
                if ($c) { f(); } elseif ($d) { g(); } else { h(); }
            }
        "}
    }

    test_lint_failure! {
        name = elseif_chain_over_threshold,
        rule = ExcessiveNPathComplexityRule,
        count = 1,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a($c, $d) {
                if ($c) { f(); } elseif ($d) { g(); } else { h(); }
            }
        "}
    }

    test_lint_success! {
        name = logical_operator_in_condition_adds_a_path,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(3),
        code = indoc! {r"
            <?php

            function a($c, $d) {
                if ($c && $d) { f(); }
            }
        "}
    }

    test_lint_failure! {
        name = logical_operator_in_condition_over_threshold,
        rule = ExcessiveNPathComplexityRule,
        count = 1,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a($c, $d) {
                if ($c || $d) { f(); }
            }
        "}
    }

    test_lint_success! {
        name = sequential_statements_multiply,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(4),
        code = indoc! {r"
            <?php

            function a($c, $d) {
                if ($c) { f(); }
                if ($d) { g(); }
            }
        "}
    }

    test_lint_failure! {
        name = sequential_statements_over_threshold,
        rule = ExcessiveNPathComplexityRule,
        count = 1,
        settings = threshold!(3),
        code = indoc! {r"
            <?php

            function a($c, $d) {
                if ($c) { f(); }
                if ($d) { g(); }
            }
        "}
    }

    test_lint_success! {
        name = nested_if_has_three_paths,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(3),
        code = indoc! {r"
            <?php

            function a($c, $d) {
                if ($c) {
                    if ($d) { f(); }
                }
            }
        "}
    }

    test_lint_failure! {
        name = nested_if_over_threshold,
        rule = ExcessiveNPathComplexityRule,
        count = 1,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a($c, $d) {
                if ($c) {
                    if ($d) { f(); }
                }
            }
        "}
    }

    test_lint_success! {
        name = colon_delimited_if_has_two_paths,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a($c) {
                if ($c):
                    f();
                else:
                    g();
                endif;
            }
        "}
    }

    test_lint_success! {
        name = while_loop_adds_one_path,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a($c) {
                while ($c) { f(); }
            }
        "}
    }

    test_lint_failure! {
        name = while_loop_over_threshold,
        rule = ExcessiveNPathComplexityRule,
        count = 1,
        settings = threshold!(1),
        code = indoc! {r"
            <?php

            function a($c) {
                while ($c) { f(); }
            }
        "}
    }

    test_lint_success! {
        name = for_loop_condition_operators_count,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(3),
        code = indoc! {r"
            <?php

            function a($c) {
                for ($i = 0; $i < 3 && $c; $i++) { f(); }
            }
        "}
    }

    test_lint_success! {
        name = foreach_adds_one_path,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a($items) {
                foreach ($items as $item) { f(); }
            }
        "}
    }

    test_lint_success! {
        name = do_while_counts_condition_and_loop,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(3),
        code = indoc! {r"
            <?php

            function a($c, $d) {
                do { f(); } while ($c || $d);
            }
        "}
    }

    test_lint_success! {
        name = switch_with_default_sums_cases,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a($x) {
                switch ($x) {
                    case 1:
                        f();
                        break;
                    default:
                        g();
                }
            }
        "}
    }

    test_lint_success! {
        name = switch_without_default_adds_one_path,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(3),
        code = indoc! {r"
            <?php

            function a($x) {
                switch ($x) {
                    case 1:
                        f();
                        break;
                    case 2:
                        g();
                }
            }
        "}
    }

    test_lint_failure! {
        name = switch_without_default_over_threshold,
        rule = ExcessiveNPathComplexityRule,
        count = 1,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a($x) {
                switch ($x) {
                    case 1:
                        f();
                        break;
                    case 2:
                        g();
                }
            }
        "}
    }

    test_lint_success! {
        name = try_and_catch_sum,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a() {
                try { f(); } catch (Exception $e) { g(); }
            }
        "}
    }

    test_lint_success! {
        name = ternary_adds_a_path,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(2),
        code = indoc! {r"
            <?php

            function a($c) {
                $x = $c ? 1 : 2;
                return $x;
            }
        "}
    }

    test_lint_failure! {
        name = ternary_over_threshold,
        rule = ExcessiveNPathComplexityRule,
        count = 1,
        settings = threshold!(1),
        code = indoc! {r"
            <?php

            function a($c) {
                return $c ? 1 : 2;
            }
        "}
    }

    test_lint_success! {
        name = closure_body_is_not_counted,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(1),
        code = indoc! {r"
            <?php

            function a() {
                $f = function ($c, $d, $e) {
                    if ($c) { f(); }
                    if ($d) { g(); }
                    if ($e) { h(); }
                };
                return $f;
            }
        "}
    }

    test_lint_failure! {
        name = method_over_threshold,
        rule = ExcessiveNPathComplexityRule,
        count = 1,
        settings = threshold!(1),
        code = indoc! {r"
            <?php

            class A {
                public function a($c) {
                    if ($c) { f(); }
                }
            }
        "}
    }

    test_lint_success! {
        name = abstract_method_is_ignored,
        rule = ExcessiveNPathComplexityRule,
        settings = threshold!(0),
        code = indoc! {r"
            <?php

            abstract class A {
                abstract public function a($c);
            }
        "}
    }
}
