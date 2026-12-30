use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::ClassLikeMember;
use mago_syntax::cst::ClassLikeMemberSequenceExt;
use mago_syntax::cst::ModifierSequenceExt;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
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
pub struct NoProtectedInFinalRule {
    meta: &'static RuleMeta,
    cfg: NoProtectedInFinalConfig,
}

level_config!(NoProtectedInFinalConfig, Level::Help);

impl LintRule for NoProtectedInFinalRule {
    type Config = NoProtectedInFinalConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "No Protected in Final",
            code: "no-protected-in-final",
            description: indoc! {"
                Detects `protected` items in final classes or enums.
            "},
            good_example: indoc! {r"
                <?php

                final class Foo {
                    private string $foo;
                    private(set) string $bar;
                    private string $baz;

                    private function fun(): void {
                        // ...
                    }
                }
            "},
            bad_example: indoc! {r"
                <?php

                final class Foo {
                    protected string $foo;
                    protected(set) string $bar;
                    protected private(set) string $baz;

                    protected function fun(): void {
                        // ...
                    }
                }
            "},
            category: Category::Redundancy,
            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::Class, NodeKind::Enum]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let (members, message) = match node {
            Node::Class(class) if class.modifiers.contains_final() => {
                if class.extends.is_some() || class.implements.is_some() {
                    // Although the class is final, it extends or implements something,
                    // so we cannot be sure that protected members are not needed.
                    return;
                }

                (&class.members, "The `protected` visibility can be made `private` as the class is final.")
            }
            Node::Enum(r#enum) => {
                (&r#enum.members, "The `protected` visibility can be made `private` as enums cannot be extended.")
            }
            _ => return,
        };

        for member in members {
            let modifiers = match member {
                ClassLikeMember::Method(method) => &method.modifiers,
                ClassLikeMember::Property(property) => property.modifiers(),
                _ => continue,
            };

            if let Some(protected_modifier) = modifiers.get_protected().or_else(|| modifiers.get_protected_set()) {
                let span = protected_modifier.span();

                let issue = Issue::new(self.cfg.level(), message)
                    .with_code(self.meta.code)
                    .with_annotation(
                        Annotation::primary(span).with_message("This `protected` visibility can be made `private`"),
                    )
                    .with_help("Replace the `protected` visibility by `private`.");
                let may_repeat_a_trait_property =
                    matches!(member, ClassLikeMember::Property(_)) && members.contains_trait_uses();
                let safety = if may_repeat_a_trait_property { Safety::PotentiallyUnsafe } else { Safety::Safe };

                if protected_modifier.is_protected_set() {
                    ctx.collector.propose(issue, |edits| {
                        edits.push(TextEdit::replace(span, "private(set)").with_safety(safety));
                    });
                } else if let Some(set_modifier) = modifiers.get_first_write_visibility() {
                    let issue = issue.with_annotation(
                        Annotation::secondary(set_modifier.span())
                            .with_message("This write visibility will become redundant"),
                    );
                    ctx.collector.propose(issue, |edits| {
                        edits.push(TextEdit::replace(span, "private").with_safety(safety));
                        edits.push(TextEdit::delete(set_modifier.span()).with_safety(safety));
                    });
                } else {
                    ctx.collector.propose(issue, |edits| {
                        edits.push(TextEdit::replace(span, "private").with_safety(safety));
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use mago_text_edit::Safety;

    use super::NoProtectedInFinalRule;
    use crate::rule::tests::collect_fix_safety;

    #[test]
    fn issue_3229() {
        let safety = collect_fix_safety::<NoProtectedInFinalRule>(indoc! {r"
            <?php

            final class User
            {
                use HasName;

                protected $name = 'x';

                protected function name(): string
                {
                    return $this->name;
                }
            }

            final class Plain
            {
                protected $name = 'x';
            }
        "});

        assert_eq!(safety, [Safety::PotentiallyUnsafe, Safety::Safe, Safety::Safe]);
    }
}
