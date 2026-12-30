use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Argument;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::token::GetPrecedence;
use mago_syntax::token::Precedence;
use mago_syntax_core::utils::is_part_of_identifier;
use mago_text_edit::TextEdit;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule::utils::call::function_call_matches;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct NoIsNullRule {
    meta: &'static RuleMeta,
    cfg: NoIsNullConfig,
}

level_config!(NoIsNullConfig, Level::Note, disabled);

impl LintRule for NoIsNullRule {
    type Config = NoIsNullConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "No Is Null",
            code: "no-is-null",
            description: indoc! {"
                Detects usage of the `is_null()` function and suggests using a strict `=== null` comparison instead.

                The `is_null()` function is redundant because `=== null` achieves the same result with clearer intent
                and without the overhead of a function call.
            "},
            good_example: indoc! {r"
                <?php

                if ($value === null) {
                    // ...
                }
            "},
            bad_example: indoc! {r"
                <?php

                if (is_null($value)) {
                    // ...
                }
            "},
            category: Category::Redundancy,
            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::FunctionCall]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::FunctionCall(function_call) = node else {
            return;
        };

        if !function_call_matches(ctx, function_call, "is_null") {
            return;
        }

        let context = surrounding_context(ctx, function_call);

        let (title, help) = if context.negated {
            ("Use `!== null` instead of `!is_null()`.", "Replace with a strict `!== null` comparison.")
        } else {
            ("Use `=== null` instead of `is_null()`.", "Replace with a strict `=== null` comparison.")
        };

        let annotation_message = if context.negated { "`!is_null()` is redundant" } else { "`is_null()` is redundant" };

        let issue = Issue::new(self.cfg.level(), title)
            .with_code(self.meta.code)
            .with_annotation(Annotation::primary(context.span).with_message(annotation_message))
            .with_help(help);

        // Only fix single-argument calls without spread.
        let arguments = &function_call.argument_list.arguments;
        if arguments.len() != 1 {
            ctx.collector.report(issue);

            return;
        }

        // Don't auto-fix spread arguments like is_null(...$v).
        if let Some(Argument::Positional(positional)) = arguments.first()
            && positional.ellipsis.is_some()
        {
            ctx.collector.report(issue);

            return;
        }

        ctx.collector.propose(issue, |edits| {
            let argument = arguments[0].value();
            let arg_text = mago_bytes::BytesDisplay(&ctx.source_file.contents[argument.span().to_range_usize()]);
            let operator = if context.negated { "!==" } else { "===" };
            let mut comparison = if binds_looser_than_comparison(argument) {
                format!("null {operator} ({arg_text})")
            } else {
                format!("null {operator} {arg_text}")
            };

            if context.is_operand {
                comparison = format!("({comparison})");
            } else {
                let source = ctx.source_file.contents.as_ref();
                if source[..context.span.start_offset() as usize].last().is_some_and(is_part_of_identifier) {
                    comparison.insert(0, ' ');
                }

                if source.get(context.span.end_offset() as usize).is_some_and(is_part_of_identifier) {
                    comparison.push(' ');
                }
            }

            edits.push(TextEdit::replace(context.span, comparison));
        });
    }
}

struct SurroundingContext {
    /// Span to replace: covers the call plus any surrounding `!`s and redundant
    /// parens that exist purely to wrap our expression.
    span: mago_span::Span,
    /// `true` when an odd number of `!` operators wrap the call.
    negated: bool,
    /// `true` when an operator around the call would take only a part of a bare comparison.
    is_operand: bool,
}

/// Walk up from the `is_null(...)` call collecting consecutive `!` operators
/// and the redundant parens between them, so the fix can consume the whole run
/// in one edit and pick `===` vs `!==` from the parity.
fn surrounding_context<'arena, A>(
    ctx: &LintContext<'_, 'arena, A>,
    function_call: &'arena FunctionCall<'arena>,
) -> SurroundingContext
where
    A: Arena,
{
    let mut span = function_call.span();
    let mut negated = false;
    let mut is_operand = false;
    let mut n = 0;

    while let Some(parent) = ctx.get_nth_parent(n) {
        match parent {
            Node::Expression(_) | Node::Call(_) => {
                n += 1;
            }
            Node::Parenthesized(parenthesized) => {
                span = parenthesized.span();
                n += 1;
            }
            Node::UnaryPrefix(unary) if matches!(unary.operator, UnaryPrefixOperator::Not(_)) => {
                span = unary.span();
                negated = !negated;
                n += 1;
            }
            _ => {
                is_operand = match parent {
                    Node::Binary(binary) => binary.operator.precedence() >= Precedence::Equality,
                    Node::UnaryPrefix(_) | Node::Pipe(_) => true,
                    _ => false,
                };

                break;
            }
        }
    }

    SurroundingContext { span, negated, is_operand }
}

/// Whether `null === <argument>` would compare only a part of the argument, or let it take what follows the call.
fn binds_looser_than_comparison(argument: &Expression<'_>) -> bool {
    match argument {
        Expression::Binary(binary) => {
            binary.operator.precedence() <= Precedence::Equality || binds_looser_than_comparison(binary.rhs)
        }
        Expression::UnaryPrefix(unary) => binds_looser_than_comparison(unary.operand),
        Expression::Assignment(_)
        | Expression::Conditional(_)
        | Expression::ArrowFunction(_)
        | Expression::Yield(_)
        | Expression::Throw(_)
        | Expression::Construct(_) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::NoIsNullRule;
    use crate::test_lint_failure;
    use crate::test_lint_fix;
    use crate::test_lint_success;

    test_lint_success! {
        name = null_comparison,
        rule = NoIsNullRule,
        code = indoc! {r"
            <?php

            if (null === $value) {
                // ...
            }
        "}
    }

    test_lint_failure! {
        name = is_null_call,
        rule = NoIsNullRule,
        code = indoc! {r"
            <?php

            if (is_null($value)) {
                // ...
            }
        "}
    }

    test_lint_failure! {
        name = is_null_uppercase,
        rule = NoIsNullRule,
        code = indoc! {r"
            <?php

            if (IS_NULL($value)) {
                // ...
            }
        "}
    }

    test_lint_failure! {
        name = is_null_in_expression,
        rule = NoIsNullRule,
        code = indoc! {r"
            <?php

            $result = is_null($foo) ? 'yes' : 'no';
        "}
    }

    test_lint_fix! {
        name = fix_is_null_to_null_comparison,
        rule = NoIsNullRule,
        code = indoc! {r#"
            <?php

            if (is_null($value)) {
                // ...
            }
        "#},
        fixed = indoc! {r#"
            <?php

            if (null === $value) {
                // ...
            }
        "#}
    }

    test_lint_fix! {
        name = fix_is_null_to_null_comparison_alias,
        rule = NoIsNullRule,
        code = indoc! {r#"
            <?php

            use function is_null as is_that_one_value;

            if (is_that_one_value($value)) {
                // ...
            }
        "#},
        fixed = indoc! {r#"
            <?php

            use function is_null as is_that_one_value;

            if (null === $value) {
                // ...
            }
        "#}
    }

    test_lint_fix! {
        name = fix_negated_is_null_to_strict_not_equal,
        rule = NoIsNullRule,
        code = indoc! {r#"
            <?php

            if (!is_null($value)) {
                // ...
            }
        "#},
        fixed = indoc! {r#"
            <?php

            if (null !== $value) {
                // ...
            }
        "#}
    }

    test_lint_fix! {
        name = fix_negated_is_null_with_whitespace,
        rule = NoIsNullRule,
        code = indoc! {r#"
            <?php

            echo ! is_null($x);
        "#},
        fixed = indoc! {r#"
            <?php

            echo null !== $x;
        "#}
    }

    test_lint_fix! {
        name = fix_negated_is_null_inside_parens,
        rule = NoIsNullRule,
        code = indoc! {r#"
            <?php

            $r = !(is_null($value));
        "#},
        fixed = indoc! {r#"
            <?php

            $r = null !== $value;
        "#}
    }

    test_lint_fix! {
        name = double_negation_strips_to_positive_form,
        rule = NoIsNullRule,
        code = indoc! {r#"
            <?php

            $r = !!is_null($value);
        "#},
        fixed = indoc! {r#"
            <?php

            $r = null === $value;
        "#}
    }

    test_lint_fix! {
        name = triple_negation_strips_to_negative_form,
        rule = NoIsNullRule,
        code = indoc! {r#"
            <?php

            $r = !!!is_null($value);
        "#},
        fixed = indoc! {r#"
            <?php

            $r = null !== $value;
        "#}
    }

    test_lint_fix! {
        name = redundant_outer_parens_dropped,
        rule = NoIsNullRule,
        code = indoc! {r#"
            <?php

            $r = ((is_null($value)));
        "#},
        fixed = indoc! {r#"
            <?php

            $r = null === $value;
        "#}
    }

    test_lint_fix! {
        name = fix_keeps_a_looser_argument_together,
        rule = NoIsNullRule,
        code = indoc! {r#"
            <?php

            $a = is_null($row['name'] ?? null);
            $b = is_null($user = find($id)) || $user->disabled;
            $c = is_null($flag ? $x : $y);
            $d = !is_null($x === $y);
            $e = is_null(include 'config.php') && $flag;
            $f = is_null($prefix . $name = 'x') || $flag;
        "#},
        fixed = indoc! {r#"
            <?php

            $a = null === ($row['name'] ?? null);
            $b = null === ($user = find($id)) || $user->disabled;
            $c = null === ($flag ? $x : $y);
            $d = null !== ($x === $y);
            $e = null === (include 'config.php') && $flag;
            $f = null === ($prefix . $name = 'x') || $flag;
        "#}
    }

    test_lint_fix! {
        name = fix_keeps_the_comparison_together_inside_a_tighter_operator,
        rule = NoIsNullRule,
        code = indoc! {r#"
            <?php

            $a = is_null($x) === is_null($y);
            $b = 'null: ' . is_null($x);
            $c = (int) is_null($x);
            $d = !is_null($x) == true;
            $e = (is_null($x)) + 1;
            $f = is_null($x) |> var_dump(...);
        "#},
        fixed = indoc! {r#"
            <?php

            $a = (null === $x) === (null === $y);
            $b = 'null: ' . (null === $x);
            $c = (int) (null === $x);
            $d = (null !== $x) == true;
            $e = (null === $x) + 1;
            $f = (null === $x) |> var_dump(...);
        "#}
    }

    test_lint_fix! {
        name = fix_adds_no_needless_parentheses,
        rule = NoIsNullRule,
        code = indoc! {r#"
            <?php

            $a = is_null($x) && !is_null($y);
            $b = is_null($x) ? 1 : 2;
            $c = is_null($x['a']->b) || is_null($y + 1);
            $d = is_null(($x ?? $y));
        "#},
        fixed = indoc! {r#"
            <?php

            $a = null === $x && null !== $y;
            $b = null === $x ? 1 : 2;
            $c = null === $x['a']->b || null === $y + 1;
            $d = null === ($x ?? $y);
        "#}
    }

    test_lint_fix! {
        name = issue_3230,
        rule = NoIsNullRule,
        code = indoc! {r"
            <?php

            function has($a): bool
            {
                if ($a)
                    return(is_null($a));

                is_null($a)or die;

                return!is_null($a);
            }
        "},
        fixed = indoc! {r"
            <?php

            function has($a): bool
            {
                if ($a)
                    return null === $a;

                null === $a or die;

                return null !== $a;
            }
        "}
    }
}
