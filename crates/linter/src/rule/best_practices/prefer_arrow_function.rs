use indoc::indoc;
use mago_allocator::Arena;

use mago_php_version::PHPVersion;
use mago_php_version::PHPVersionRange;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Return;
use mago_text_edit::Safety;
use mago_text_edit::TextEdit;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule::best_practices::is_call_forwarding;
use crate::rule::best_practices::is_convertible_to_first_class_callable;
use crate::rule::utils::misc::get_single_return_statement;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct PreferArrowFunctionRule {
    meta: &'static RuleMeta,
    cfg: PreferArrowFunctionConfig,
}

level_config!(PreferArrowFunctionConfig, Level::Help);

impl LintRule for PreferArrowFunctionRule {
    type Config = PreferArrowFunctionConfig;

    fn meta() -> &'static RuleMeta {
        const META: RuleMeta = RuleMeta {
            name: "Prefer Arrow Function",
            code: "prefer-arrow-function",
            description: indoc! {"
                Promotes the use of arrow functions (`fn() => ...`) over traditional closures (`function() { ... }`).

                This rule identifies closures that consist solely of a single return statement
                and suggests converting them to arrow functions.
            "},
            good_example: indoc! {r"
                <?php

                $a = fn($x) => $x + 1;
            "},
            bad_example: indoc! {r"
                <?php

                $a = function($x) {
                    return $x + 1;
                };
            "},
            category: Category::BestPractices,
            requirements: RuleRequirements::PHPVersion(PHPVersionRange::from(PHPVersion::PHP74)),
        };

        &META
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::Closure]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::Closure(closure) = node else {
            return;
        };

        if ctx.is_in_constant_expression() {
            return;
        }

        if let Some(use_clause) = closure.use_clause.as_ref()
            && use_clause.variables.iter().any(|variable| variable.ampersand.is_some())
        {
            // If the closure captures any variables by reference, we skip it.
            return;
        }

        let Some(return_statement) = get_single_return_statement(&closure.body) else {
            return;
        };

        let Return { r#return: keyword, value: Some(value), terminator } = return_statement else {
            return;
        };

        if ctx.registry.is_rule_enabled("prefer-first-class-callable")
            && let Expression::Call(call) = value
            && is_call_forwarding(&closure.parameter_list, call)
            && is_convertible_to_first_class_callable(call)
        {
            // If the "prefer-first-class-callable" rule is enabled,
            // we skip reporting this issue to avoid overlapping suggestions.
            return;
        }

        let issue =
            Issue::new(self.cfg.level(), "This closure can be simplified to a more concise arrow function.")
                .with_code(self.meta.code)
                .with_annotation(
                    Annotation::primary(closure.function.span).with_message("This traditional closure..."),
                )
                .with_annotation(
                    Annotation::secondary(value.span())
                        .with_message("...can be converted to an arrow function that implicitly returns this expression."),
                )
                .with_note("Arrow functions provide a more concise syntax for simple closures that do nothing but return an expression.")
                .with_note("Arrow functions automatically capture variables from the parent scope by-value, which differs from traditional closures that use an explicit `use` clause and can capture by-reference.")
                .with_help("Consider rewriting this as an arrow function to improve readability.");

        ctx.collector.propose(issue, |edits| {
            let function_span = closure.function.span;
            let to_replace_with_n = function_span.from_start(function_span.start.forward(1));
            let to_replace_with_arrow = match (&closure.use_clause, &closure.return_type_hint) {
                (Some(use_clause), None) => use_clause.span().join(keyword.span),
                _ => closure.body.left_brace.join(keyword.span),
            };
            let to_remove = terminator.span().join(closure.body.right_brace);

            edits.push(TextEdit::replace(to_replace_with_n, "n").with_safety(Safety::PotentiallyUnsafe));

            if let (Some(use_clause), Some(_)) = (&closure.use_clause, &closure.return_type_hint) {
                let (parameters_end, use_start) = (closure.parameter_list.end_offset(), use_clause.start_offset());
                let gap = &ctx.source_file.contents[parameters_end as usize..use_start as usize];
                let start = if gap.iter().all(u8::is_ascii_whitespace) { parameters_end } else { use_start };

                edits.push(TextEdit::delete(start..use_clause.end_offset()).with_safety(Safety::PotentiallyUnsafe));
            }

            edits.push(TextEdit::replace(to_replace_with_arrow, "=>").with_safety(Safety::PotentiallyUnsafe));
            edits.push(TextEdit::delete(to_remove).with_safety(Safety::PotentiallyUnsafe));
        });
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::PreferArrowFunctionRule;
    use crate::test_lint_failure;
    use crate::test_lint_fix;
    use crate::test_lint_success;

    test_lint_failure! {
        name = simple_closure_with_return,
        rule = PreferArrowFunctionRule,
        code = indoc! {r#"
            <?php

            $a = function($x) {
                return $x + 1;
            };
        "#}
    }

    test_lint_failure! {
        name = closure_with_use_clause,
        rule = PreferArrowFunctionRule,
        code = indoc! {r#"
            <?php

            $y = 5;
            $a = function($x) use ($y) {
                return $x + $y;
            };
        "#}
    }

    test_lint_success! {
        name = closure_in_attribute_argument,
        rule = PreferArrowFunctionRule,
        code = indoc! {r#"
            <?php

            #[Route('/', middleware: function(): Middleware {
                return new Auth();
            })]
            function index(): Response {
                return new Response();
            }
        "#}
    }

    test_lint_success! {
        name = closure_in_parameter_default,
        rule = PreferArrowFunctionRule,
        code = indoc! {r#"
            <?php

            function foo($callback = function($x) { return $x + 1; }) {
                return $callback(5);
            }
        "#}
    }

    test_lint_success! {
        name = closure_in_property_default,
        rule = PreferArrowFunctionRule,
        code = indoc! {r#"
            <?php

            class Foo {
                public $callback = function($x) { return $x + 1; };
            }
        "#}

    }

    test_lint_success! {
        name = closure_in_class_constant,
        rule = PreferArrowFunctionRule,
        code = indoc! {r#"
            <?php

            class Foo {
                const CALLBACK = function($x) { return $x + 1; };
            }
        "#}
    }

    test_lint_success! {
        name = closure_in_top_level_constant,
        rule = PreferArrowFunctionRule,
        code = indoc! {r#"
            <?php

            const CALLBACK = function($x) { return $x + 1; };
        "#}
    }

    test_lint_success! {
        name = closure_with_reference_capture,
        rule = PreferArrowFunctionRule,
        code = indoc! {r#"
            <?php

            $y = 5;
            $a = function($x) use (&$y) {
                return $x + $y;
            };
        "#}
    }

    test_lint_success! {
        name = closure_with_multiple_statements,
        rule = PreferArrowFunctionRule,
        code = indoc! {r#"
            <?php

            $a = function($x) {
                $y = $x + 1;
                return $y;
            };
        "#}
    }

    test_lint_fix! {
        name = fix_keeps_the_return_type_after_a_use_clause,
        rule = PreferArrowFunctionRule,
        code = indoc! {r#"
            <?php

            $a = function (int $x) use ($y): int {
                return $x + $y;
            };
            $b = static function (array $row) use ($key, $map): ?string {
                return $map[$row[$key]] ?? null;
            };
            $c = function ($x) use ($y) {
                return $x + $y;
            };
            $d = function (int $x): int {
                return $x + 1;
            };
            $e = function ($x) use ($y)
            {
                return $x + $y;
            };
            $f = function ($x) /* rounded */ use ($y): int {
                return $x + $y;
            };
            $g = function ($x)use ($y): int {
                return $x + $y;
            };
        "#},
        fixed = indoc! {r#"
            <?php

            $a = fn (int $x): int => $x + $y;
            $b = static fn (array $row): ?string => $map[$row[$key]] ?? null;
            $c = fn ($x) => $x + $y;
            $d = fn (int $x): int => $x + 1;
            $e = fn ($x) => $x + $y;
            $f = fn ($x) /* rounded */ : int => $x + $y;
            $g = fn ($x): int => $x + $y;
        "#}
    }
}
