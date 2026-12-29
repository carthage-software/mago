use mago_allocator::Arena;
use mago_allocator::vec_in;
use mago_php_version::feature::Feature;
use mago_span::HasSpan;
use mago_syntax::cst::Access;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Call;
use mago_syntax::cst::Construct;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::FunctionPartialApplication;
use mago_syntax::cst::Identifier;
use mago_syntax::cst::Instantiation;
use mago_syntax::cst::Literal;
use mago_syntax::cst::Node;
use mago_syntax::cst::PartialApplication;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Yield;
use mago_syntax::token::Associativity;
use mago_syntax::token::GetPrecedence;
use mago_syntax::token::Precedence;

use crate::document::Document;
use crate::document::Group;
use crate::document::IfBreak;
use crate::document::IndentIfBreak;
use crate::document::Line;
use crate::internal::FormatterState;
use crate::internal::utils::unwrap_parenthesized;

impl<'arena, A> FormatterState<'_, 'arena, A>
where
    A: Arena,
{
    pub(crate) fn add_parens(
        &mut self,
        document: Document<'arena, A>,
        node: Node<'arena, 'arena>,
        has_leading_comments: bool,
    ) -> Document<'arena, A> {
        if has_leading_comments || self.should_indent(node) {
            let group_id = self.next_id();
            let condition_group_id = self
                .condition_group_id
                .filter(|_| matches!(node, Node::Binary(binary) if binary.operator.is_logical()));
            let line = if self.settings.space_within_grouping_parenthesis { Line::default() } else { Line::soft() };
            let wrap_line = || {
                if let Some(condition_group_id) = condition_group_id {
                    Document::IfBreak(
                        IfBreak::new(self.arena, Document::Line(Line::hard()), Document::Line(line))
                            .with_id(condition_group_id),
                    )
                } else {
                    Document::Line(line)
                }
            };

            Document::Group(
                Group::new(vec_in![self.arena;
                    Document::String(b"("),
                    Document::IndentIfBreak(IndentIfBreak::new(
                        condition_group_id.unwrap_or(group_id),
                        vec_in![self.arena;
                            wrap_line(),
                            document,
                        ]
                    )),
                    wrap_line(),
                    Document::String(b")"),
                ])
                .with_id(group_id),
            )
        } else {
            Document::Group(Group::new(vec_in![self.arena;
                Document::String(b"("),
                if self.settings.space_within_grouping_parenthesis { Document::space() } else { Document::empty() },
                document,
                if self.settings.space_within_grouping_parenthesis { Document::space() } else { Document::empty() },
                Document::String(b")"),
            ]))
        }
    }

    pub(crate) fn need_parens(&mut self, node: Node<'arena, 'arena>) -> bool {
        if matches!(node, Node::Program(_)) || node.is_statement() {
            return false;
        }

        // The parentheses are added around the `Expression` holding this node instead.
        if let Node::Expression(expression) = self.parent_node()
            && is_instanceof_rhs_needing_parens(self.grandparent_node(), expression)
        {
            return false;
        }

        if matches!(node, Node::Binary(_) | Node::Conditional(_))
            && matches!(self.parent_node(), Node::PropertyAccess(_) | Node::NullSafePropertyAccess(_))
        {
            return true;
        }

        match node {
            Node::Expression(_) => self.called_or_accessed_node_needs_parens(node),
            Node::Conditional(_) => self.conditional_needs_parens(node),
            Node::Binary(_) => self.binary_node_needs_parens(node),
            Node::UnaryPrefix(_) | Node::UnaryPostfix(_) => self.unary_node_needs_parens(node),
            Node::Assignment(_) => self.assignment_needs_parens(node),
            Node::Literal(_) => self.literal_needs_parens(node),
            Node::Pipe(_) => self.pipe_node_needs_parens(node),
            Node::ArrowFunction(_) => self.arrow_function_needs_parens(node),
            Node::Construct(_) => self.construct_needs_parens(node),
            Node::Yield(_) => self.yield_needs_parens(node),
            Node::Throw(_) => self.following_operator_precedence(node).is_some(),
            Node::Clone(_) => self.ends_with_number_before_concatenation(node),
            _ => false,
        }
    }

    pub(crate) fn should_indent(&self, node: Node<'arena, 'arena>) -> bool {
        if matches!(node, Node::Program(_)) || node.is_statement() {
            return false;
        }

        self.is_unary_or_binary_or_ternary(node)
    }

    fn literal_needs_parens(&self, node: Node<'arena, 'arena>) -> bool {
        let Node::Literal(Literal::Integer(_) | Literal::Float(_)) = node else {
            return false;
        };

        // Without spaces, parentheses keep the concatenation operator from becoming part of a numeric literal.
        if !self.settings.space_around_concatenation_binary_operator
            && let Some(Node::Binary(binary)) = self.nth_parent_kind(2)
            && let BinaryOperator::StringConcat(_) = binary.operator
        {
            return true;
        }

        false
    }

    fn conditional_needs_parens(&self, node: Node) -> bool {
        let Node::Conditional(conditional) = node else {
            return false;
        };

        let Some(parent_node) = self.nth_parent_kind(2) else {
            return false;
        };

        // Handle the most specific case first: a conditional nested inside another conditional.
        if let Node::Conditional(parent_conditional) = parent_node {
            let node_is_elvis = conditional.then.is_none();
            let parent_is_elvis = parent_conditional.then.is_none();

            if parent_is_elvis && node_is_elvis {
                // This is a nested elvis operator (`?:`). Since Elvis is left-associative,
                // parentheses are ONLY needed to override the default grouping, which happens
                // when a nested Elvis is on the RIGHT side of its parent.
                //
                // Example:
                //
                // `($a ?: $b) ?: $c` -> Left side, follows associativity, NO parens needed.
                // `$a ?: ($b ?: $c)` -> Right side, overrides associativity, YES parens needed.

                // To determine the position, we check if the current node (`conditional`)
                // is the same as the parent's `condition` node.
                let parent_condition = unwrap_parenthesized(parent_conditional.condition);
                if let Expression::Conditional(parent_cond_as_conditional) = parent_condition
                    && std::ptr::eq(conditional, parent_cond_as_conditional)
                {
                    // It's the left-hand side child, no parens needed.
                    return false;
                }

                // If it's not the left-hand side, it must be the right-hand side,
                // which requires parentheses to preserve the CST structure.
                return true;
            }

            // All other combinations of nested ternaries (e.g., `? :` inside `?:` or vice-versa)
            // require parentheses because PHP considers them ambiguous and throws a fatal error.
            return true;
        }

        self.is_unary_or_binary_or_ternary(parent_node)
            || matches!(
                parent_node,
                Node::Clone(_) | Node::ArrayAppend(_) | Node::VariadicArrayElement(_) | Node::UnaryPostfix(_)
            )
    }

    fn assignment_needs_parens(&self, node: Node<'arena, 'arena>) -> bool {
        if !matches!(node, Node::Assignment(_)) {
            return false;
        }

        let Some(parent_node) = self.nth_parent_kind(2) else {
            return false;
        };

        if !self.settings.parentheses_around_assignment_operand {
            // The enclosing expression already wraps the assignment when it is called or accessed.
            if matches!(self.great_grandparent_node(), Some(Node::Access(_) | Node::PartialApplication(_)))
                || matches!(parent_node, Node::ArrayAppend(_) | Node::Instantiation(_))
                || matches!(parent_node, Node::ArrayAccess(access) if node.end_offset() < access.left_bracket.start_offset())
            {
                return false;
            }

            return is_parenthesized_child(parent_node, node)
                || self
                    .following_operator_precedence(node)
                    .is_some_and(|precedence| precedence > Precedence::Assignment);
        }

        self.is_unary_or_binary_or_ternary(parent_node)
            || matches!(parent_node, Node::VariadicArrayElement(_) | Node::Clone(_))
    }

    fn pipe_node_needs_parens(&self, node: Node<'arena, 'arena>) -> bool {
        let Node::Pipe(_) = node else {
            return false;
        };

        match self.nth_parent_kind(2) {
            Some(Node::Binary(e)) => e.operator.precedence() >= Precedence::Pipe,
            Some(
                Node::UnaryPrefix(_)
                | Node::UnaryPostfix(_)
                | Node::VariadicArrayElement(_)
                | Node::ArrayAppend(_)
                | Node::Conditional(_)
                | Node::Clone(_)
                | Node::Pipe(_),
            ) => true,
            _ => false,
        }
    }

    /// Arrow functions on the RHS of a pipe operator must be parenthesized in PHP 8.5+.
    ///
    /// Example:
    /// - `$x |> fn($y) => $y + 1` is invalid - needs `$x |> (fn($y) => $y + 1)`
    fn arrow_function_needs_parens(&self, node: Node<'arena, 'arena>) -> bool {
        let Node::ArrowFunction(_) = node else {
            return false;
        };

        matches!(self.nth_parent_kind(2), Some(Node::Pipe(_))) || self.following_operator_precedence(node).is_some()
    }

    /// Unbounded constructs greedily consume everything to their right, so parentheses
    /// are required when they appear as operands in binary, ternary, or pipe expressions.
    ///
    /// Example:
    /// - `(include 'f.php') + $x` without parens becomes `include ('f.php' + $x)`
    fn construct_needs_parens(&self, node: Node<'arena, 'arena>) -> bool {
        let Node::Construct(construct) = node else {
            return false;
        };

        if construct.has_bounds() {
            return false;
        }

        matches!(self.nth_parent_kind(2), Some(Node::Binary(_) | Node::Conditional(_) | Node::Pipe(_)))
            || self.following_operator_precedence(node).is_some()
    }

    fn yield_needs_parens(&self, node: Node<'arena, 'arena>) -> bool {
        let Node::Yield(r#yield) = node else {
            return false;
        };

        let Some(precedence) = self.following_operator_precedence(node) else {
            return false;
        };

        match r#yield {
            Yield::Value(value) if value.value.is_none() => precedence == Precedence::AddSub,
            Yield::From(_) => precedence > Precedence::YieldFrom,
            _ => precedence > Precedence::Yield,
        }
    }

    /// The precedence of the operator printed right after `node`, if any.
    ///
    /// This looks through the expressions that end with `node`, as `-$a` ends with `$a`, and gives up
    /// when one of them binds looser than the operator, since that one gets the parentheses instead.
    fn following_operator_precedence(&self, node: Node<'arena, 'arena>) -> Option<Precedence> {
        let end = node.end_offset();
        let mut loosest = Precedence::Highest;
        for parent in self.stack.iter().rev().skip(2) {
            let (operator_start, precedence) = match parent {
                Node::Binary(binary) => (binary.operator.start_offset(), binary.operator.precedence()),
                Node::Pipe(pipe) => (pipe.operator.start_offset(), Precedence::Pipe),
                Node::Conditional(conditional) if conditional.question_mark.start_offset() > end => {
                    (conditional.question_mark.start_offset(), Precedence::ElvisOrConditional)
                }
                Node::Conditional(conditional) if conditional.colon.start_offset() > end => return None,
                Node::Conditional(_) => (0, Precedence::ElvisOrConditional),
                Node::Assignment(assignment) if assignment.operator.start_offset() > end => return None,
                Node::YieldPair(pair) if pair.arrow.start_offset() > end => return None,
                Node::UnaryPrefix(unary) if is_silenced_include(unary) => return None,
                Node::UnaryPrefix(unary) => (0, unary.operator.precedence()),
                Node::Clone(_) => (0, Precedence::Clone),
                Node::Assignment(_) => (0, Precedence::Assignment),
                Node::Yield(_) | Node::YieldValue(_) | Node::YieldPair(_) => (0, Precedence::Yield),
                Node::YieldFrom(_) => (0, Precedence::YieldFrom),
                Node::PrintConstruct(_) => (0, Precedence::Print),
                Node::ArrowFunction(_)
                | Node::Throw(_)
                | Node::IncludeConstruct(_)
                | Node::IncludeOnceConstruct(_)
                | Node::RequireConstruct(_)
                | Node::RequireOnceConstruct(_) => (0, Precedence::Lowest),
                Node::Expression(_) | Node::Construct(_) => continue,
                _ => return None,
            };

            if operator_start > end {
                return (precedence <= loosest).then_some(precedence);
            }

            loosest = loosest.min(precedence);
        }

        None
    }

    fn binary_node_needs_parens(&self, node: Node<'arena, 'arena>) -> bool {
        let Node::Binary(binary) = node else {
            return false;
        };

        let operator = &binary.operator;
        let precedence = operator.precedence();
        match self.nth_parent_kind(2) {
            Some(Node::Clone(_) | Node::ArrayAppend(_) | Node::VariadicArrayElement(_) | Node::UnaryPostfix(_)) => true,
            Some(Node::UnaryPrefix(u)) => precedence < u.operator.precedence(),
            // Without spaces, `$a.1 instanceof B` would read `.1` as a float.
            Some(Node::Binary(e))
                if !self.settings.space_around_concatenation_binary_operator
                    && matches!(e.operator, BinaryOperator::StringConcat(_))
                    && e.operator.start_offset() < binary.start_offset()
                    && matches!(
                        unwrap_parenthesized(binary.lhs),
                        Expression::Literal(Literal::Integer(_) | Literal::Float(_))
                    ) =>
            {
                true
            }
            Some(Node::Binary(e)) => {
                self.binary_child_needs_parens(node, operator, &e.operator)
                    || self.logical_grouping_should_be_preserved(node, operator, e)
            }
            Some(Node::Pipe(_)) => precedence < Precedence::Pipe,
            Some(Node::PrintConstruct(_)) => precedence < Precedence::Print,
            Some(Node::YieldValue(_) | Node::YieldPair(_)) => precedence < Precedence::Yield,
            Some(Node::YieldFrom(_)) => precedence < Precedence::YieldFrom,
            Some(Node::ArrowFunction(_)) => false,
            Some(Node::Conditional(_)) => precedence < Precedence::ElvisOrConditional,
            Some(Node::ArrayAccess(access)) => {
                // we add parentheses if the parent is an array access and the child is a binaryish node
                //
                // Example:
                //
                // ```php
                // ($foo ?? $bar)[$baz];
                // ```
                //
                // requires parentheses, if we remove them, the code will be interpreted as:
                //
                // ```php
                // $foo ?? ($bar[$baz]);
                // ```
                access.left_bracket.start > node.span().start
            }
            Some(Node::Assignment(_)) => precedence < Precedence::Assignment,
            Some(Node::PropertyAccess(_) | Node::NullSafePropertyAccess(_)) => true,
            _ => matches!(self.nth_parent_kind(3), Some(Node::Access(_))),
        }
    }

    /// Returns `true` if the author-written parentheses around this logical binary child
    /// should be preserved even though PHP's operator precedence makes them redundant.
    fn logical_grouping_should_be_preserved(
        &self,
        node: Node<'arena, 'arena>,
        operator: &BinaryOperator<'arena>,
        parent: &'arena Binary<'arena>,
    ) -> bool {
        if !self.settings.preserve_redundant_logical_binary_expression_parentheses {
            return false;
        }

        if !operator.is_logical() || !parent.operator.is_logical() {
            return false;
        }

        let Node::Binary(target) = node else {
            return false;
        };

        let child_is_lhs = target.operator.start_position() < parent.operator.start_position();
        let parent_side = if child_is_lhs { parent.lhs } else { parent.rhs };

        binary_has_explicit_wrapping_parens(target, parent_side)
    }

    fn binary_child_needs_parens(
        &self,
        node: Node<'arena, 'arena>,
        operator: &BinaryOperator<'arena>,
        parent_operator: &BinaryOperator<'arena>,
    ) -> bool {
        let precedence = operator.precedence();
        let parent_precedence = parent_operator.precedence();

        if parent_precedence == precedence {
            if parent_precedence.is_non_associative() {
                return true;
            }

            if parent_precedence.is_right_associative() && node.end_position() < parent_operator.start_position() {
                return true;
            }

            if parent_precedence.is_left_associative() && node.start_position() > parent_operator.end_position() {
                return true;
            }
        }

        if precedence < parent_precedence {
            return true;
        }

        self.binary_style_grouping_needs_parens(operator, parent_operator)
    }

    fn binary_style_grouping_needs_parens(
        &self,
        operator: &BinaryOperator<'arena>,
        parent_operator: &BinaryOperator<'arena>,
    ) -> bool {
        self.arithmetic_style_grouping_needs_parens(operator, parent_operator)
            || self.bitwise_style_grouping_needs_parens(operator, parent_operator)
    }

    fn arithmetic_style_grouping_needs_parens(
        &self,
        operator: &BinaryOperator<'arena>,
        parent_operator: &BinaryOperator<'arena>,
    ) -> bool {
        let parent_omits_redundant_arithmetic_parentheses =
            self.settings.omit_redundant_arithmetic_binary_expression_parentheses
                && (parent_operator.is_comparison() || parent_operator.is_null_coalesce());

        if operator.is_arithmetic() && !parent_operator.is_arithmetic() {
            return !parent_omits_redundant_arithmetic_parentheses;
        }

        operator.is_arithmetic()
            && parent_operator.is_arithmetic()
            && (operator.is_multiplicative() || parent_operator.is_multiplicative())
    }

    fn bitwise_style_grouping_needs_parens(
        &self,
        operator: &BinaryOperator<'arena>,
        parent_operator: &BinaryOperator<'arena>,
    ) -> bool {
        if self.settings.omit_redundant_bitwise_binary_expression_parentheses {
            // Without spaces, `1 << 2.'x'` would read `2.` as a float.
            return operator.is_bit_shift()
                && matches!(parent_operator, BinaryOperator::StringConcat(_))
                && !self.settings.space_around_concatenation_binary_operator;
        }

        (operator.is_bit_shift() && !parent_operator.is_bit_shift())
            || (operator.is_bitwise() && parent_operator.is_bitwise() && !parent_operator.is_same_as(operator))
    }

    fn unary_node_needs_parens(&self, node: Node<'arena, 'arena>) -> bool {
        if let Node::UnaryPrefix(unary) = node
            && is_silenced_include(unary)
            && self.following_operator_precedence(node).is_some()
        {
            return true;
        }

        // Without a space, `-(-$a)` would read as the pre-decrement `--$a`.
        if let Node::UnaryPrefix(unary) = node
            && !self.settings.space_after_additive_unary_prefix_operator
            && let Some(Node::UnaryPrefix(parent)) = self.stack.iter().rev().skip(1).find(|parent| match parent {
                Node::Expression(_) => false,
                // `**` binds tighter than a sign, so `-(--$a ** 2)` also prints the two signs together.
                Node::Binary(binary) => {
                    !matches!(binary.operator, BinaryOperator::Exponentiation(_))
                        || unary.operand.start_position() > binary.operator.start_position()
                }
                _ => true,
            })
            && matches!(
                (&parent.operator, &unary.operator),
                (
                    UnaryPrefixOperator::Negation(_),
                    UnaryPrefixOperator::Negation(_) | UnaryPrefixOperator::PreDecrement(_)
                ) | (UnaryPrefixOperator::Plus(_), UnaryPrefixOperator::Plus(_) | UnaryPrefixOperator::PreIncrement(_))
            )
        {
            return true;
        }

        if self.ends_with_number_before_concatenation(node) {
            return true;
        }

        let current_precedence = match node {
            Node::UnaryPrefix(u) => u.operator.precedence(),
            Node::UnaryPostfix(u) => u.operator.precedence(),
            _ => return false,
        };

        let Some(parent) = self.nth_parent_kind(2) else {
            return false;
        };

        if matches!(parent, Node::VariadicArrayElement(_)) {
            return true;
        }

        let (parent_precedence, parent_associativity, parent_op_start) = match parent {
            Node::Binary(bin) => {
                let precedence = bin.operator.precedence();
                let Some(associativity) = precedence.associativity() else {
                    return false;
                };

                (precedence, associativity, bin.operator.start_position())
            }
            Node::Conditional(cond) => {
                (Precedence::ElvisOrConditional, Associativity::Left, cond.question_mark.start_position())
            }
            Node::Pipe(pipe) => (Precedence::Pipe, Associativity::Left, pipe.operator.start_position()),
            _ => {
                return self
                    .following_operator_precedence(node)
                    .is_some_and(|precedence| precedence > current_precedence);
            }
        };

        if current_precedence < parent_precedence {
            return true;
        }

        if current_precedence == parent_precedence {
            let is_lhs = node.end_position() < parent_op_start;

            match parent_associativity {
                Associativity::Left => !is_lhs,
                Associativity::Right => is_lhs,
                Associativity::NonAssociative => true,
            }
        } else {
            false
        }
    }

    /// Whether the printed `node` is directly followed by a `.` operator, including inside a flattened chain.
    /// Without spaces, `-1.'x'` and `clone 1.'x'` would read `1.` as a float.
    fn ends_with_number_before_concatenation(&self, node: Node<'arena, 'arena>) -> bool {
        if self.settings.space_around_concatenation_binary_operator {
            return false;
        }

        let mut operand = match node {
            Node::UnaryPrefix(unary) => unary.operand,
            Node::Clone(clone) => clone.object,
            _ => return false,
        };

        loop {
            operand = match operand {
                Expression::UnaryPrefix(unary) => unary.operand,
                Expression::Clone(clone) => clone.object,
                Expression::Parenthesized(parenthesized) => parenthesized.expression,
                Expression::Literal(Literal::Integer(_) | Literal::Float(_)) => {
                    return self.is_followed_by_concatenation(node);
                }
                _ => return false,
            };
        }
    }

    fn is_followed_by_concatenation(&self, node: Node<'arena, 'arena>) -> bool {
        let mut is_right_of_concatenation = false;
        for parent in self.stack.iter().rev().skip(2) {
            match parent {
                Node::Binary(binary) => {
                    let is_concatenation = matches!(binary.operator, BinaryOperator::StringConcat(_));
                    if binary.operator.start_offset() >= node.end_offset() {
                        return is_concatenation;
                    }

                    if !is_concatenation || is_right_of_concatenation {
                        return false;
                    }

                    is_right_of_concatenation = true;
                }
                Node::Expression(_) => {}
                _ => return false,
            }
        }

        false
    }

    fn called_or_accessed_node_needs_parens(&self, node: Node<'arena, 'arena>) -> bool {
        let Node::Expression(expression) = node else {
            return false;
        };

        if is_instanceof_rhs_needing_parens(Some(self.parent_node()), expression) {
            return true;
        }

        if matches!(expression, Expression::ConstantAccess(_))
            && matches!(
                self.parent_node(),
                Node::Call(Call::StaticMethod(_))
                    | Node::StaticMethodCall(_)
                    | Node::StaticMethodPartialApplication(_)
                    | Node::StaticPropertyAccess(_)
                    | Node::ClassConstantAccess(_)
            )
        {
            return true;
        }

        if let Some(Node::PartialApplication(partial_application)) = self.grandparent_node() {
            if let PartialApplication::Function(_) = partial_application {
                return self.function_callee_expression_need_parenthesis(expression);
            }

            return self.callee_expression_need_parenthesis(expression, false);
        }

        if let Node::Call(call) = self.parent_node() {
            if let Call::Function(_) = call {
                return self.function_callee_expression_need_parenthesis(expression);
            }

            return self.callee_expression_need_parenthesis(expression, false);
        }

        if let Node::Instantiation(_) = self.parent_node() {
            return self.callee_expression_need_parenthesis(expression, true);
        }

        if let Node::ArrayAccess(access) = self.parent_node() {
            return !matches!(expression, Expression::Binary(_))
                && expression.end_offset() < access.left_bracket.start_offset()
                && self.callee_expression_need_parenthesis(expression, false);
        }

        if let Node::ArrayAppend(_) = self.parent_node() {
            return !matches!(expression, Expression::Binary(_) | Expression::Conditional(_) | Expression::Pipe(_))
                && self.callee_expression_need_parenthesis(expression, false);
        }

        if let Some(Node::Access(access)) = self.grandparent_node() {
            if matches!(expression, Expression::Binary(_) | Expression::Conditional(_)) {
                // Binary expressions are handled by `binary_node_needs_parens` which
                // already checks for Access context. Only Conditional/elvis
                // needs parens added here since no equivalent check exists for it.
                return matches!(expression, Expression::Conditional(_));
            }

            let offset = match access {
                Access::Property(property_access) => property_access.arrow.start_offset(),
                Access::NullSafeProperty(null_safe_property_access) => {
                    null_safe_property_access.question_mark_arrow.start_offset()
                }
                Access::StaticProperty(static_property_access) => static_property_access.double_colon.start_offset(),
                Access::ClassConstant(class_constant_access) => class_constant_access.double_colon.start_offset(),
            };

            return expression.end_offset() < offset && self.callee_expression_need_parenthesis(expression, false);
        }

        false
    }

    pub(crate) fn callee_expression_need_parenthesis(
        &self,
        expression: &'arena Expression<'arena>,
        instantiation: bool,
    ) -> bool {
        if !instantiation && let Expression::Instantiation(i) = expression {
            return self.instantiation_needs_parens(i);
        }

        if instantiation {
            let mut expression = expression;
            loop {
                expression = match unwrap_parenthesized(expression) {
                    Expression::ArrayAccess(access) => access.array,
                    Expression::Access(Access::Property(access)) => access.object,
                    Expression::Access(Access::NullSafeProperty(access)) => access.object,
                    Expression::Access(Access::StaticProperty(access)) => access.class,
                    Expression::Variable(_)
                    | Expression::Identifier(_)
                    | Expression::Static(_)
                    | Expression::Self_(_)
                    | Expression::Parent(_) => return false,
                    _ => return true,
                };
            }
        }

        if is_clone_call(expression) {
            return true;
        }

        !matches!(
            expression,
            Expression::Literal(Literal::String(_) | Literal::True(_) | Literal::False(_) | Literal::Null(_))
                | Expression::Array(_)
                | Expression::LegacyArray(_)
                | Expression::ArrayAccess(_)
                | Expression::ArrayAppend(_)
                | Expression::Variable(_)
                | Expression::Identifier(_)
                | Expression::ConstantAccess(_)
                | Expression::Call(_)
                | Expression::Access(_)
                | Expression::PartialApplication(_)
                | Expression::Static(_)
                | Expression::Self_(_)
                | Expression::Parent(_)
        )
    }

    fn function_callee_expression_need_parenthesis(&self, expression: &'arena Expression<'arena>) -> bool {
        if let Expression::Instantiation(instantiation) = expression {
            return self.instantiation_needs_parens(instantiation);
        }

        if is_clone_call(expression) {
            return true;
        }

        !matches!(
            expression,
            Expression::Literal(Literal::String(_))
                | Expression::Array(_)
                | Expression::LegacyArray(_)
                | Expression::ArrayAccess(_)
                | Expression::Variable(_)
                | Expression::Identifier(_)
                | Expression::Call(_)
                | Expression::PartialApplication(_)
                | Expression::Static(_)
                | Expression::Self_(_)
                | Expression::Parent(_)
        )
    }

    pub(crate) fn instantiation_needs_parens(&self, _i: &'arena Instantiation<'arena>) -> bool {
        if !self.php_version.is_supported(Feature::NewWithoutParentheses) {
            return true;
        }

        self.settings.parentheses_around_new_in_member_access
    }

    const fn is_unary_or_binary_or_ternary(&self, node: Node<'arena, 'arena>) -> bool {
        matches!(
            node,
            Node::UnaryPrefix(_) | Node::UnaryPostfix(_) | Node::Binary(_) | Node::Conditional(_) | Node::Pipe(_)
        )
    }
}

/// Whether `unary` is `@include`, `@require` or one of their `_once` forms, which takes the parentheses
/// in place of the construct, as in `(@include $file) ?: []`.
fn is_silenced_include(unary: &UnaryPrefix<'_>) -> bool {
    unary.operator.is_error_control()
        && matches!(
            unary.operand,
            Expression::Construct(
                Construct::Include(_) | Construct::IncludeOnce(_) | Construct::Require(_) | Construct::RequireOnce(_)
            )
        )
}

fn is_clone_call(expression: &Expression<'_>) -> bool {
    let (Expression::Call(Call::Function(FunctionCall { function, .. }))
    | Expression::PartialApplication(PartialApplication::Function(FunctionPartialApplication { function, .. }))) =
        expression
    else {
        return false;
    };

    matches!(function, Expression::Identifier(Identifier::Local(name)) if name.value.eq_ignore_ascii_case(b"clone"))
}

fn is_parenthesized_child(parent: Node<'_, '_>, node: Node<'_, '_>) -> bool {
    let mut parenthesized = false;
    parent.visit_children(|child| {
        parenthesized |= matches!(child, Node::Expression(Expression::Parenthesized(wrapper))
            if wrapper.span().has_offset(node.start_offset()));
    });

    parenthesized
}

fn binary_has_explicit_wrapping_parens<'arena>(
    target: &'arena Binary<'arena>,
    expr: &'arena Expression<'arena>,
) -> bool {
    match expr {
        Expression::Parenthesized(parenthesized) => {
            let inner = unwrap_parenthesized(parenthesized.expression);
            match inner {
                Expression::Binary(binary) if std::ptr::eq::<Binary<'_>>(binary, target) => true,
                Expression::Binary(binary) => {
                    binary_has_explicit_wrapping_parens(target, binary.lhs)
                        || binary_has_explicit_wrapping_parens(target, binary.rhs)
                }
                _ => false,
            }
        }
        Expression::Binary(binary) if std::ptr::eq::<Binary<'_>>(binary, target) => false,
        Expression::Binary(binary) => {
            binary_has_explicit_wrapping_parens(target, binary.lhs)
                || binary_has_explicit_wrapping_parens(target, binary.rhs)
        }
        _ => false,
    }
}

/// Returns `true` if `expression` is the right-hand side of the `instanceof` expression `parent` and must be
/// wrapped in parentheses.
///
/// PHP only accepts a class name, `static`, or a variable-like expression after `instanceof`; anything else needs
/// parentheses, whatever its precedence:
///
/// - `$x instanceof (string) $y` is a parse error, unlike `$x instanceof ((string) $y)`.
/// - `$x instanceof FOO` refers to the class `FOO`, while `$x instanceof (FOO)` uses the value of the constant `FOO`.
fn is_instanceof_rhs_needing_parens<'arena>(
    parent: Option<Node<'arena, 'arena>>,
    expression: &'arena Expression<'arena>,
) -> bool {
    let Some(Node::Binary(binary)) = parent else {
        return false;
    };

    matches!(binary.operator, BinaryOperator::Instanceof(_))
        && expression.start_offset() > binary.operator.start_offset()
        && !is_class_name_reference(expression)
}

/// Whether `expression` can follow `instanceof` without parentheses (`class_name_reference` in PHP's grammar).
fn is_class_name_reference(expression: &Expression<'_>) -> bool {
    matches!(
        expression,
        Expression::Identifier(_) | Expression::Static(_) | Expression::Self_(_) | Expression::Parent(_)
    ) || is_new_variable(expression)
}

/// Whether `expression` is a variable, or an array, property or static property access on one
/// (`new_variable` in PHP's grammar).
fn is_new_variable(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::Variable(_) => true,
        Expression::ArrayAccess(access) => is_new_variable(access.array),
        Expression::Access(Access::Property(access)) => is_new_variable(access.object),
        Expression::Access(Access::NullSafeProperty(access)) => is_new_variable(access.object),
        Expression::Access(Access::StaticProperty(access)) => {
            matches!(
                access.class,
                Expression::Identifier(_) | Expression::Static(_) | Expression::Self_(_) | Expression::Parent(_)
            ) || is_new_variable(access.class)
        }
        _ => false,
    }
}
