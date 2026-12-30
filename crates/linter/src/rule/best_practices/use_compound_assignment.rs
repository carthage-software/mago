use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Variable;
use mago_text_edit::Safety;
use mago_text_edit::TextEdit;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule::utils::misc::may_have_side_effects;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct UseCompoundAssignmentRule {
    meta: &'static RuleMeta,
    cfg: UseCompoundAssignmentConfig,
}

level_config!(UseCompoundAssignmentConfig, Level::Help);

impl LintRule for UseCompoundAssignmentRule {
    type Config = UseCompoundAssignmentConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "Use Compound Assignment",
            code: "use-compound-assignment",
            description: indoc! {"
                Enforces the use of compound assignment operators (e.g., `+=`, `.=`)
                over their more verbose equivalents (`$var = $var + ...`).

                Using compound assignments is more concise and idiomatic. For string
                concatenation (`.=`), it can also be more performant as it avoids
                creating an intermediate copy of the string.
            "},
            good_example: indoc! {r"
                <?php

                $count += 1;
                $message .= ' Hello';
            "},
            bad_example: indoc! {r"
                <?php

                $count = $count + 1;
                $message = $message . ' Hello';
            "},
            category: Category::BestPractices,

            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::Assignment]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::Assignment(assignment) = node else {
            return;
        };

        if !assignment.operator.is_assign() {
            return;
        }

        let Expression::Binary(binary) = assignment.rhs else {
            return;
        };

        let Some(compound_op_str) = get_compound_operator(&binary.operator) else {
            return;
        };

        let assignment_lhs_text = &ctx.source_file.contents[assignment.lhs.span().to_range_usize()];
        let binary_lhs_text = &ctx.source_file.contents[binary.lhs.span().to_range_usize()];

        if assignment_lhs_text != binary_lhs_text {
            return;
        }

        let issue = Issue::new(self.cfg.level(), "Use a compound assignment for clarity and performance.")
            .with_code(self.meta.code)
            .with_annotation(
                Annotation::primary(assignment.span())
                    .with_message("This can be written more concisely"),
            )
            .with_note("Using operators like `+=` or `.=` is more idiomatic and can be faster, especially for string concatenation.")
            .with_help(format!("Use the `{compound_op_str}` operator instead."));

        ctx.collector.propose(issue, |edits| {
            let replacement_span = assignment.operator.span().join(binary.operator.span());
            let may_be_string_offset =
                matches!(assignment.lhs, Expression::ArrayAccess(_)) && !binary.operator.is_null_coalesce();
            let may_change_before_the_read = !matches!(assignment.lhs, Expression::Variable(Variable::Direct(_)))
                && !binary.operator.is_null_coalesce()
                && may_have_side_effects(binary.rhs);
            let safety = if may_be_string_offset || may_change_before_the_read || may_have_side_effects(assignment.lhs)
            {
                Safety::PotentiallyUnsafe
            } else {
                Safety::Safe
            };

            edits.push(TextEdit::replace(replacement_span, compound_op_str).with_safety(safety));
        });
    }
}

const fn get_compound_operator(op: &BinaryOperator) -> Option<&'static str> {
    Some(match op {
        BinaryOperator::Addition(_) => "+=",
        BinaryOperator::Subtraction(_) => "-=",
        BinaryOperator::Multiplication(_) => "*=",
        BinaryOperator::Division(_) => "/=",
        BinaryOperator::Modulo(_) => "%=",
        BinaryOperator::Exponentiation(_) => "**=",
        BinaryOperator::StringConcat(_) => ".=",
        BinaryOperator::BitwiseAnd(_) => "&=",
        BinaryOperator::BitwiseOr(_) => "|=",
        BinaryOperator::BitwiseXor(_) => "^=",
        BinaryOperator::LeftShift(_) => "<<=",
        BinaryOperator::RightShift(_) => ">>=",
        BinaryOperator::NullCoalesce(_) => "??=",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use mago_text_edit::Safety;

    use super::UseCompoundAssignmentRule;
    use crate::rule::tests::collect_fix_safety;

    #[test]
    fn issue_3227() {
        let safety = collect_fix_safety::<UseCompoundAssignmentRule>(indoc! {r"
            <?php

            $data[$i] = $data[$i] ^ $key;
            $this->data[0] = $this->data[0] . 'x';
            $data[$i] = $data[$i] ?? 'x';
            $data = $data . 'x';
            $data[0]->name = $data[0]->name . 'x';
        "});

        assert_eq!(
            safety,
            [Safety::PotentiallyUnsafe, Safety::PotentiallyUnsafe, Safety::Safe, Safety::Safe, Safety::Safe]
        );
    }

    #[test]
    fn issue_3233() {
        let safety = collect_fix_safety::<UseCompoundAssignmentRule>(indoc! {r"
            <?php

            $a[$i++] = $a[$i++] ?? 1;
            $a[--$i]->total = $a[--$i]->total + 1;
            $this->next()->total = $this->next()->total + 1;
            $a[$i = 1]->total = $a[$i = 1]->total + 1;
            $a[$i + 1]->total = $a[$i + 1]->total + 1;
        "});

        assert_eq!(
            safety,
            [
                Safety::PotentiallyUnsafe,
                Safety::PotentiallyUnsafe,
                Safety::PotentiallyUnsafe,
                Safety::PotentiallyUnsafe,
                Safety::Safe
            ]
        );
    }

    #[test]
    fn right_side_may_change_a_property_before_it_is_read() {
        let safety = collect_fix_safety::<UseCompoundAssignmentRule>(indoc! {r"
            <?php

            $this->total = $this->total + $this->next();
            self::$total = self::$total . $this->next();
            $this->total = $this->total ?? $this->next();
            $this->total = $this->total + $next;
            $total = $total + $this->next();
        "});

        assert_eq!(
            safety,
            [Safety::PotentiallyUnsafe, Safety::PotentiallyUnsafe, Safety::Safe, Safety::Safe, Safety::Safe]
        );
    }
}
