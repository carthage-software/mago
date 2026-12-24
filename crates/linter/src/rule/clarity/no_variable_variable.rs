use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Variable;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct NoVariableVariableRule {
    meta: &'static RuleMeta,
    cfg: NoVariableVariableConfig,
}

level_config!(NoVariableVariableConfig, Level::Warning);

impl LintRule for NoVariableVariableRule {
    type Config = NoVariableVariableConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "No Variable Variable",
            code: "no-variable-variable",
            description: indoc! {r"
                Discourages usage of PHP's variable variables feature.

                Variable variables can make code harder to read and maintain, as they introduce a level of indirection that can confuse readers and complicate static analysis.
            "},
            good_example: indoc! {r"
                <?php

                $foo = 'bar';

                echo $foo; // Outputs 'bar'
            "},
            bad_example: indoc! {r"
                <?php

                $foo = 'bar';
                $varName = 'foo';

                echo $$varName; // Outputs 'bar'
            "},
            category: Category::Clarity,
            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::Variable]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::Variable(variable) = node else {
            return;
        };

        let Variable::Nested(nested_variable) = variable else {
            return;
        };

        ctx.collector.report(
            Issue::new(
                self.cfg.level,
                "Usage of variable variables (e.g., `$$var`) is discouraged.",
            )
            .with_code(self.meta.code)
            .with_annotation(
                Annotation::primary(nested_variable.span())
                    .with_message("This is a variable variable"),
            )
            .with_note(
                "Variable variables can make code harder to read and maintain. Consider using arrays or other data structures instead.",
            )
            .with_help("Refactor the code to avoid using variable variables."),
        );
    }
}
