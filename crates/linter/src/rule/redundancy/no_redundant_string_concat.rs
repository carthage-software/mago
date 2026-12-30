use indoc::indoc;
use mago_allocator::Arena;
use mago_syntax::cst::LiteralString;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasPosition;
use mago_span::HasSpan;
use mago_syntax::cst::Binary;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Literal;
use mago_syntax::cst::LiteralStringKind;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax_core::utils::is_start_of_identifier;
use mago_text_edit::TextEdit;
use mago_text_edit::TextRange;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct NoRedundantStringConcatRule {
    meta: &'static RuleMeta,
    cfg: NoRedundantStringConcatConfig,
}

level_config!(NoRedundantStringConcatConfig, Level::Help);

impl LintRule for NoRedundantStringConcatRule {
    type Config = NoRedundantStringConcatConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "No Redundant String Concat",
            code: "no-redundant-string-concat",
            description: indoc! {"
                Detects redundant string concatenation expressions.
            "},
            good_example: indoc! {r#"
                <?php

                $foo = "Hello World";
            "#},
            bad_example: indoc! {r#"
                <?php

                $foo = "Hello" . " World";
            "#},
            category: Category::Redundancy,

            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::Binary]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::Binary(binary) = node else {
            return;
        };

        if !binary.operator.is_concatenation() {
            return;
        }

        let enclosing = match ctx.get_parent() {
            Some(Node::Expression(_)) => ctx.get_nth_parent(1),
            other => other,
        };

        if let Some(Node::Binary(parent)) = enclosing
            && parent.operator.is_concatenation()
        {
            return;
        }

        let mut operands = Vec::new();
        collect_concatenation_operands(binary, &mut operands);

        let mut index = 0;
        while index < operands.len() {
            let operand = operands[index];
            let Expression::Literal(Literal::String(first)) = operand else {
                index += 1;
                continue;
            };

            let mut run = vec![first];
            let mut last = first;
            let mut last_non_empty = first;
            let mut next_index = index + 1;
            while next_index < operands.len()
                && let Expression::Literal(Literal::String(next)) = operands[next_index]
                && pair_can_be_merged(ctx, last, next)
                && !merging_changes_value(last_non_empty, next)
            {
                run.push(next);
                last = next;
                if !get_content(next).is_empty() {
                    last_non_empty = next;
                }

                next_index += 1;
            }

            index = next_index;

            if run.len() < 2 {
                continue;
            }

            let issue = Issue::new(self.cfg.level(), "String concatenation can be simplified.")
                .with_code(self.meta.code)
                .with_annotation(
                    Annotation::primary(first.span().join(last.span())).with_message("Redundant string concatenation"),
                )
                .with_help("Consider combining these strings into a single string.");

            let ranges: Vec<TextRange> = run
                .iter()
                .zip(run.iter().skip(1))
                .map(|(left, right)| {
                    TextRange::new(left.end_offset() - 1, right.start_offset() + get_content_start(right) as u32)
                })
                .collect();

            ctx.collector.propose(issue, |edits| {
                for range in ranges {
                    edits.push(TextEdit::delete(range));
                }
            });
        }
    }
}

fn collect_concatenation_operands<'arena>(binary: &Binary<'arena>, operands: &mut Vec<&'arena Expression<'arena>>) {
    match binary.lhs {
        Expression::Binary(inner) if inner.operator.is_concatenation() => {
            collect_concatenation_operands(inner, operands);
        }
        other => operands.push(other),
    }

    operands.push(binary.rhs);
}

fn pair_can_be_merged<A>(ctx: &LintContext<'_, '_, A>, left: &LiteralString<'_>, right: &LiteralString<'_>) -> bool
where
    A: Arena,
{
    if left.kind != right.kind {
        return false;
    }

    if ctx.source_file.line_number(left.offset()) != ctx.source_file.line_number(right.offset()) {
        return false;
    }

    get_content(right).first() != Some(&b'{')
}

fn get_content<'arena>(literal: &LiteralString<'arena>) -> &'arena [u8] {
    &literal.raw[get_content_start(literal)..literal.raw.len() - 1]
}

fn get_content_start(literal: &LiteralString<'_>) -> usize {
    1 + usize::from(matches!(literal.raw[0], b'b' | b'B'))
}

fn merging_changes_value(left: &LiteralString<'_>, right: &LiteralString<'_>) -> bool {
    if left.kind != LiteralStringKind::DoubleQuoted {
        return false;
    }

    let content = get_content(left);
    let Some(next) = get_content(right).first() else {
        return false;
    };

    let is_octal = |byte: &u8| matches!(byte, b'0'..=b'7');
    let is_escaped = |end: usize| content[..end].iter().rev().take_while(|byte| **byte == b'\\').count() % 2 == 1;

    match content {
        // PHP also starts a name with any byte from 0x80.
        [rest @ .., b'$'] => (is_start_of_identifier(next) || !next.is_ascii()) && !is_escaped(rest.len()),
        [.., b'{'] => *next == b'$',
        [rest @ .., b'x' | b'X'] if is_escaped(rest.len()) => next.is_ascii_hexdigit(),
        [rest @ .., b'x' | b'X', digit] if digit.is_ascii_hexdigit() && is_escaped(rest.len()) => {
            next.is_ascii_hexdigit()
        }
        [rest @ .., first, last] if is_octal(first) && is_octal(last) && is_escaped(rest.len()) => is_octal(next),
        [rest @ .., last] => is_octal(last) && is_octal(next) && is_escaped(rest.len()),
        [] => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use indoc::indoc;

    use crate::test_lint_failure;
    use crate::test_lint_fix;
    use crate::test_lint_success;

    test_lint_failure! {
        name = chained_concatenation_reports_a_single_issue,
        rule = NoRedundantStringConcatRule,
        count = 1,
        code = indoc! {r#"
            <?php

            $foo = 'a' . 'b' . 'c' . 'd' . 'e' . 'f' . 'g' . 'h' . 'i' . 'j' . 'k';
        "#},
    }

    test_lint_failure! {
        name = each_mergeable_run_reports_its_own_issue,
        rule = NoRedundantStringConcatRule,
        count = 2,
        code = indoc! {r#"
            <?php

            $foo = 'a' . 'b' . $middle . 'c' . 'd';
        "#},
    }

    test_lint_fix! {
        name = single_concatenation_is_merged,
        rule = NoRedundantStringConcatRule,
        code = indoc! {r#"
            <?php

            $foo = 'Hello' . ' World';
        "#},
        fixed = indoc! {r#"
            <?php

            $foo = 'Hello World';
        "#},
    }

    test_lint_fix! {
        name = chained_concatenation_is_merged_in_one_pass,
        rule = NoRedundantStringConcatRule,
        code = indoc! {r#"
            <?php

            $foo = 'mything' . 'myotherthing' . 'somethingelse';
        "#},
        fixed = indoc! {r#"
            <?php

            $foo = 'mythingmyotherthingsomethingelse';
        "#},
    }

    test_lint_success! {
        name = issue_3226,
        rule = NoRedundantStringConcatRule,
        code = indoc! {r#"
            <?php

            $a = "$" . "name";
            $a = "$" . "é";
            $a = "a$" . "éa";
            $a = "{" . "$é";
            $a = "\\$" . "name";
            $a = "\0" . "1";
            $a = "\12" . "3";
            $a = "\x4" . "1";
            $a = "\X4" . "1";
            $a = "\x" . "41";
            $a = "\u" . "{41}";
            $a = "{" . "$";
        "#},
    }

    test_lint_fix! {
        name = issue_3226_merges_what_keeps_its_value,
        rule = NoRedundantStringConcatRule,
        code = indoc! {r#"
            <?php

            $a = "\$" . "name";
            $a = "$" . "1";
            $a = "\$" . "é";
            $a = "\\0" . "1";
            $a = "\0" . "8";
            $a = "\123" . "4";
            $a = "\x41" . "1";
            $a = "\\x4" . "1";
            $a = '$' . 'name';
            $a = "a" . "" . "b";
            $a = "$" . "" . "name";
            $a = "$" . "" . "é";
        "#},
        fixed = indoc! {r#"
            <?php

            $a = "\$name";
            $a = "$1";
            $a = "\$é";
            $a = "\\01";
            $a = "\08";
            $a = "\1234";
            $a = "\x411";
            $a = "\\x41";
            $a = '$name';
            $a = "ab";
            $a = "$" . "name";
            $a = "$" . "é";
        "#},
    }

    test_lint_fix! {
        name = binary_strings_are_merged,
        rule = NoRedundantStringConcatRule,
        code = indoc! {r#"
            <?php

            $a = b"a" . b"b";
            $a = 'a' . B'b';
            $a = "$" . b"{a}";
        "#},
        fixed = indoc! {r#"
            <?php

            $a = b"ab";
            $a = 'ab';
            $a = "$" . b"{a}";
        "#},
    }
}
