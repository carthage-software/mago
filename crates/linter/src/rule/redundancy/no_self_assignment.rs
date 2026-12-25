use indoc::indoc;
use mago_allocator::Arena;

use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_reporting::Level;
use mago_span::HasSpan;
use mago_syntax::cst::Access;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Variable;

use crate::category::Category;
use crate::context::LintContext;
use crate::requirements::RuleRequirements;
use crate::rule::Config;
use crate::rule::LintRule;
use crate::rule::utils::statement::is_braceless_body;
use crate::rule::utils::statement::replace_statement;
use crate::rule_meta::RuleMeta;
use crate::settings::RuleSettings;

#[derive(Debug, Clone)]
pub struct NoSelfAssignmentRule {
    meta: &'static RuleMeta,
    cfg: NoSelfAssignmentConfig,
}

level_config!(NoSelfAssignmentConfig, Level::Warning);

impl LintRule for NoSelfAssignmentRule {
    type Config = NoSelfAssignmentConfig;

    fn meta() -> &'static RuleMeta {
        &RuleMeta {
            name: "No Self Assignment",
            code: "no-self-assignment",
            description: indoc! {"
                Detects and removes self-assignments where a variable or property is assigned to itself.

                Self-assignments have no effect and are typically mistakes or leftover from refactoring.
                For object properties, the fix is marked as potentially unsafe because reading or writing
                properties may have side effects through magic methods (__get, __set) or property hooks (PHP 8.4+).
            "},
            good_example: indoc! {r"
                <?php

                $a = $b;
                $this->x = $other->x;
                $foo->bar = $baz->bar;
            "},
            bad_example: indoc! {r"
                <?php

                $a = $a;
                $this->x = $this->x;
                $foo->bar = $foo->bar;
            "},
            category: Category::Redundancy,
            requirements: RuleRequirements::None,
        }
    }

    fn targets() -> &'static [NodeKind] {
        &[NodeKind::ExpressionStatement]
    }

    fn build(settings: &RuleSettings<Self::Config>) -> Self {
        Self { meta: Self::meta(), cfg: settings.config }
    }

    fn check<'arena, A>(&self, ctx: &mut LintContext<'_, 'arena, A>, node: Node<'_, 'arena>)
    where
        A: Arena,
    {
        let Node::ExpressionStatement(statement) = node else { return };
        let Expression::Assignment(assignment) = statement.expression else { return };

        // Only check plain assignment operator (=), not compound assignments (+=, -=, etc.)
        if !assignment.operator.is_assign() {
            return;
        }

        // Check if LHS and RHS are semantically equivalent
        if !are_expressions_equivalent(assignment.lhs, assignment.rhs) {
            return;
        }

        // Determine safety based on expression type
        let is_potentially_unsafe = is_object_property_access(assignment.lhs);

        let issue = Issue::new(self.cfg.level(), "Self-assignment has no effect.")
            .with_code(self.meta.code)
            .with_annotation(
                Annotation::primary(assignment.span()).with_message("This assignment assigns a value to itself"),
            )
            .with_note("Self-assignments are redundant and typically indicate a mistake or leftover from refactoring.")
            .with_help("Remove this self-assignment statement.");

        let contents = ctx.source_file.contents.as_ref();
        let is_braceless_body = is_braceless_body(ctx);

        ctx.collector.propose(issue, |edits| {
            // Delete the entire statement including the semicolon
            let edit = replace_statement(contents, statement.span(), if is_braceless_body { "{}" } else { "" });
            edits.push(if is_potentially_unsafe {
                // Object property access may have side effects through __get/__set or property hooks
                edit.with_safety(mago_text_edit::Safety::PotentiallyUnsafe)
            } else {
                edit
            });
        });
    }
}

/// Check if two expressions are semantically equivalent.
#[inline]
fn are_expressions_equivalent<'arena>(lhs: &Expression<'arena>, rhs: &Expression<'arena>) -> bool {
    match (lhs, rhs) {
        // Variable: $a = $a
        (Expression::Variable(lhs_var), Expression::Variable(rhs_var)) => variables_equal(lhs_var, rhs_var),
        // Object property access: $foo->bar = $foo->bar
        (Expression::Access(lhs_access), Expression::Access(rhs_access)) => {
            property_accesses_equal(lhs_access, rhs_access)
        }

        _ => false,
    }
}

/// Check if a variable expression is an object property access.
const fn is_object_property_access(expr: &Expression) -> bool {
    matches!(expr, Expression::Access(_))
}

/// Check if two variables are the same.
#[inline]
fn variables_equal<'arena>(lhs: &Variable<'arena>, rhs: &Variable<'arena>) -> bool {
    match (lhs, rhs) {
        (Variable::Direct(lhs_direct), Variable::Direct(rhs_direct)) => lhs_direct.name == rhs_direct.name,
        _ => false,
    }
}

/// Check if two property access expressions are equivalent.
#[inline]
fn property_accesses_equal<'arena>(lhs: &Access<'arena>, rhs: &Access<'arena>) -> bool {
    match (lhs, rhs) {
        (Access::Property(lhs_prop), Access::Property(rhs_prop)) => {
            // Check if the objects are the same
            if !are_expressions_equivalent(lhs_prop.object, rhs_prop.object) {
                return false;
            }

            // Check if the property names are the same
            match (&lhs_prop.property, &rhs_prop.property) {
                (ClassLikeMemberSelector::Identifier(lhs_id), ClassLikeMemberSelector::Identifier(rhs_id)) => {
                    lhs_id.value == rhs_id.value
                }
                _ => false,
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use super::NoSelfAssignmentRule;
    use crate::test_lint_fix;

    test_lint_fix! {
        name = fix_keeps_a_body_for_a_braceless_parent,
        rule = NoSelfAssignmentRule,
        code = indoc! {r"
            <?php

            if ($a) $b = $b;
            foreach ($c as $d) $d = $d;
            $a = $a;
            c();
            $a = $a ?>
        "},
        fixed = indoc! {r"
            <?php

            if ($a) {}
            foreach ($c as $d) {}

            c();
            ?>
        "}
    }
}
