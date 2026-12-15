use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_syntax::cst::Expression;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Variable;

use crate::internal::context::Context;

fn is_globals(expression: &Expression) -> bool {
    matches!(expression, Expression::Variable(Variable::Direct(variable)) if variable.name == b"$GLOBALS")
}

/// The `&$GLOBALS` of an expression bound by reference, if it is one.
fn referenced_globals<'ast, 'arena>(expression: &'ast Expression<'arena>) -> Option<&'ast Expression<'arena>> {
    match expression {
        Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::Reference(_), operand })
            if is_globals(operand) =>
        {
            Some(expression)
        }
        _ => None,
    }
}

fn report(context: &mut Context<'_, '_, '_>, expression: &Expression, message: &str) {
    context.report(
        Issue::error(message.to_string())
            .with_annotation(Annotation::primary(expression.span()).with_message("`$GLOBALS` used here."))
            .with_note("Since PHP 8.1, `$GLOBALS` is a read-only copy of the global symbol table.")
            .with_help("Write single entries with `$GLOBALS[$name] = $value` instead."),
    );
}

/// `$GLOBALS` written as a whole: assigned, incremented, unset, or used as a destructuring target.
pub fn check_globals_write(target: &Expression, context: &mut Context<'_, '_, '_>) {
    if context.version.is_supported(Feature::RestrictedGlobalsUsage) && is_globals(target) {
        report(context, target, "`$GLOBALS` can only be modified using the `$GLOBALS[$name] = $value` syntax.");
    }
}

/// `$GLOBALS[] = ...`, including a deeper write under the appended item.
pub fn check_globals_append(target: &Expression, context: &mut Context<'_, '_, '_>) {
    if !context.version.is_supported(Feature::RestrictedGlobalsUsage) {
        return;
    }

    let mut current = target;
    loop {
        match current {
            Expression::ArrayAppend(append) if is_globals(append.array) => {
                report(context, append.array, "Cannot append to `$GLOBALS`.");
                return;
            }
            Expression::ArrayAppend(append) => current = append.array,
            Expression::ArrayAccess(access) => current = access.array,
            _ => return,
        }
    }
}

/// `&$GLOBALS` bound to a variable.
pub fn check_globals_reference(value: &Expression, context: &mut Context<'_, '_, '_>) {
    if context.version.is_supported(Feature::RestrictedGlobalsUsage)
        && let Some(reference) = referenced_globals(value)
    {
        report(context, reference, "Cannot acquire reference to `$GLOBALS`.");
    }
}

/// `&$GLOBALS` as an array item, which writes it.
pub fn check_globals_array_item(value: &Expression, context: &mut Context<'_, '_, '_>) {
    if context.version.is_supported(Feature::RestrictedGlobalsUsage)
        && let Some(reference) = referenced_globals(value)
    {
        report(context, reference, "`$GLOBALS` can only be modified using the `$GLOBALS[$name] = $value` syntax.");
    }
}
