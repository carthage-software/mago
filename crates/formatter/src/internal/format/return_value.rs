use mago_allocator::Arena;
use mago_allocator::vec_in;
use mago_span::HasSpan;
use mago_syntax::cst::Expression;

use crate::document::Document;
use crate::document::Group;
use crate::document::IfBreak;
use crate::document::IndentIfBreak;
use crate::document::Line;
use crate::internal::FormatterState;
use crate::internal::comment::CommentFlags;
use crate::internal::format::Format;
use crate::internal::format::binaryish::BinaryishOperator;
use crate::internal::format::binaryish::should_inline_binary_rhs_expression;
use crate::internal::format::misc::has_new_line_in_range;
use crate::internal::format::misc::is_expandable_expression;
use crate::internal::format::misc::is_simple_expression;
use crate::internal::format::misc::is_simple_single_line_expression;
use crate::internal::utils::get_left_side;
use crate::internal::utils::has_naked_left_side;
use crate::internal::utils::unwrap_parenthesized;

pub fn format_return_value<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    value: &'arena Expression<'arena>,
) -> Document<'arena, A>
where
    A: Arena,
{
    // A comment that follows the `,` or `;` after the value stays there when the value is wrapped
    // in parentheses, so that the wrapped layout reads the same when it is formatted again.
    let rest = &f.source_text[value.end_offset() as usize..];
    let trailing_comment_limit = rest
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .filter(|&offset| matches!(rest[offset], b',' | b';'))
        .map(|offset| value.end_offset() + offset as u32);
    let value = unwrap_parenthesized(value);

    if return_argument_has_leading_comment(f, value) {
        let was_inside_parens = f.is_wrapped_in_parens;
        f.is_wrapped_in_parens = true;
        let value_doc = value.format(f);
        f.is_wrapped_in_parens = was_inside_parens;

        return Document::Array(vec_in![f.arena;
            Document::String(b"("),
            Document::Indent(vec_in![f.arena; Document::Line(Line::hard()), value_doc]),
            Document::Line(Line::hard()),
            Document::String(b")"),
        ]);
    }

    if should_wrap_return_value(f, value) {
        let was_inside_parens = f.is_wrapped_in_parens;
        let previous_trailing_comment_limit = f.trailing_comment_limit;
        f.is_wrapped_in_parens = true;
        f.trailing_comment_limit = trailing_comment_limit.or(previous_trailing_comment_limit);
        let value_doc = value.format(f);
        f.trailing_comment_limit = previous_trailing_comment_limit;
        f.is_wrapped_in_parens = was_inside_parens;

        let group_id = f.next_id();

        return Document::Group(
            Group::new(vec_in![f.arena;
                Document::IfBreak(IfBreak::then(f.arena, Document::String(b"("))),
                Document::IndentIfBreak(IndentIfBreak::new(
                    group_id,
                    vec_in![f.arena; Document::Line(Line::soft()), value_doc],
                )),
                Document::Line(Line::soft()),
                Document::IfBreak(IfBreak::then(f.arena, Document::String(b")"))),
            ])
            .with_id(group_id),
        );
    }

    value.format(f)
}

fn return_argument_has_leading_comment<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    argument: &'arena Expression<'arena>,
) -> bool
where
    A: Arena,
{
    let has_wrapping_comment = |span| {
        f.has_comment_with_filter(span, CommentFlags::LEADING, |comment| {
            (!comment.is_block && f.has_newline(comment.end, false))
                || f.has_newline(comment.start, true)
                || has_new_line_in_range(f.source_text, comment.start, comment.end)
        })
    };

    if has_wrapping_comment(argument.span()) {
        return true;
    }

    if has_naked_left_side(argument) {
        let mut left_most = argument;
        while let Some(new_left_most) = get_left_side(left_most) {
            left_most = new_left_most;

            if has_wrapping_comment(left_most.span()) {
                return true;
            }
        }
    }

    false
}

fn should_wrap_return_value<'arena, A>(f: &mut FormatterState<'_, 'arena, A>, value: &'arena Expression<'arena>) -> bool
where
    A: Arena,
{
    match value {
        Expression::Binary(binary) => {
            if is_simple_expression_or_binary(f, binary.lhs)
                && is_expandable_expression(binary.rhs, true)
                && (f.settings.preserve_breaking_binary_expression
                    || should_inline_binary_rhs_expression(f, binary.rhs, &BinaryishOperator::Binary(&binary.operator)))
            {
                return false;
            }

            if is_expandable_expression(binary.lhs, false) && is_simple_expression_or_binary(f, binary.rhs) {
                return false;
            }

            true
        }
        Expression::Conditional(conditional) => match conditional.then {
            Some(then) => {
                is_expandable_expression(then, false)
                    || is_expandable_expression(conditional.r#else, false)
                    || then.is_conditional()
                    || conditional.r#else.is_conditional()
            }
            _ => true,
        },
        _ => false,
    }
}

fn is_simple_expression_or_binary<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    expr: &'arena Expression<'arena>,
) -> bool
where
    A: Arena,
{
    match expr {
        Expression::Binary(binary) => {
            should_inline_simple_expression(f, binary.lhs) && should_inline_simple_expression(f, binary.rhs)
        }
        _ => should_inline_simple_expression(f, expr),
    }
}

fn should_inline_simple_expression<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    expr: &'arena Expression<'arena>,
) -> bool
where
    A: Arena,
{
    if is_simple_expression(expr) {
        return true;
    }

    is_simple_single_line_expression(f, expr)
}
