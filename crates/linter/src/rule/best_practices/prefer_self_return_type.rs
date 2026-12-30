use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::FunctionLikeReturnTypeHint;
use mago_syntax::cst::Hint;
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
use crate::scope::ClassLikeScope;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct PreferSelfReturnTypeRule {
    meta: &'static RuleMeta,
    cfg: PreferSelfReturnTypeConfig,
}

level_config!(PreferSelfReturnTypeConfig, Level::Help, disabled);

impl LintRule for PreferSelfReturnTypeRule {
    type Config = PreferSelfReturnTypeConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "Prefer Self Return Type",
            code: "prefer-self-return-type",
            description: indoc! {"
                Suggests using `self` when a method's return type refers to its own enclosing
                class by name.

                Using `self` decouples the signature from the class name, so renaming the class
                doesn't require updating return types. It also communicates intent more clearly:
                'this returns an instance of the same class'.

                Note: this rule does not apply to traits, because `self` inside a trait resolves
                to the using class, not the trait itself. If you want to return a subclass in
                inheritance-aware factory patterns, use `static` instead of `self`.
            "},
            good_example: indoc! {r"
                <?php

                final class Box
                {
                    public static function create(): self
                    {
                        return new self();
                    }
                }
            "},
            bad_example: indoc! {r"
                <?php

                final class Box
                {
                    public static function create(): Box
                    {
                        return new Box();
                    }
                }
            "},
            category: Category::BestPractices,
            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        const TARGETS: &[NodeKind] = &[NodeKind::Method, NodeKind::Closure, NodeKind::ArrowFunction];

        TARGETS
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let (return_type_hint, safety) = match node {
            Node::Method(method) => (method.return_type_hint.as_ref(), Safety::Safe),
            Node::Closure(closure) => (closure.return_type_hint.as_ref(), Safety::PotentiallyUnsafe),
            Node::ArrowFunction(arrow_function) => {
                (arrow_function.return_type_hint.as_ref(), Safety::PotentiallyUnsafe)
            }
            _ => return,
        };

        let Some(FunctionLikeReturnTypeHint { hint, .. }) = return_type_hint else {
            return;
        };

        let class_fqn = match ctx.scope.get_class_like_scope() {
            Some(ClassLikeScope::Class(name))
            | Some(ClassLikeScope::Interface(name))
            | Some(ClassLikeScope::Enum(name)) => name,
            Some(ClassLikeScope::Trait(_)) | Some(ClassLikeScope::AnonymousClass(_)) | None => return,
        };

        self.check_hint(ctx, class_fqn, hint, safety);
    }
}

impl PreferSelfReturnTypeRule {
    fn check_hint<'arena, A>(
        &self,
        ctx: &mut LintContext<'_, 'arena, A>,
        class_fqn: &[u8],
        hint: &Hint<'arena>,
        safety: Safety,
    ) where
        A: Arena,
    {
        match hint {
            Hint::Identifier(identifier) => {
                let resolved = ctx.lookup_name(identifier);
                if resolved.eq_ignore_ascii_case(class_fqn) {
                    let used = mago_bytes::BytesDisplay(identifier.value());
                    let issue = Issue::new(
                        self.cfg.level(),
                        format!("Return type `{used}` refers to the enclosing class; use `self` instead."),
                    )
                    .with_code(self.meta.code)
                    .with_annotation(
                        Annotation::primary(identifier.span())
                            .with_message(format!("Replace `{used}` with `self`")),
                    )
                    .with_note(
                        "Using `self` decouples the signature from the class name, so renaming the class does not require updating return types.",
                    )
                    .with_help(
                        "Replace the explicit class name with `self`, or with `static` if the method should return instances of subclasses.",
                    );

                    ctx.collector.propose(issue, |edits| {
                        edits.push(TextEdit::replace(identifier.span(), "self").with_safety(safety));
                    });
                }
            }
            Hint::Parenthesized(parenthesized) => self.check_hint(ctx, class_fqn, parenthesized.hint, safety),
            Hint::Nullable(nullable) => self.check_hint(ctx, class_fqn, nullable.hint, safety),
            Hint::Union(union) => {
                self.check_hint(ctx, class_fqn, union.left, safety);
                self.check_hint(ctx, class_fqn, union.right, safety);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use mago_text_edit::Safety;

    use super::PreferSelfReturnTypeRule;
    use crate::rule::tests::collect_fix_safety;
    use crate::test_lint_failure;
    use crate::test_lint_fix;
    use crate::test_lint_success;

    test_lint_success! {
        name = self_return_is_ok,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            final class Box
            {
                public static function create(): self
                {
                    return new self();
                }
            }
        "}
    }

    test_lint_success! {
        name = static_return_is_ok,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            class Box
            {
                public static function create(): static
                {
                    return new static();
                }
            }
        "}
    }

    test_lint_success! {
        name = unrelated_class_return_is_ok,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            class Box
            {
                public function transform(): Other
                {
                    return new Other();
                }
            }

            class Other
            {
            }
        "}
    }

    test_lint_success! {
        name = parent_class_return_in_child_is_ok,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            class Parent_
            {
            }

            class Child extends Parent_
            {
                public function factory(): Parent_
                {
                    return new Parent_();
                }
            }
        "}
    }

    test_lint_success! {
        name = trait_self_like_is_ok,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            trait BoxTrait
            {
                public function clone_(): BoxTrait
                {
                    return $this;
                }
            }
        "}
    }

    test_lint_success! {
        name = free_function_is_ok,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            class Box
            {
            }

            function make_box(): Box
            {
                return new Box();
            }
        "}
    }

    test_lint_success! {
        name = anonymous_class_is_ok,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            class Container
            {
            }

            $c = new class {
                public function grab(): Container
                {
                    return new Container();
                }
            };
        "}
    }

    test_lint_failure! {
        name = class_name_return_is_flagged,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            final class Box
            {
                public static function create(): Box
                {
                    return new Box();
                }
            }
        "}
    }

    test_lint_failure! {
        name = nullable_class_name_return_is_flagged,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            final class Box
            {
                public static function find(): ?Box
                {
                    return null;
                }
            }
        "}
    }

    test_lint_failure! {
        name = union_containing_class_name_is_flagged,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            final class Box
            {
                public function sibling(): Box|null
                {
                    return null;
                }
            }
        "}
    }

    test_lint_success! {
        name = issue_2405_intersection_return_types_are_ignored,
        rule = PreferSelfReturnTypeRule,
        code = include_str!("../../../tests/cases/issue_2405/intersections.php"),
    }

    test_lint_fix! {
        name = issue_2405_fixes_only_union_members_outside_intersections,
        rule = PreferSelfReturnTypeRule,
        code = include_str!("../../../tests/cases/issue_2405/unions.before.php"),
        fixed = include_str!("../../../tests/cases/issue_2405/unions.after.php"),
    }

    test_lint_failure! {
        name = namespaced_class_name_return_is_flagged,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            namespace Foo;

            final class Box
            {
                public function other(): \Foo\Box
                {
                    return $this;
                }
            }
        "}
    }

    test_lint_failure! {
        name = interface_self_reference_is_flagged,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            interface Cloneable
            {
                public function duplicate(): Cloneable;
            }
        "}
    }

    test_lint_failure! {
        name = method_on_enum_self_reference_is_flagged,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            enum Color
            {
                case Red;
                case Green;

                public function with(): Color
                {
                    return $this;
                }
            }
        "}
    }

    test_lint_fix! {
        name = fix_simple_class_name_return,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            final class Box
            {
                public static function create(): Box
                {
                    return new Box();
                }
            }
        "},
        fixed = indoc! {r"
            <?php

            final class Box
            {
                public static function create(): self
                {
                    return new Box();
                }
            }
        "}
    }

    test_lint_fix! {
        name = fix_nullable_class_name_return,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            final class Box
            {
                public static function find(): ?Box
                {
                    return null;
                }
            }
        "},
        fixed = indoc! {r"
            <?php

            final class Box
            {
                public static function find(): ?self
                {
                    return null;
                }
            }
        "}
    }

    test_lint_fix! {
        name = fix_union_class_name_return,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            final class Box
            {
                public function sibling(): Box|null
                {
                    return null;
                }
            }
        "},
        fixed = indoc! {r"
            <?php

            final class Box
            {
                public function sibling(): self|null
                {
                    return null;
                }
            }
        "}
    }

    test_lint_fix! {
        name = fix_namespaced_class_name_return,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            namespace Foo;

            final class Box
            {
                public function other(): \Foo\Box
                {
                    return $this;
                }
            }
        "},
        fixed = indoc! {r"
            <?php

            namespace Foo;

            final class Box
            {
                public function other(): self
                {
                    return $this;
                }
            }
        "}
    }

    test_lint_success! {
        name = issue_3234,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            final class Point
            {
                public function register(): void
                {
                    function origin(): Point
                    {
                        return (static fn (): Point => new Point())();
                    }
                }
            }
        "}
    }

    #[test]
    fn issue_3234_closures_can_be_bound_to_another_class() {
        let safety = collect_fix_safety::<PreferSelfReturnTypeRule>(indoc! {r"
            <?php

            final class Factory
            {
                public static function create(): Factory
                {
                    $a = static fn (): Factory => new Factory();
                    $b = static function (): Factory { return new Factory(); };

                    return $a() ?? $b();
                }
            }
        "});

        assert_eq!(safety, [Safety::Safe, Safety::PotentiallyUnsafe, Safety::PotentiallyUnsafe]);
    }

    test_lint_fix! {
        name = enum_in_a_namespace,
        rule = PreferSelfReturnTypeRule,
        code = indoc! {r"
            <?php

            namespace App;

            enum Suit
            {
                case Hearts;

                public static function default(): Suit
                {
                    return self::Hearts;
                }

                public static function other(): \Suit
                {
                    return \Suit::Hearts;
                }
            }
        "},
        fixed = indoc! {r"
            <?php

            namespace App;

            enum Suit
            {
                case Hearts;

                public static function default(): self
                {
                    return self::Hearts;
                }

                public static function other(): \Suit
                {
                    return \Suit::Hearts;
                }
            }
        "}
    }
}
