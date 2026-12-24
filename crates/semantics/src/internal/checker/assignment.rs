use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Assignment;
use mago_syntax::cst::AssignmentOperator;

use crate::internal::checker::array::check_destructuring_target;
use crate::internal::checker::globals::check_globals_append;
use crate::internal::checker::globals::check_globals_reference;
use crate::internal::checker::globals::check_globals_write;
use crate::internal::context::Context;

#[inline]
pub fn check_assignment(assignment: &Assignment, context: &mut Context<'_, '_, '_>) {
    if assignment.operator.is_assign() {
        check_destructuring_target(assignment.lhs, context);
        check_globals_reference(assignment.rhs, context);
    } else {
        check_globals_write(assignment.lhs, context);
    }

    check_globals_append(assignment.lhs, context);

    if context.version.is_supported(Feature::NullCoalesceAssign) {
        return;
    }

    let AssignmentOperator::Coalesce(operator) = assignment.operator else {
        return;
    };

    context.report(
        Issue::error("The `??=` (null coalesce assignment) operator is only available in PHP 7.4 and later.")
            .with_annotation(
                Annotation::primary(operator.span()).with_message("Null coalesce assignment operator `??=` used here."),
            )
            .with_note("Use a manual check-and-assignment approach if you need compatibility with older PHP versions.")
            .with_help("Replace `$var ??= <default>` with `$var = $var ?? <default>`."),
    );
}
