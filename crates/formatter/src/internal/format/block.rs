use mago_allocator::Arena;
use mago_allocator::vec_in;
use mago_span::HasSpan;
use mago_span::Position;
use mago_span::Span;
use mago_syntax::cst::Node;
use mago_syntax::cst::Sequence;
use mago_syntax::cst::Statement;

use crate::document::BreakMode;
use crate::document::Document;
use crate::document::Group;
use crate::document::Line;
use crate::internal::FormatterState;
use crate::internal::format::Format;
use crate::internal::format::statement;

pub(super) fn print_block_of_nodes<'ast, 'arena, T, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    left_brace: &Span,
    nodes: &'arena Sequence<'arena, T>,
    right_brace: &Span,
    inline_empty: bool,
) -> Document<'arena, A>
where
    T: Format<'arena, A> + HasSpan,
    A: Arena,
{
    let length = nodes.len();
    let mut contents = vec_in![f.arena; Document::String(b"{")];
    if let Some(c) = f.print_trailing_comments(*left_brace) {
        contents.push(c);
    }

    if length != 0 {
        let mut formatted = vec_in![f.arena; Document::Line(Line::hard())];
        for (i, item) in nodes.iter().enumerate() {
            formatted.push(item.format(f));

            if i < (length - 1) {
                formatted.push(Document::Line(Line::hard()));
                let end = if matches!(f.current_node(), Node::SwitchBraceDelimitedBody(_)) {
                    f.end_offset_with_printed_comments(item.span())
                } else {
                    item.end_offset()
                };
                if f.is_next_line_empty_after_index(end) {
                    formatted.push(Document::Line(Line::hard()));
                }
            }
        }

        contents.push(Document::Indent(formatted));
    }

    if let Some(comments) = f.print_dangling_comments(left_brace.join(*right_brace), true) {
        if length > 0 && f.settings.empty_line_before_dangling_comments {
            contents.push(Document::Line(Line::soft()));
        }

        contents.push(comments);
    } else if length > 0 || !inline_empty {
        contents.push(Document::Line(Line::hard()));
    }

    contents.push(Document::String(b"}"));
    if let Some(comments) = f.print_trailing_comments(*right_brace) {
        contents.push(comments);
    }

    Document::Group(Group::new(contents))
}

pub(super) fn print_block<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    left_brace: &'arena Span,
    stmts: &'arena Sequence<'arena, Statement<'arena>>,
    right_brace: &'arena Span,
) -> Document<'arena, A>
where
    A: Arena,
{
    let mut contents = vec_in![f.arena];
    contents.push(Document::String(b"{"));
    if let Some(c) = f.print_trailing_comments(*left_brace) {
        contents.push(c);
    }

    let has_statements = stmts.iter().any(|stmt| !matches!(stmt, Statement::Noop(_)));
    let is_empty = !has_statements && block_is_empty(f, left_brace, right_brace);

    let has_inline_body = has_statements && {
        matches!((stmts.first(), stmts.last()), (Some(Statement::ClosingTag(_)), Some(Statement::OpeningTag(_))))
    };

    let should_break = if has_statements {
        let mut statements = statement::print_statement_sequence(f, stmts);
        if has_inline_body {
            statements.insert(0, Document::space());
        } else {
            statements.insert(0, Document::Line(Line::hard()));
        }

        contents.push(Document::Indent(statements));

        true
    } else if !is_empty {
        true
    } else {
        let parent = f.parent_node();
        // in case the block is empty, we still want to add a new line
        // in some cases.
        match &parent {
            // functions, and methods
            Node::Method(method) => {
                if method.name.value.eq_ignore_ascii_case(b"__construct") {
                    !f.settings.inline_empty_constructor_braces
                } else {
                    !f.settings.inline_empty_method_braces
                }
            }
            Node::Closure(_) => !f.settings.inline_empty_closure_braces,
            Node::PropertyHookConcreteBody(_) => !f.settings.inline_empty_method_braces,
            Node::Function(_) => !f.settings.inline_empty_function_braces,
            // try, catch, finally
            Node::Try(_) | Node::TryCatchClause(_) | Node::TryFinallyClause(_) => true,
            Node::Statement(_) => {
                let grand_parent = f.grandparent_node();

                match grand_parent {
                    // control structures
                    Some(
                        Node::ForBody(_)
                        | Node::WhileBody(_)
                        | Node::DoWhile(_)
                        | Node::If(_)
                        | Node::IfStatementBody(_)
                        | Node::IfStatementBodyElseClause(_)
                        | Node::IfStatementBodyElseIfClause(_)
                        | Node::ForeachBody(_),
                    ) => !f.settings.inline_empty_control_braces,
                    _ => false,
                }
            }
            _ => false,
        }
    };

    let next_branch_comments = stmts
        .last()
        .filter(|_| !has_inline_body)
        .and_then(|last| f.first_comment_of_next_branch(last.span(), *right_brace));
    let comments_end = next_branch_comments.map_or(right_brace.end, Position::new);
    if let Some(comments) =
        f.print_dangling_comments(Span::new(right_brace.file_id, left_brace.start, comments_end), true)
    {
        if has_statements && f.settings.empty_line_before_dangling_comments {
            contents.push(Document::Line(Line::soft()));
        }

        contents.push(comments);
    } else if has_inline_body {
        contents.push(Document::space());
    } else if should_break {
        contents.push(Document::Line(Line::soft()));
    }

    if let Some(offset) = next_branch_comments {
        if f.is_previous_line_empty(offset) {
            contents.push(Document::Line(Line::hard()));
        }

        contents.extend(f.print_dangling_comments(left_brace.join(*right_brace), false));
    }

    contents.push(Document::String(b"}"));
    if let Some(comments) = f.print_trailing_comments(*right_brace) {
        contents.push(comments);
    }

    Document::Group(Group::new(contents).with_break_mode(if should_break { BreakMode::Force } else { BreakMode::Auto }))
}

pub(super) fn print_block_body<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    stmts: &'arena Sequence<'arena, Statement<'arena>>,
) -> Option<Document<'arena, A>>
where
    A: Arena,
{
    let has_body = stmts.iter().any(|stmt| !matches!(stmt, Statement::Noop(_)));

    if has_body { Some(Document::Array(statement::print_statement_sequence(f, stmts))) } else { None }
}

pub fn block_is_empty<A>(f: &FormatterState<'_, '_, A>, left_brace: &Span, right_brace: &Span) -> bool
where
    A: Arena,
{
    let content = &f.source_text[left_brace.end.offset as usize..right_brace.start.offset as usize];

    for &c in content {
        if !c.is_ascii_whitespace() || c == b';' {
            return false;
        }
    }

    true
}
