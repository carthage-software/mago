use mago_allocator::Arena;
use mago_allocator::vec::Vec;
use mago_allocator::vec_in;

use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Array;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Conditional;
use mago_syntax::cst::Expression;
use mago_syntax::cst::LegacyArray;
use mago_syntax::cst::List;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::token::GetPrecedence;
use mago_syntax::token::Precedence;

use crate::document::BreakMode;
use crate::document::Document;
use crate::document::Group;
use crate::document::IfBreak;
use crate::document::IndentIfBreak;
use crate::document::Line;
use crate::internal::FormatterState;
use crate::internal::comment::CommentFlags;
use crate::internal::format::Format;
use crate::internal::format::format_token;
use crate::internal::format::misc;
use crate::internal::utils::is_at_call_like_expression;
use crate::internal::utils::is_at_callee;
use crate::internal::utils::unwrap_parenthesized;

/// An internal-only enum to represent operators that should be formatted
/// like binary operators. This allows us to reuse the same complex formatting
/// logic for both true `BinaryOperator`s and other constructs like the
/// Elvis operator (`?:`) from a `Conditional` node, without polluting
/// the public CST in `mago_syntax`.
#[derive(Clone, Copy)]
pub(super) enum BinaryishOperator<'arena> {
    Binary(&'arena BinaryOperator<'arena>),
    Elvis(Span),
}

struct BinaryishOperation<'arena, A>
where
    A: Arena,
{
    left: &'arena Expression<'arena>,
    operator: BinaryishOperator<'arena>,
    right: &'arena Expression<'arena>,
    is_inside_parenthesis: bool,
    is_nested: bool,
    should_break: bool,
    should_inline: bool,
    rhs_is_parenthesized_lassoc_subchain: bool,
    is_left_parenthesized: bool,
    is_right_parenthesized: bool,
    right_prefix: Option<Document<'arena, A>>,
    /// The flattened binary whose left operand is `right`, entered while `right` is printed.
    right_parent: Option<&'arena Expression<'arena>>,
}

enum NullCoalescePart<'arena, A>
where
    A: Arena,
{
    Expression(&'arena Expression<'arena>, Option<&'arena Expression<'arena>>),
    Operator(BinaryishOperator<'arena>),
    Leading(Document<'arena, A>),
}

impl<'arena> BinaryishOperator<'arena> {
    fn precedence(self) -> Precedence {
        match self {
            Self::Binary(op) => op.precedence(),
            Self::Elvis(_) => Precedence::ElvisOrConditional,
        }
    }

    fn as_bytes(self) -> &'arena [u8] {
        match self {
            Self::Binary(op) => op.as_bytes(),
            Self::Elvis(_) => b"?:",
        }
    }

    fn span(self) -> Span {
        match self {
            Self::Binary(op) => op.span(),
            Self::Elvis(span) => span,
        }
    }

    fn is_elvis(self) -> bool {
        matches!(self, Self::Elvis(_))
    }

    fn is_comparison(self) -> bool {
        matches!(self, Self::Binary(op) if op.is_comparison())
    }

    fn is_logical(self) -> bool {
        matches!(self, Self::Binary(op) if op.is_logical())
    }

    fn is_null_coalesce(self) -> bool {
        matches!(self, Self::Binary(op) if op.is_null_coalesce())
    }

    fn is_equality(self) -> bool {
        matches!(self, Self::Binary(op) if op.is_equality())
    }

    fn is_concatenation(self) -> bool {
        matches!(self, Self::Binary(op) if op.is_concatenation())
    }

    fn is_bitwise(self) -> bool {
        matches!(self, Self::Binary(op) if op.is_bitwise())
    }

    fn is_bit_shift(self) -> bool {
        matches!(self, Self::Binary(op) if op.is_bit_shift())
    }

    fn is_same_as(self, other: &BinaryishOperator<'arena>) -> bool {
        match (self, other) {
            (Self::Binary(op1), Self::Binary(op2)) => op1.is_same_as(op2),
            (Self::Elvis(_), Self::Elvis(_)) => true,
            _ => false,
        }
    }

    fn is_low_precedence(self) -> bool {
        matches!(self, Self::Binary(op) if op.is_low_precedence())
    }
}

pub(super) fn print_binaryish_expression<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    left: &'arena Expression<'arena>,
    operator: BinaryishOperator<'arena>,
    right: &'arena Expression<'arena>,
) -> Document<'arena, A>
where
    A: Arena,
{
    let original_left = left;
    let original_right = right;
    let left = unwrap_parenthesized(left);
    let right = unwrap_parenthesized(right);

    let preserves_breaking_layout = f.settings.preserve_breaking_binary_expression;

    let grandparent = f.grandparent_node();

    let is_control_structure_condition = matches!(
        grandparent,
        Some(
            Node::If(_)
                | Node::IfStatementBodyElseIfClause(_)
                | Node::IfColonDelimitedBodyElseIfClause(_)
                | Node::While(_)
                | Node::Switch(_)
                | Node::DoWhile(_)
                | Node::Match(_)
        )
    );
    let is_inside_parenthesis = f.is_wrapped_in_parens
        || is_control_structure_condition
        || matches!(grandparent, Some(Node::PositionalArgument(_) | Node::NamedArgument(_)));

    let is_breaking_concat_in_arg = operator.is_concatenation()
        && matches!(grandparent, Some(Node::PositionalArgument(_) | Node::NamedArgument(_)))
        && (matches!(left, Expression::Call(_)) || matches!(right, Expression::Call(_)));

    if is_breaking_concat_in_arg {
        let has_space_around = match operator {
            BinaryishOperator::Binary(BinaryOperator::StringConcat(_)) => {
                f.settings.space_around_concatenation_binary_operator
            }
            _ => true,
        };
        let group_id = f.next_id();

        return Document::Group(
            Group::new(vec_in![f.arena;
                left.format(f),
                Document::IndentIfBreak(IndentIfBreak::new(group_id, vec_in![f.arena;
                    Document::Line(if has_space_around { Line::default() } else { Line::soft() }),
                    format_token(f, operator.span(), operator.as_bytes()),
                    Document::String(if has_space_around { b" " } else { b"" }),
                    right.format(f),
                ])),
            ])
            .with_id(group_id),
        );
    }

    let is_nested_same_precedence_subchain = matches!(
        grandparent,
        Some(Node::Binary(parent_binary))
            if should_flatten(
                &operator,
                &BinaryishOperator::Binary(&parent_binary.operator),
            ) && (operator.is_logical() || operator.is_comparison())
    );

    let parts = if operator.is_null_coalesce()
        && (matches!(left, Expression::Binary(binary) if binary.operator.is_null_coalesce())
            || matches!(right, Expression::Binary(binary) if binary.operator.is_null_coalesce()))
    {
        print_null_coalesce_chain_parts(f, left, operator, original_right, is_inside_parenthesis)
    } else {
        print_binaryish_expression_parts(
            f,
            original_left,
            operator,
            original_right,
            is_inside_parenthesis,
            is_nested_same_precedence_subchain,
        )
    };

    if is_inside_parenthesis {
        let lhs_is_binary = left.is_binary();
        let rhs_is_binary = right.is_binary();
        if ((!lhs_is_binary && !rhs_is_binary) || !operator.is_logical()) && !preserves_breaking_layout {
            return Document::Group(Group::new(parts));
        }

        if !preserves_breaking_layout
            || is_control_structure_condition
            || (f.is_wrapped_in_parens
                && matches!(grandparent, Some(Node::Binary(_) | Node::UnaryPrefix(_) | Node::UnaryPostfix(_))))
        {
            return Document::Array(parts);
        }
    }

    if is_at_callee(f) || matches!(f.grandparent_node(), Some(Node::UnaryPrefix(_) | Node::UnaryPostfix(_))) {
        return Document::Group(Group::new(vec_in![f.arena;
            Document::Indent(vec_in![f.arena; Document::Line(Line::soft()), Document::Array(parts)]),
            Document::Line(Line::soft()),
        ]));
    }

    let should_not_indent = matches!(
        grandparent,
        Some(Node::Binary(parent_binary))
            if (parent_binary.operator.is_comparison() && operator.is_comparison())
                || (parent_binary.operator.is_logical() && operator.is_logical())
    ) || (matches!(grandparent, Some(Node::Return(_) | Node::Throw(_)))
        && !preserves_breaking_layout)
        || matches!(grandparent, Some(Node::ArrowFunction(func)) if func.arrow.is_before(&operator.span()))
        || matches!(grandparent, Some(Node::For(r#for)) if r#for.body.span().is_after(&operator.span()))
        || (matches!(grandparent, Some(Node::Conditional(_)))
            && !matches!(f.great_grandparent_node(), Some(Node::Return(_) | Node::Throw(_)))
            && !is_at_call_like_expression(f)
            && f.nth_parent_kind(4).is_some_and(|n| {
                matches!(
                    n,
                    Node::Assignment(_)
                        | Node::PropertyItem(_)
                        | Node::ConstantItem(_)
                        | Node::Binary(_)
                        | Node::KeyValueArrayElement(_)
                        | Node::ValueArrayElement(_)
                        | Node::VariadicArrayElement(_)
                        | Node::PositionalArgument(_)
                        | Node::NamedArgument(_)
                        | Node::Return(_)
                        | Node::Throw(_)
                        | Node::Yield(_)
                )
            }));

    let should_indent_if_inlining =
        matches!(grandparent, Some(Node::Assignment(_) | Node::PropertyItem(_) | Node::ConstantItem(_)));

    let same_precedence_sub_expression = match left {
        Expression::Binary(binary) => should_flatten(&BinaryishOperator::Binary(&binary.operator), &operator),
        Expression::Conditional(conditional @ Conditional { then: None, .. }) => {
            should_flatten(&BinaryishOperator::Elvis(conditional.question_mark.join(conditional.colon)), &operator)
        }
        _ => false,
    };

    let should_inline_logical_or_coalesce_rhs = should_inline_binary_rhs_expression(f, right, &operator);

    if should_not_indent {
        if is_nested_same_precedence_subchain {
            return Document::Array(parts);
        }

        return Document::Group(Group::new(parts));
    }

    // When indent_binary_expression_continuation is enabled in an assignment
    // context, operators like ?? that would normally skip indentation (because
    // their RHS is "inlined") should still get indented.
    let preserve_breaking_continuation = preserves_breaking_layout
        && (should_indent_if_inlining
            || f.is_wrapped_in_parens
            || matches!(grandparent, Some(Node::Return(_) | Node::Throw(_))))
        && ((!f.is_in_inlined_binary_chain && is_lassoc_subchain(&operator, right))
            || misc::has_new_line_in_range(f.source_text, left.end_offset(), original_right.start_offset()));

    let indent_assignment_continuation = f.settings.indent_binary_expression_continuation;
    let indent_continuation = should_inline_logical_or_coalesce_rhs
        && !same_precedence_sub_expression
        && indent_assignment_continuation
        && (should_indent_if_inlining
            || matches!(f.parent_node(), Node::Assignment(_) | Node::PropertyItem(_) | Node::ConstantItem(_)))
        || preserve_breaking_continuation;

    if should_inline_logical_or_coalesce_rhs && !same_precedence_sub_expression && !indent_continuation {
        return Document::Group(Group::new(parts));
    }

    if !should_inline_logical_or_coalesce_rhs && should_indent_if_inlining {
        if indent_assignment_continuation
            && (operator.is_null_coalesce() || operator.is_comparison() || operator.is_equality())
        {
            let split_index = 1.min(parts.len());
            let mut head_parts = parts;
            let tail_parts = head_parts.split_off(split_index);

            head_parts.push(Document::Indent(tail_parts));

            return Document::Group(Group::new(head_parts));
        }

        return Document::Group(Group::new(parts));
    }

    let split_index = 1.min(parts.len());
    let mut head_parts = parts;
    let tail_parts = head_parts.split_off(split_index);

    if indent_continuation {
        // Use Indent directly rather than IndentIfBreak because the line
        // break happens inside a nested group, not at the outer group level,
        // so IndentIfBreak's group would not trigger.
        head_parts.push(Document::Indent(tail_parts));

        return Document::Group(Group::new(head_parts));
    }

    if same_precedence_sub_expression && should_inline_logical_or_coalesce_rhs {
        head_parts.extend(tail_parts);
        return Document::Group(Group::new(head_parts));
    }

    let group_id = f.next_id();

    head_parts.push(Document::IndentIfBreak(IndentIfBreak::new(group_id, tail_parts)));

    Document::Group(Group::new(head_parts).with_id(group_id))
}

fn print_binaryish_expression_parts<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    left: &'arena Expression<'arena>,
    operator: BinaryishOperator<'arena>,
    right: &'arena Expression<'arena>,
    is_inside_parenthesis: bool,
    is_nested: bool,
) -> Vec<'arena, Document<'arena, A>, A>
where
    A: Arena,
{
    let original_left = left;
    let left = unwrap_parenthesized(left);
    let original_right = right;
    let right = unwrap_parenthesized(right);
    let is_original_right_parenthesized = !std::ptr::eq(original_right, right);
    let should_break = f.has_placed_trailing_line_comment(left.span())
        || f.has_placed_trailing_line_comment(right.span())
        || f.has_placed_leading_own_line_comment(right.span())
        || has_own_line_comment_in_left_chain(f, left)
        || (is_original_right_parenthesized && has_placed_leading_comment_in_leftmost(f, original_right))
        || (f.settings.preserve_breaking_binary_expression
            && misc::has_new_line_in_range(f.source_text, original_left.end_offset(), original_right.start_offset()));

    let rhs_is_parenthesized_lassoc_subchain = is_lassoc_subchain(&operator, right);
    let mut should_inline_this_level = !should_break
        && !rhs_is_parenthesized_lassoc_subchain
        && should_inline_binary_rhs_expression(f, right, &operator);
    // An inherited inline chain must not override a break the source asked to preserve (or a comment).
    should_inline_this_level = should_inline_this_level || (f.is_in_inlined_binary_chain && !should_break);

    let old_inlined_chain_state = f.is_in_inlined_binary_chain;
    f.is_in_inlined_binary_chain = should_inline_this_level;

    let mut parts = match left {
        Expression::Binary(binary) => {
            let binaryish_operator = BinaryishOperator::Binary(&binary.operator);
            if should_flatten(&operator, &binaryish_operator) {
                // Emit placed leading comments for the intermediate Binary node
                // that won't go through wrap! due to flatten.
                let placed = f.take_placed_leading(left.span());
                f.enter_node(Node::Expression(left));
                f.enter_node(Node::Binary(binary));
                let mut result = print_binaryish_expression_parts(
                    f,
                    binary.lhs,
                    binaryish_operator,
                    binary.rhs,
                    is_inside_parenthesis,
                    true,
                );
                f.leave_node();
                f.leave_node();
                if let Some(doc) = placed {
                    result.insert(0, doc);
                }
                result
            } else {
                vec_in![f.arena; left.format(f)]
            }
        }
        Expression::Conditional(conditional @ Conditional { then: None, .. }) => {
            let binaryish_operator = BinaryishOperator::Elvis(conditional.question_mark.join(conditional.colon));
            if should_flatten(&operator, &binaryish_operator) {
                let placed = f.take_placed_leading(left.span());
                let mut result = print_binaryish_expression_parts(
                    f,
                    conditional.condition,
                    binaryish_operator,
                    conditional.r#else,
                    is_inside_parenthesis,
                    true,
                );
                if let Some(doc) = placed {
                    result.insert(0, doc);
                }
                result
            } else {
                vec_in![f.arena; left.format(f)]
            }
        }
        _ => vec_in![f.arena; left.format(f)],
    };

    // A comment after the closing parenthesis of an operand belongs to that operand, even when
    // the parentheses are dropped.
    if !std::ptr::eq(original_left, left)
        && let Some(trailing) = f.print_trailing_comments(original_left.span())
    {
        parts.push(trailing);
    }

    f.is_in_inlined_binary_chain = old_inlined_chain_state;

    // Only a non-nested operation can be grouped, and logical operands keep their existing chain layout.
    let groups_operands = !is_nested && !operator.is_logical();
    // A flattened left operand is printed as part of this chain, never through `Expression::format`.
    let is_left_flattened = matches!(left, Expression::Binary(binary) if should_flatten(&operator, &BinaryishOperator::Binary(&binary.operator)));
    let is_left_parenthesized = groups_operands && !is_left_flattened && binary_operand_needs_parens(f, left);
    let is_right_parenthesized = groups_operands && binary_operand_needs_parens(f, right);

    push_binaryish_operation(
        f,
        &mut parts,
        BinaryishOperation {
            left,
            operator,
            right,
            is_inside_parenthesis,
            is_nested,
            should_break,
            should_inline: should_inline_this_level,
            rhs_is_parenthesized_lassoc_subchain,
            is_left_parenthesized,
            is_right_parenthesized,
            right_prefix: None,
            right_parent: None,
        },
    );

    if is_original_right_parenthesized && let Some(trailing) = f.print_trailing_comments(original_right.span()) {
        parts.push(trailing);
    }

    parts
}

/// Whether a binary operand will be printed wrapped in parentheses, and therefore as a single unit
/// rather than as part of the surrounding chain.
///
/// This mirrors the node stack `Expression::format` builds before `need_parens` runs, so the answer
/// depends on the printed output rather than on whether the source had parentheses.
fn binary_operand_needs_parens<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    operand: &'arena Expression<'arena>,
) -> bool
where
    A: Arena,
{
    let Expression::Binary(binary) = operand else {
        return false;
    };

    f.enter_node(Node::Expression(operand));
    f.enter_node(Node::Binary(binary));
    let needs_parens = f.need_parens(Node::Binary(binary));
    f.leave_node();
    f.leave_node();

    needs_parens
}

fn print_null_coalesce_chain_parts<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    left: &'arena Expression<'arena>,
    operator: BinaryishOperator<'arena>,
    right: &'arena Expression<'arena>,
    is_inside_parenthesis: bool,
) -> Vec<'arena, Document<'arena, A>, A>
where
    A: Arena,
{
    let mut pending = vec_in![f.arena;
        NullCoalescePart::Expression(right, None),
        NullCoalescePart::Operator(operator),
        NullCoalescePart::Expression(left, None),
    ];
    let mut flattened = vec_in![f.arena];

    while let Some(part) = pending.pop() {
        match part {
            NullCoalescePart::Expression(expression, parent) => {
                let expression = unwrap_parenthesized(expression);
                if let Expression::Binary(binary) = expression
                    && binary.operator.is_null_coalesce()
                {
                    pending.push(NullCoalescePart::Expression(binary.rhs, None));
                    pending.push(NullCoalescePart::Operator(BinaryishOperator::Binary(&binary.operator)));
                    pending.push(NullCoalescePart::Expression(binary.lhs, Some(expression)));
                    if let Some(leading) = f.take_placed_leading(expression.span()) {
                        pending.push(NullCoalescePart::Leading(leading));
                    }
                } else {
                    flattened.push(NullCoalescePart::Expression(expression, parent));
                }
            }
            NullCoalescePart::Operator(operator) => flattened.push(NullCoalescePart::Operator(operator)),
            NullCoalescePart::Leading(leading) => flattened.push(NullCoalescePart::Leading(leading)),
        }
    }

    let mut flattened = flattened.into_iter();
    let mut first_prefix = vec_in![f.arena];
    let (first, first_parent) = loop {
        match flattened.next() {
            Some(NullCoalescePart::Expression(first, parent)) => break (first, parent),
            Some(NullCoalescePart::Leading(leading)) => first_prefix.push(leading),
            _ => unreachable!(),
        }
    };
    let mut operations = vec_in![f.arena];
    let mut current_left = first;

    while let Some(NullCoalescePart::Operator(operator)) = flattened.next() {
        let mut right_prefix = vec_in![f.arena];
        let (right, right_parent) = loop {
            match flattened.next() {
                Some(NullCoalescePart::Expression(right, parent)) => break (right, parent),
                Some(NullCoalescePart::Leading(leading)) => right_prefix.push(leading),
                _ => unreachable!(),
            }
        };
        let should_break = f.has_placed_trailing_line_comment(current_left.span())
            || f.has_placed_trailing_line_comment(right.span())
            || f.has_placed_leading_own_line_comment(right.span())
            || has_own_line_comment_in_left_chain(f, current_left)
            || (f.settings.preserve_breaking_binary_expression
                && misc::has_new_line_in_range(f.source_text, current_left.end_offset(), right.start_offset()));

        operations.push(BinaryishOperation {
            left: current_left,
            operator,
            right,
            is_inside_parenthesis,
            is_nested: true,
            should_break,
            should_inline: false,
            rhs_is_parenthesized_lassoc_subchain: false,
            is_left_parenthesized: false,
            is_right_parenthesized: false,
            right_prefix: if right_prefix.is_empty() { None } else { Some(Document::Array(right_prefix)) },
            right_parent,
        });
        current_left = right;
    }

    let old_inlined_chain_state = f.is_in_inlined_binary_chain;
    f.is_in_inlined_binary_chain = false;

    let mut parts = first_prefix;
    parts.push(format_in_parent(f, first, first_parent));
    for operation in operations {
        push_binaryish_operation(f, &mut parts, operation);
    }

    f.is_in_inlined_binary_chain = old_inlined_chain_state;

    parts
}

/// Formats an operand of a flattened chain with the binary it belongs to on the node stack.
fn format_in_parent<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    operand: &'arena Expression<'arena>,
    parent: Option<&'arena Expression<'arena>>,
) -> Document<'arena, A>
where
    A: Arena,
{
    let Some(parent @ Expression::Binary(binary)) = parent else {
        return operand.format(f);
    };

    f.enter_node(Node::Expression(parent));
    f.enter_node(Node::Binary(binary));
    let document = operand.format(f);
    f.leave_node();
    f.leave_node();

    document
}

fn push_binaryish_operation<'arena, A>(
    f: &mut FormatterState<'_, 'arena, A>,
    parts: &mut Vec<'arena, Document<'arena, A>, A>,
    operation: BinaryishOperation<'arena, A>,
) where
    A: Arena,
{
    if let Some(trailing) = f.take_placed_trailing(operation.left.span()) {
        parts.push(trailing);
    }

    let has_space_around = match operation.operator {
        BinaryishOperator::Binary(BinaryOperator::StringConcat(_)) => {
            f.settings.space_around_concatenation_binary_operator
        }
        _ => true,
    };

    let has_leading_comment_on_right = f.has_leading_own_line_comment(operation.right.span())
        || has_placed_leading_comment_in_leftmost(f, operation.right);
    let line_before_operator = f.settings.line_before_binary_operator && !has_leading_comment_on_right;
    let operator_has_leading_comments = f.has_comment(operation.operator.span(), CommentFlags::LEADING);
    let mut right_document = vec_in![f.arena];

    right_document.push(
        if let Some(group_id) = f.condition_group_id
            && line_before_operator
            && operation.operator.is_logical()
        {
            Document::IfBreak(IfBreak::new(f.arena, Document::Line(Line::hard()), Document::space()).with_id(group_id))
        } else if operator_has_leading_comments || (line_before_operator && !operation.should_inline) {
            Document::Line(if has_space_around { Line::default() } else { Line::soft() })
        } else {
            Document::String(if has_space_around { b" " } else { b"" })
        },
    );

    right_document.push(format_token(f, operation.operator.span(), operation.operator.as_bytes()));
    right_document.push(if operator_has_leading_comments || line_before_operator || operation.should_inline {
        Document::String(if has_space_around { b" " } else { b"" })
    } else {
        Document::Line(if has_space_around { Line::default() } else { Line::soft() })
    });

    let right = format_in_parent(f, operation.right, operation.right_parent);
    let right = if let Some(prefix) = operation.right_prefix {
        Document::Array(vec_in![f.arena; prefix, right])
    } else {
        right
    };

    right_document.push(if operation.should_inline && !operation.rhs_is_parenthesized_lassoc_subchain {
        Document::Group(Group::new(vec_in![f.arena; right]))
    } else {
        right
    });

    let parent = f.parent_node();
    let should_group = !operator_has_leading_comments
        && !operation.is_nested
        && (operation.should_break
            || (!(operation.is_inside_parenthesis && operation.operator.is_logical())
                && parent.kind() != NodeKind::Binary
                && (operation.is_left_parenthesized || operation.left.node_kind() != NodeKind::Binary)
                && (operation.is_right_parenthesized || operation.right.node_kind() != NodeKind::Binary)));

    if should_group {
        parts.push(Document::Group(Group::new(right_document).with_break_mode(if operation.should_break {
            BreakMode::Force
        } else {
            BreakMode::Auto
        })));
    } else {
        parts.extend(right_document);
        if operation.is_nested && operation.should_break {
            parts.push(Document::BreakParent);
        }
    }
}

pub(super) fn should_inline_binary_expression<A>(f: &FormatterState<'_, '_, A>, expression: &Expression) -> bool
where
    A: Arena,
{
    match unwrap_parenthesized(expression) {
        Expression::Binary(operation) => {
            if operation.lhs.is_binary() || operation.rhs.is_binary() {
                return false;
            }
            should_inline_binary_rhs_expression(f, operation.rhs, &BinaryishOperator::Binary(&operation.operator))
        }
        Expression::Conditional(conditional @ Conditional { then: None, .. }) => should_inline_binary_rhs_expression(
            f,
            conditional.condition,
            &BinaryishOperator::Elvis(conditional.question_mark.join(conditional.colon)),
        ),
        _ => false,
    }
}

fn is_lassoc_subchain(operator: &BinaryishOperator<'_>, right: &Expression<'_>) -> bool {
    matches!(
        right,
        Expression::Binary(binary)
            if should_flatten(operator, &BinaryishOperator::Binary(&binary.operator))
                && (operator.is_logical() || operator.is_comparison())
    )
}

fn should_flatten<'arena>(operator: &BinaryishOperator<'arena>, parent_op: &BinaryishOperator<'arena>) -> bool {
    if operator.is_elvis() && parent_op.is_elvis() {
        return true;
    }

    if operator.is_low_precedence() {
        return false;
    }

    let self_precedence = operator.precedence();
    let parent_precedence = parent_op.precedence();

    if self_precedence != parent_precedence {
        return false;
    }

    if let BinaryishOperator::Binary(operator) = operator
        && let BinaryishOperator::Binary(parent_op) = parent_op
    {
        if operator.is_concatenation() && parent_op.is_concatenation() {
            return true;
        }

        if operator.is_arithmetic() && parent_op.is_arithmetic() {
            if matches!((operator, parent_op), (BinaryOperator::Exponentiation(_), BinaryOperator::Exponentiation(_))) {
                return false;
            }
            if matches!(operator, BinaryOperator::Subtraction(_) | BinaryOperator::Division(_))
                || matches!(parent_op, BinaryOperator::Subtraction(_) | BinaryOperator::Division(_))
            {
                return false;
            }
        }
    }

    if operator.is_bitwise() && parent_op.is_bitwise() && (operator.is_bit_shift() || parent_op.is_bit_shift()) {
        return false;
    }

    if self_precedence.is_non_associative() {
        return false;
    }

    operator.is_same_as(parent_op)
}

pub(super) fn should_inline_binary_rhs_expression<A>(
    f: &FormatterState<'_, '_, A>,
    rhs: &Expression<'_>,
    operator: &BinaryishOperator<'_>,
) -> bool
where
    A: Arena,
{
    if f.is_in_inlined_binary_chain {
        return true;
    }

    let always_inline_operator = operator.is_null_coalesce() || operator.is_equality() || operator.is_comparison();

    match unwrap_parenthesized(rhs) {
        Expression::UnaryPrefix(unary) if unary.operator.is_cast() => {
            should_inline_binary_rhs_expression(f, unary.operand, operator)
        }
        Expression::Assignment(_) => true,
        Expression::Array(Array { elements, .. })
        | Expression::List(List { elements, .. })
        | Expression::LegacyArray(LegacyArray { elements, .. }) => {
            !elements.is_empty() && (always_inline_operator || operator.is_logical())
        }
        Expression::Match(_) => always_inline_operator || operator.is_elvis() || operator.is_concatenation(),
        Expression::Instantiation(_) | Expression::Closure(_) | Expression::Call(_) => {
            always_inline_operator || operator.is_elvis()
        }
        Expression::Binary(binary) => should_flatten(operator, &BinaryishOperator::Binary(&binary.operator)),
        Expression::Conditional(Conditional { then: None, .. }) => operator.is_elvis(),
        Expression::Throw(_) => operator.is_null_coalesce(),
        _ => false,
    }
}

fn has_placed_leading_comment_in_leftmost<A>(f: &FormatterState<'_, '_, A>, expr: &Expression) -> bool
where
    A: Arena,
{
    let expr = unwrap_parenthesized(expr);

    if f.has_placed_leading_own_line_comment(expr.span()) {
        return true;
    }

    match expr {
        Expression::Binary(binary) => has_placed_leading_comment_in_leftmost(f, binary.lhs),
        Expression::Conditional(Conditional { then: None, condition, .. }) => {
            has_placed_leading_comment_in_leftmost(f, condition)
        }
        _ => false,
    }
}

fn has_own_line_comment_in_left_chain<A>(f: &mut FormatterState<'_, '_, A>, expr: &Expression) -> bool
where
    A: Arena,
{
    if !f.placed_comments.has_placed_comments() {
        return false;
    }

    let expr = unwrap_parenthesized(expr);
    let (left, right) = match expr {
        Expression::Binary(binary) => (binary.lhs, binary.rhs),
        Expression::Conditional(Conditional { then: None, condition, r#else, .. }) => (*condition, *r#else),
        _ => return false,
    };

    let span = expr.span();
    if let Some(result) = f.left_chain_comments.get(&span) {
        return *result;
    }

    let result = f.has_placed_trailing_line_comment(unwrap_parenthesized(left).span())
        || f.has_placed_leading_own_line_comment(unwrap_parenthesized(right).span())
        || has_own_line_comment_in_left_chain(f, left);

    f.left_chain_comments.insert(span, result);

    result
}
