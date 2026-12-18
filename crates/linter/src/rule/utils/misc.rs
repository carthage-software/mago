use mago_database::file::File;
use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Access;
use mago_syntax::cst::Block;
use mago_syntax::cst::Construct;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Method;
use mago_syntax::cst::MethodBody;
use mago_syntax::cst::Node;
use mago_syntax::cst::NodeKind;
use mago_syntax::cst::Return;
use mago_syntax::cst::Statement;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Variable;
use mago_syntax::lexer::Lexer;
use mago_syntax::settings::LexerSettings;
use mago_syntax_core::input::Input;

#[must_use]
pub fn may_have_side_effects(expression: &Expression<'_>) -> bool {
    let effects = Node::Expression(expression).filter_map(|node| {
        let has_effect = match node {
            Node::Assignment(_)
            | Node::Call(_)
            | Node::Clone(_)
            | Node::Instantiation(_)
            | Node::Pipe(_)
            | Node::ShellExecuteString(_)
            | Node::Throw(_)
            | Node::UnaryPostfix(_)
            | Node::Yield(_) => true,
            Node::Construct(construct) => !matches!(construct, Construct::Isset(_) | Construct::Empty(_)),
            Node::UnaryPrefix(unary) => {
                matches!(unary.operator, UnaryPrefixOperator::PreIncrement(_) | UnaryPrefixOperator::PreDecrement(_))
            }
            _ => false,
        };

        has_effect.then_some(())
    });

    !effects.is_empty()
}

/// Returns the minimal span for a class-like node (just keyword + name).
///
/// For named classes/traits/enums/interfaces, this returns the span from the keyword to the name.
/// For anonymous classes, this returns just the `class` keyword span.
#[inline]
pub fn get_class_like_header_span(node: Node<'_, '_>) -> Span {
    match node {
        Node::Class(class) => class.class.span().join(class.name.span()),
        Node::Trait(r#trait) => r#trait.r#trait.span().join(r#trait.name.span()),
        Node::Enum(r#enum) => r#enum.r#enum.span().join(r#enum.name.span()),
        Node::Interface(interface) => interface.interface.span().join(interface.name.span()),
        Node::AnonymousClass(class) => class.class.span(),
        _ => node.span(),
    }
}

#[inline]
pub fn get_single_return_statement<'ast, 'arena>(block: &'ast Block<'arena>) -> Option<&'ast Return<'arena>> {
    let statements = block.statements.as_slice();

    if statements.len() != 1 {
        return None;
    }

    let Statement::Return(return_stmt) = &statements[0] else {
        return None;
    };

    Some(return_stmt)
}

pub fn is_method_setter_or_getter(method: &Method<'_>) -> bool {
    let MethodBody::Concrete(block) = &method.body else {
        return false;
    };

    let statements_len = block.statements.len();
    if statements_len > 2 {
        return false;
    }

    let Some(statement) = block.statements.first() else {
        return false;
    };

    match statement {
        Statement::Return(return_statement) if method.parameter_list.parameters.is_empty() => {
            let Some(expression) = &return_statement.value else {
                return false;
            };

            if !is_accessing_property_of_this(expression) {
                return false;
            }

            statements_len == 1
        }
        Statement::Expression(expression_statement) if method.parameter_list.parameters.len() == 1 => {
            let Expression::Assignment(assignment) = expression_statement.expression else {
                return false;
            };

            if !is_accessing_property_of_this(assignment.lhs) {
                return false;
            }

            match block.statements.last() {
                Some(statement) => match statement {
                    Statement::Return(return_statement) => {
                        let Some(expression) = &return_statement.value else {
                            return false;
                        };

                        is_variable_named(expression, b"$this")
                    }
                    _ => false,
                },
                None => true,
            }
        }
        _ => false,
    }
}

fn is_accessing_property_of_this(expression: &Expression<'_>) -> bool {
    let Expression::Access(access) = expression else {
        return false;
    };

    let Access::Property(property_access) = access else {
        return false;
    };

    is_variable_named(property_access.object, b"$this")
}

fn is_variable_named(expression: &Expression<'_>, name: &[u8]) -> bool {
    let Expression::Variable(variable) = expression else {
        return false;
    };

    let Variable::Direct(direct_variable) = variable else {
        return false;
    };

    direct_variable.name == name
}

pub const STATEMENT_LIST_TARGETS: &[NodeKind] = &[
    NodeKind::Program,
    NodeKind::Block,
    NodeKind::Namespace,
    NodeKind::DeclareColonDelimitedBody,
    NodeKind::SwitchExpressionCase,
    NodeKind::SwitchDefaultCase,
    NodeKind::ForeachColonDelimitedBody,
    NodeKind::WhileColonDelimitedBody,
    NodeKind::ForColonDelimitedBody,
    NodeKind::IfColonDelimitedBody,
    NodeKind::IfColonDelimitedBodyElseIfClause,
    NodeKind::IfColonDelimitedBodyElseClause,
];

pub fn statement_list_of<'ast, 'arena>(node: Node<'ast, 'arena>) -> Option<&'ast [Statement<'arena>]> {
    Some(match node {
        Node::Program(node) => node.statements.as_slice(),
        Node::Block(node) => node.statements.as_slice(),
        Node::Namespace(node) => node.statements().as_slice(),
        Node::DeclareColonDelimitedBody(node) => node.statements.as_slice(),
        Node::SwitchExpressionCase(node) => node.statements.as_slice(),
        Node::SwitchDefaultCase(node) => node.statements.as_slice(),
        Node::ForeachColonDelimitedBody(node) => node.statements.as_slice(),
        Node::WhileColonDelimitedBody(node) => node.statements.as_slice(),
        Node::ForColonDelimitedBody(node) => node.statements.as_slice(),
        Node::IfColonDelimitedBody(node) => node.statements.as_slice(),
        Node::IfColonDelimitedBodyElseIfClause(node) => node.statements.as_slice(),
        Node::IfColonDelimitedBodyElseClause(node) => node.statements.as_slice(),
        _ => return None,
    })
}

/// Counts the lines in `start..end` that hold at least one non-trivia token.
///
/// Blank lines and comment-only lines are skipped. Returns `None` if the range cannot be lexed.
pub fn count_code_lines(file: &File, start: u32, end: u32) -> Option<u32> {
    let source = &file.contents[start as usize..end as usize];
    let mut lexer = Lexer::scripting(Input::new(file.id, source), LexerSettings { enable_short_tags: false });
    let mut last_counted: Option<u32> = None;
    let mut count = 0;

    while let Some(token) = lexer.advance() {
        let token = token.ok()?;
        if token.kind.is_trivia() {
            continue;
        }

        let token_start = start + token.start.offset;
        let first = file.line_number(token_start);
        let last = file.line_number(token_start + (token.value.len() as u32).saturating_sub(1));
        let from = last_counted.map_or(first, |counted| first.max(counted + 1));

        count += (last + 1).saturating_sub(from);
        last_counted = Some(last);
    }

    Some(count)
}
