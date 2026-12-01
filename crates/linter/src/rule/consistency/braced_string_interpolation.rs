use indoc::indoc;
use mago_allocator::Arena;
use schemars::JsonSchema;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::ArrayAccess;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::StringPart;
use mago_syntax::cst::Variable;
use mago_text_edit::TextEdit;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct BracedStringInterpolationRule {
    meta: &'static RuleMeta,
    cfg: BracedStringInterpolationConfig,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, JsonSchema)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, rename_all = "kebab-case", deny_unknown_fields))]
pub struct BracedStringInterpolationConfig {
    pub level: Level,
}

impl Default for BracedStringInterpolationConfig {
    fn default() -> Self {
        Self { level: Level::Note }
    }
}

impl Config for BracedStringInterpolationConfig {
    fn level(&self) -> Level {
        self.level
    }
}

impl LintRule for BracedStringInterpolationRule {
    type Config = BracedStringInterpolationConfig;

    fn meta() -> &'static RuleMeta {
        const META: RuleMeta = RuleMeta {
            name: "Braced String Interpolation",
            code: "braced-string-interpolation",
            description: indoc! {"
                Enforces the use of curly braces around variables within string interpolation.

                Using curly braces (`{$variable}`) within interpolated strings ensures clarity and avoids potential ambiguity,
                especially when variables are followed by alphanumeric characters. This rule promotes consistent and predictable code.
            "},
            good_example: indoc! {r#"
                <?php

                $a = "Hello, {$name}!";
                $b = "Hello, {$name}!";
                $c = "Hello, {$$name}!";
                $d = "Hello, {${$object->getMethod()}}!";
            "#},
            bad_example: indoc! {r#"
                <?php

                $a = "Hello, $name!";
                $b = "Hello, ${name}!";
                $c = "Hello, ${$name}!";
                $d = "Hello, ${$object->getMethod()}!";
            "#},
            category: Category::Consistency,

            requirements: RuleRequirements::None,
        };

        &META
    }

    fn targets() -> &'static [NodeKind] {
        const TARGETS: &[NodeKind] = &[NodeKind::CompositeString];

        TARGETS
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::CompositeString(composite_string) = node else {
            return;
        };

        let mut unbraced_expressions: Vec<(Span, Option<Span>, Option<Span>)> = vec![];
        let mut unescaped_dollar_offsets: Vec<u32> = vec![];
        let mut preceding_part = None;
        for part in composite_string.parts() {
            let preceding_part = preceding_part.replace(part);
            let StringPart::Expression(expression) = part else {
                continue;
            };

            if let Some(StringPart::Literal(literal)) = preceding_part
                && let Some(prefix) = literal.raw.strip_suffix(b"$")
                && prefix.iter().rev().take_while(|byte| **byte == b'\\').count() % 2 == 0
            {
                unescaped_dollar_offsets.push(literal.span.end_offset() - 1);
            }

            let dollar_left_brace_span = match expression {
                Expression::Variable(Variable::Indirect(indirect))
                    if matches!(
                        indirect.expression,
                        Expression::Identifier(_)
                            | Expression::ArrayAccess(ArrayAccess { array: Expression::Identifier(_), .. })
                    ) =>
                {
                    Some(indirect.dollar_left_brace)
                }
                _ => None,
            };

            let bareword_key_span = match expression {
                Expression::ArrayAccess(array_access) => {
                    if let Expression::Identifier(identifier) = array_access.index {
                        Some(identifier.span())
                    } else {
                        None
                    }
                }
                _ => None,
            };

            unbraced_expressions.push((expression.span(), bareword_key_span, dollar_left_brace_span));
        }

        if unbraced_expressions.is_empty() {
            return;
        }

        let mut issue = Issue::new(self.cfg.level(), "Unbraced variable in string interpolation.")
            .with_code(self.meta.code)
            .with_annotation(
                Annotation::primary(composite_string.span())
                    .with_message("String interpolation contains unbraced variables"),
            );

        for (span, _, _) in &unbraced_expressions {
            issue = issue.with_annotation(
                Annotation::secondary(*span).with_message("Variable should be enclosed in curly braces"),
            );
        }

        issue = issue.with_note("Using curly braces around variables in interpolated strings improves readability and prevents potential parsing issues.")
            .with_help("Wrap the variable in curly braces, e.g., `{$variable}`.");

        ctx.collector.propose(issue, |edits| {
            for (index, (span, bareword_key_span, dollar_left_brace_span)) in unbraced_expressions.iter().enumerate() {
                let adjacent = unbraced_expressions
                    .get(index + 1)
                    .is_some_and(|(next, _, _)| next.start_offset() == span.end_offset());
                let prev_adjacent = index > 0
                    && unbraced_expressions
                        .get(index - 1)
                        .is_some_and(|(prev, _, _)| prev.end_offset() == span.start_offset());

                if let Some(dollar_left_brace_span) = dollar_left_brace_span {
                    edits.push(TextEdit::replace(*dollar_left_brace_span, if prev_adjacent { "$" } else { "{$" }));
                    if adjacent {
                        edits.push(TextEdit::insert(span.end_offset(), "{"));
                    }

                    continue;
                }

                if !prev_adjacent {
                    edits.push(TextEdit::insert(span.start_offset(), "{"));
                }

                if let Some(key_span) = bareword_key_span {
                    edits.push(TextEdit::insert(key_span.start_offset(), "'"));
                    edits.push(TextEdit::insert(key_span.end_offset(), "'"));
                }

                edits.push(TextEdit::insert(span.end_offset(), if adjacent { "}{" } else { "}" }));
            }

            for offset in unescaped_dollar_offsets {
                edits.push(TextEdit::insert(offset, "\\"));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::BracedStringInterpolationRule;
    use crate::test_lint_failure;
    use crate::test_lint_fix;
    use crate::test_lint_success;

    test_lint_success! {
        name = already_braced_variable,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $name = 'world';
            echo "Hello, {$name}!";
        "#}
    }

    test_lint_success! {
        name = already_braced_array_access,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $o = ['user_id' => 77];
            echo "author-{$o['user_id']}";
        "#}
    }

    test_lint_success! {
        name = already_braced_property_access,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            echo "value: {$obj->foo}";
        "#}
    }

    test_lint_success! {
        name = no_interpolation_literal_only,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            echo "plain string with no interpolation";
        "#}
    }

    test_lint_failure! {
        name = unbraced_simple_variable,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $name = 'world';
            echo "Hello, $name!";
        "#}
    }

    test_lint_failure! {
        name = unbraced_array_access_bareword,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $o = ['user_id' => 77];
            echo "author-$o[user_id]";
        "#}
    }

    test_lint_failure! {
        name = unbraced_property_access,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            echo "value: $obj->foo";
        "#}
    }

    test_lint_fix! {
        name = fix_bareword_array_key_is_quoted,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $o = ['user_id' => 77];
            print "hasauthorinfo author-$o[user_id]\n";
        "#},
        fixed = indoc! {r#"
            <?php

            $o = ['user_id' => 77];
            print "hasauthorinfo author-{$o['user_id']}\n";
        "#}
    }

    test_lint_fix! {
        name = fix_simple_variable,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $name = 'world';
            echo "Hello, $name!";
        "#},
        fixed = indoc! {r#"
            <?php

            $name = 'world';
            echo "Hello, {$name}!";
        "#}
    }

    test_lint_fix! {
        name = fix_array_access_with_numeric_index_is_not_quoted,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $o = [10, 20, 30];
            echo "first-$o[0]";
        "#},
        fixed = indoc! {r#"
            <?php

            $o = [10, 20, 30];
            echo "first-{$o[0]}";
        "#}
    }

    test_lint_fix! {
        name = fix_array_access_with_variable_index_is_not_quoted,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $o = [1 => 'a'];
            $i = 1;
            echo "val-$o[$i]";
        "#},
        fixed = indoc! {r#"
            <?php

            $o = [1 => 'a'];
            $i = 1;
            echo "val-{$o[$i]}";
        "#}
    }

    test_lint_fix! {
        name = fix_property_access,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            echo "value: $obj->foo suffix";
        "#},
        fixed = indoc! {r#"
            <?php

            echo "value: {$obj->foo} suffix";
        "#}
    }

    test_lint_fix! {
        name = fix_multiple_interpolations_in_one_string,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $o = ['user_id' => 77];
            $name = 'alice';
            echo "user $name id $o[user_id] done";
        "#},
        fixed = indoc! {r#"
            <?php

            $o = ['user_id' => 77];
            $name = 'alice';
            echo "user {$name} id {$o['user_id']} done";
        "#}
    }

    test_lint_fix! {
        name = fix_bareword_key_in_heredoc,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $o = ['k' => 1];
            echo <<<EOT
            value $o[k] end
            EOT;
        "#},
        fixed = indoc! {r#"
            <?php

            $o = ['k' => 1];
            echo <<<EOT
            value {$o['k']} end
            EOT;
        "#}
    }

    test_lint_fix! {
        name = fix_back_to_back_interpolations,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $o = ['a' => 1, 'b' => 2];
            echo "$o[a]$o[b]";
        "#},
        fixed = indoc! {r#"
            <?php

            $o = ['a' => 1, 'b' => 2];
            echo "{$o['a']}{$o['b']}";
        "#}
    }

    test_lint_fix! {
        name = fix_back_to_back_simple_variables,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $comma = ",";
            $y = 55;
            print "$comma$y by guests";
        "#},
        fixed = indoc! {r#"
            <?php

            $comma = ",";
            $y = 55;
            print "{$comma}{$y} by guests";
        "#}
    }

    test_lint_fix! {
        name = fix_dollar_brace_variable,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $name = 'world';
            echo "Hello, ${name}!";
        "#},
        fixed = indoc! {r#"
            <?php

            $name = 'world';
            echo "Hello, {$name}!";
        "#}
    }

    test_lint_fix! {
        name = fix_dollar_brace_array_access,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            const KEY = 1;

            $o = [10, 20, 30];
            echo "first-${o[0]} second-${o[KEY]}";
        "#},
        fixed = indoc! {r#"
            <?php

            const KEY = 1;

            $o = [10, 20, 30];
            echo "first-{$o[0]} second-{$o[KEY]}";
        "#}
    }

    test_lint_fix! {
        name = fix_dollar_brace_expression_stays_a_variable_variable,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $world = 'world';
            $name = 'world';
            $o = ['world'];
            echo "Hello, ${$name} and ${$o[0]}!";
        "#},
        fixed = indoc! {r#"
            <?php

            $world = 'world';
            $name = 'world';
            $o = ['world'];
            echo "Hello, {${$name}} and {${$o[0]}}!";
        "#}
    }

    test_lint_fix! {
        name = fix_back_to_back_dollar_brace_variables,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $a = 'a';
            $b = 'b';
            $c = 'c';
            print "$a${b}${c}$a";
        "#},
        fixed = indoc! {r#"
            <?php

            $a = 'a';
            $b = 'b';
            $c = 'c';
            print "{$a}{$b}{$c}{$a}";
        "#}
    }

    test_lint_fix! {
        name = fix_escapes_a_literal_dollar_before_a_variable,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $price = 5;
            echo "$$price $${price} \$$price \\$$price";
        "#},
        fixed = indoc! {r#"
            <?php

            $price = 5;
            echo "\${$price} \${$price} \${$price} \\\${$price}";
        "#}
    }

    test_lint_fix! {
        name = fix_escapes_a_literal_dollar_between_variables,
        rule = BracedStringInterpolationRule,
        code = indoc! {r#"
            <?php

            $currency = 'USD';
            $price = 5;
            echo "$currency$$price";
        "#},
        fixed = indoc! {r#"
            <?php

            $currency = 'USD';
            $price = 5;
            echo "{$currency}\${$price}";
        "#}
    }
}
