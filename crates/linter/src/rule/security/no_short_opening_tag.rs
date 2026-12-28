use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_text_edit::TextEdit;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct NoShortOpeningTagRule {
    meta: &'static RuleMeta,
    cfg: NoShortOpeningTagConfig,
}

level_config!(NoShortOpeningTagConfig, Level::Warning);

impl LintRule for NoShortOpeningTagRule {
    type Config = NoShortOpeningTagConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "No Short Opening Tag",
            code: "no-short-opening-tag",
            description: indoc! {r"
                Disallows the use of short opening tags (`<?`).

                The availability of `<?` depends on the `short_open_tag` directive in `php.ini`. If
                this setting is disabled on a server, any code within the short tags will be
                exposed as plain text, which is a significant security risk. Using the full `<?php`
                opening tag is the only guaranteed portable way to ensure your code is always
                interpreted correctly.
            "},
            good_example: indoc! {r#"
                <?php

                echo "Hello, World!";
            "#},
            bad_example: indoc! {r#"
                <?

                echo "Hello, World!";
            "#},
            category: Category::Security,

            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::ShortOpeningTag]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::ShortOpeningTag(opening_tag) = node else {
            return;
        };

        let issue = Issue::new(self.cfg.level, "Avoid using the short opening tag `<?`.")
            .with_code(self.meta.code)
            .with_annotation(
                Annotation::primary(opening_tag.span()).with_message("The short opening tag `<?` is used here"),
            )
            .with_note(
                "This tag's behavior depends on the `short_open_tag` setting in `php.ini`, which can be disabled.",
            )
            .with_note(
                "If disabled on the server, the enclosed PHP code will be exposed as plain text, creating a security vulnerability.",
            )
            .with_help("Always use the full `<?php` opening tag for portability and security.");

        let next_byte = ctx.source_file.contents.get(opening_tag.span.end_offset() as usize);
        let replacement =
            if next_byte.is_none_or(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n')) { "<?php" } else { "<?php " };

        ctx.collector.propose(issue, |edits| {
            edits.push(TextEdit::replace(opening_tag.span, replacement));
        });
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::NoShortOpeningTagRule;
    use crate::test_lint_fix;

    test_lint_fix! {
        name = issue_3225,
        rule = NoShortOpeningTagRule,
        code = indoc! {r#"
            <? $ok = true ?>
            <?if($ok):?>
            <p>yes</p>
            <?endif?>
            <?
            echo "Hello";
            ?>
            <?// comment ?>
            <?{}?>
        "#},
        fixed = indoc! {r#"
            <?php $ok = true ?>
            <?php if($ok):?>
            <p>yes</p>
            <?php endif?>
            <?php
            echo "Hello";
            ?>
            <?php // comment ?>
            <?php {}?>
        "#}
    }
}
