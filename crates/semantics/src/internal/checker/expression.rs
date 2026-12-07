use mago_php_version::feature::Feature;
use mago_reporting::Annotation;
use mago_reporting::Issue;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Access;
use mago_syntax::cst::ArrayAccess;
use mago_syntax::cst::Call;
use mago_syntax::cst::Conditional;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::Instantiation;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;

use crate::internal::context::Context;

#[inline]
pub fn check_for_new_without_parenthesis(object_expr: &Expression, context: &mut Context<'_, '_, '_>, operation: &str) {
    if context.version.is_supported(Feature::NewWithoutParentheses) {
        return;
    }

    let Expression::Instantiation(instantiation) = object_expr else {
        return;
    };

    context.report(
        Issue::error(format!(
            "Direct {operation} on `new` expressions without parentheses is only available in PHP 8.4 and above."
        ))
        .with_annotation(
            Annotation::primary(instantiation.span())
                .with_message(format!("Unparenthesized `new` expression used for {operation}.")),
        ),
    );
}

#[inline]
pub fn check_instantiation_class_reference(instantiation: &Instantiation, context: &mut Context<'_, '_, '_>) {
    if let Some((span, operator)) = invalid_class_reference_break(instantiation.class) {
        context.report(
            Issue::error(format!("`{operator}` cannot follow a class name in a `new` expression."))
                .with_annotation(Annotation::primary(span).with_message(format!("`{operator}` not allowed here")))
                .with_annotation(Annotation::secondary(instantiation.new.span).with_message("`new` starts here"))
                .with_note("Only variable roots may extend with member access; class names terminate.")
                .with_help("Wrap the new expression in parentheses, e.g. `(new Foo())->bar()`."),
        );
    }
}

fn invalid_class_reference_break(class: &Expression) -> Option<(Span, &'static str)> {
    match class {
        Expression::Identifier(_)
        | Expression::ConstantAccess(_)
        | Expression::Self_(_)
        | Expression::Parent(_)
        | Expression::Static(_)
        | Expression::Parenthesized(_)
        | Expression::Variable(_) => None,
        Expression::Access(Access::StaticProperty(_)) => None,
        Expression::Access(Access::ClassConstant(c)) => Some((c.double_colon, "::")),
        Expression::Access(Access::Property(p)) => (!is_new_variable_chain(p.object)).then_some((p.arrow, "->")),
        Expression::Access(Access::NullSafeProperty(p)) => {
            (!is_new_variable_chain(p.object)).then_some((p.question_mark_arrow, "?->"))
        }
        Expression::ArrayAccess(a) => (!is_new_variable_chain(a.array)).then_some((a.left_bracket, "[")),
        other => Some((other.span(), "this expression")),
    }
}

const fn is_new_variable_chain(expr: &Expression) -> bool {
    match expr {
        Expression::Variable(_) => true,
        Expression::Access(Access::StaticProperty(_)) => true,
        Expression::Access(Access::Property(p)) => is_new_variable_chain(p.object),
        Expression::Access(Access::NullSafeProperty(p)) => is_new_variable_chain(p.object),
        Expression::ArrayAccess(a) => is_new_variable_chain(a.array),
        _ => false,
    }
}

#[inline]
pub fn check_for_clone_with(expr: &Expression, context: &mut Context<'_, '_, '_>) {
    if context.version.is_supported(Feature::CloneWith) {
        return;
    }

    let Expression::Call(Call::Function(FunctionCall { function, argument_list })) = expr else {
        return;
    };

    let Expression::Identifier(clone_ident) = function else {
        return;
    };

    if !clone_ident.value().eq_ignore_ascii_case(b"clone") {
        return;
    }

    if argument_list.arguments.len() <= 1 {
        return;
    }

    context.report(
        Issue::error("Cloning with properties is only available in PHP 8.5 and above.".to_string())
        .with_annotation(
            Annotation::primary(clone_ident.span())
                .with_message("Clone with properties used here."),
        )
        .with_note(
            "Consider using a standard clone operation without additional properties for compatibility with earlier PHP versions.",
        ).with_help(
            "Upgrade to PHP 8.5 or above to use cloning with properties.",
        )
    );
}

#[inline]
pub fn is_void_cast(expression: &Expression<'_>) -> bool {
    matches!(expression, Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::VoidCast(..), .. }))
}

#[inline]
pub fn check_void_cast_position(expression: &Expression<'_>, context: &mut Context<'_, '_, '_>) {
    let Expression::UnaryPrefix(UnaryPrefix { operator: UnaryPrefixOperator::VoidCast(span, _), .. }) = expression
    else {
        return;
    };

    if context.statement_void_casts.contains(&expression.span()) {
        return;
    }

    context.report(
        Issue::error("The `void` cast can only be used as a statement.")
            .with_annotation(Annotation::primary(*span).with_message("Void cast used as a value here."))
            .with_note("PHP compiles `(void)` only as a statement on its own or as an expression of a `for` loop.")
            .with_help("Move the `(void)` cast to a statement of its own, or drop it."),
    );
}

#[inline]
pub fn check_array_access(array_access: &ArrayAccess<'_>, context: &mut Context<'_, '_, '_>) {
    if context.version.is_supported(Feature::CurlyBraceOffsetAccess)
        || context.get_code_snippet(array_access.left_bracket) != b"{"
    {
        return;
    }

    context.report(
        Issue::error("Array and string offset access using curly braces is no longer supported in PHP 8.0 and later.")
            .with_annotation(
                Annotation::primary(array_access.left_bracket.join(array_access.right_bracket))
                    .with_message("Curly brace offset access used here."),
            )
            .with_help("Use square brackets instead, e.g. `$value[0]`."),
    );
}

#[inline]
pub fn check_unary_prefix_operator(unary_prefix_operator: &UnaryPrefixOperator, context: &mut Context<'_, '_, '_>) {
    if !context.version.is_supported(Feature::UnsetCast)
        && let UnaryPrefixOperator::UnsetCast(span, _) = unary_prefix_operator
    {
        context.report(
            Issue::error("The `unset` cast is no longer supported in PHP 8.0 and later.")
                .with_annotation(Annotation::primary(*span).with_message("Unset cast used here.")),
        );
    }

    if !context.version.is_supported(Feature::VoidCast)
        && let UnaryPrefixOperator::VoidCast(span, _) = unary_prefix_operator
    {
        context.report(
            Issue::error("The `void` cast is only available in PHP 8.5 and later.")
                .with_annotation(Annotation::primary(*span).with_message("Void cast used here.")),
        );
    }
}

#[inline]
pub fn check_conditional(conditional: &Conditional, context: &mut Context<'_, '_, '_>) {
    if context.version.is_supported(Feature::UnparenthesizedNestedTernary)
        || matches!(context.constant_expressions.last(), Some(true))
    {
        return;
    }

    let Expression::Conditional(nested) = conditional.condition else {
        return;
    };

    let (form, help) = match (nested.then.is_some(), conditional.then.is_some()) {
        (true, true) => ("a ? b : c ? d : e", "Use either `(a ? b : c) ? d : e` or `a ? b : (c ? d : e)`."),
        (true, false) => ("a ? b : c ?: d", "Use either `(a ? b : c) ?: d` or `a ? b : (c ?: d)`."),
        (false, true) => ("a ?: b ? c : d", "Use either `(a ?: b) ? c : d` or `a ?: (b ? c : d)`."),
        (false, false) => return,
    };

    context.report(
        Issue::error(format!("Unparenthesized `{form}` is no longer supported in PHP 8.0 and later."))
            .with_annotation(Annotation::primary(nested.span()).with_message("Nested ternary without parentheses."))
            .with_annotation(
                Annotation::secondary(conditional.question_mark).with_message("Outer ternary continues here."),
            )
            .with_help(help),
    );
}
