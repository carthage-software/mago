use mago_allocator::Arena;
use mago_span::Span;
use mago_syntax::cst::Node;
use mago_text_edit::TextEdit;

use crate::context::LintContext;

/// Check if the current statement is the whole body of its parent, without braces around it.
///
/// Such a statement cannot be deleted, as the parent would take the next statement as its body.
pub fn is_braceless_body<A>(ctx: &LintContext<'_, '_, A>) -> bool
where
    A: Arena,
{
    matches!(
        ctx.get_nth_parent(1),
        Some(
            Node::WhileBody(_)
                | Node::ForBody(_)
                | Node::ForeachBody(_)
                | Node::DeclareBody(_)
                | Node::DoWhile(_)
                | Node::IfStatementBody(_)
                | Node::IfStatementBodyElseIfClause(_)
                | Node::IfStatementBodyElseClause(_)
        )
    )
}

/// Deletes a statement or a clause, except for a closing tag at its end.
pub fn delete_statement(contents: &[u8], span: Span) -> TextEdit {
    replace_statement(contents, span, "")
}

/// Replaces a statement or a clause, except for a closing tag at its end.
pub fn replace_statement(contents: &[u8], span: Span, replacement: &str) -> TextEdit {
    let range = span.to_range();
    let end = if contents[span.to_range_usize()].ends_with(b"?>") { range.end - 2 } else { range.end };

    TextEdit::replace(range.start..end, replacement)
}
