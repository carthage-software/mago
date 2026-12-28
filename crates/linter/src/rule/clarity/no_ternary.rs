use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct NoTernaryRule {
    meta: &'static RuleMeta,
    cfg: NoTernaryConfig,
}

level_config!(NoTernaryConfig, Level::Warning, disabled);

impl LintRule for NoTernaryRule {
    type Config = NoTernaryConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "No Ternary",
            code: "no-ternary",
            description: indoc! {"
                Disallows every ternary expression, including the shorthand form (`$a ?: $b`).

                Use an `if` statement or a `match` expression instead. To disallow only some ternaries, see `no-nested-ternary`, `no-negated-ternary`, and `no-shorthand-ternary`.
            "},
            good_example: indoc! {r"
                <?php

                if ($user->isAdmin()) {
                    $role = 'admin';
                } else {
                    $role = 'member';
                }
            "},
            bad_example: indoc! {r"
                <?php

                $role = $user->isAdmin() ? 'admin' : 'member';
            "},
            category: Category::Clarity,

            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::Conditional]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::Conditional(conditional) = node else {
            return;
        };

        ctx.collector.report(
            Issue::new(self.cfg.level, "Ternary expressions are not allowed.")
                .with_code(self.meta.code)
                .with_annotation(Annotation::primary(conditional.span()).with_message("Ternary used here"))
                .with_help("Use an `if` statement or a `match` expression instead."),
        );
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::NoTernaryRule;
    use crate::test_lint_failure;
    use crate::test_lint_success;

    test_lint_failure! {
        name = full_ternary,
        rule = NoTernaryRule,
        code = indoc! {r"
            <?php

            $x = $foo ? 1 : 0;
        "}
    }

    test_lint_failure! {
        name = shorthand_ternary,
        rule = NoTernaryRule,
        code = indoc! {r"
            <?php

            $x = $foo ?: 0;
        "}
    }

    test_lint_failure! {
        name = nested_ternaries,
        rule = NoTernaryRule,
        count = 2,
        code = indoc! {r"
            <?php

            $x = $foo ? 1 : ($bar ? 2 : 3);
        "}
    }

    test_lint_failure! {
        name = ternary_in_constant_expression,
        rule = NoTernaryRule,
        code = indoc! {r"
            <?php

            const X = PHP_INT_SIZE === 8 ? 1 : 0;
        "}
    }

    test_lint_success! {
        name = other_conditional_code,
        rule = NoTernaryRule,
        code = indoc! {r"
            <?php

            if ($foo) {
                $x = $bar ?? 0;
            } else {
                $x = match (true) {
                    $bar === null => $baz?->qux,
                    default => null,
                };
            }
        "}
    }
}
