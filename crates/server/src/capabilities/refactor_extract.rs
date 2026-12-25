use foldhash::HashSet;
use mago_allocator::LocalArena;
use mago_database::file::FileId;
use mago_names::ResolvedNames;
use mago_names::resolver::NameResolver;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::*;

use crate::symbol_resolution::short_name;
use crate::{CodeActionItem, CodeActionKind, Range, Server, TextReplacement};

use super::refactor_edits::{
    any, checked_action, covers, depends_on_lines, find_child, fresh_name, host_file, is_blank, is_documented,
    is_selected, line_prefix, newline, parse,
};

pub(super) fn extract_local(server: &Server, file_id: FileId, start: u32, end: u32) -> Option<CodeActionItem> {
    let file = host_file(server, file_id, start, end)?;
    let source = std::str::from_utf8(&file.contents).ok()?;
    let arena = LocalArena::new();
    let program = parse(server, &arena, &file)?;
    let selected = Range::new(start, end);
    let target = find_target(Node::Program(program), None, selected)?;
    if is_documented(program, source, target.statement.start.offset) {
        return None;
    }
    let names = NameResolver::new(&arena).resolve(program);
    if depends_on_lines(program)
        || any(target.scope, &mut |node| scope_hazard(node, &names))
        || any(Node::Expression(target.expression), &mut expression_hazard)
    {
        return None;
    }
    let mut used = HashSet::default();
    any(target.scope, &mut |node| {
        if let Node::DirectVariable(variable) = node {
            used.insert(variable.name);
        }
        false
    });
    let name = fresh_name("$extracted", "", |name| used.contains(name));
    let insertion = target.statement.start.offset as usize;
    let prefix = line_prefix(source, insertion);
    let separator = if is_blank(prefix) { format!("{}{prefix}", newline(source)) } else { " ".to_owned() };
    let edits = vec![
        TextReplacement {
            range: Range::new(insertion as u32, insertion as u32),
            new_text: format!("{name} = {};{separator}", &source[start as usize..end as usize]),
        },
        TextReplacement { range: selected, new_text: name.clone() },
    ];
    checked_action(server, &file, format!("Extract to {name}"), CodeActionKind::RefactorExtract, edits)
}

struct Target<'ast, 'arena> {
    statement: Span,
    expression: &'ast Expression<'arena>,
    scope: Node<'ast, 'arena>,
}

fn find_target<'ast, 'arena>(
    node: Node<'ast, 'arena>,
    scope: Option<Node<'ast, 'arena>>,
    selected: Range,
) -> Option<Target<'ast, 'arena>> {
    if !covers(node, selected) {
        return None;
    }
    let scope = match node {
        Node::Function(function) => function.ampersand.is_none().then_some(node),
        Node::Method(method) => method.ampersand.is_none().then_some(node),
        Node::Closure(closure) => closure.ampersand.is_none().then_some(node),
        Node::ArrowFunction(_) | Node::Class(_) | Node::AnonymousClass(_) => None,
        _ => scope,
    };
    if let Node::Block(block) = node
        && let Some(scope) = scope
    {
        for statement in &block.statements {
            let expression = match statement {
                Statement::Return(statement) if statement.terminator.is_semicolon() => statement.value,
                Statement::Expression(statement) if statement.terminator.is_semicolon() => match statement.expression {
                    Expression::Assignment(assignment)
                        if assignment.operator.is_assign()
                            && matches!(assignment.lhs, Expression::Variable(Variable::Direct(_)))
                            && scalar(assignment.rhs) =>
                    {
                        Some(assignment.rhs)
                    }
                    _ => None,
                },
                _ => None,
            };
            if let Some(expression) = expression
                && is_selected(expression, selected)
            {
                return Some(Target { statement: statement.span(), expression, scope });
            }
        }
    }
    find_child(node, |child| find_target(child, scope, selected))
}

fn scalar(expression: &Expression<'_>) -> bool {
    match expression.unparenthesized() {
        Expression::Literal(_) => true,
        Expression::Binary(binary) => {
            binary.operator.is_comparison()
                || binary.operator.is_concatenation()
                || ((binary.operator.is_arithmetic() || binary.operator.is_bitwise())
                    && scalar(binary.lhs)
                    && scalar(binary.rhs))
        }
        Expression::UnaryPrefix(unary) => match unary.operator {
            UnaryPrefixOperator::Not(_) => true,
            UnaryPrefixOperator::Plus(_) | UnaryPrefixOperator::Negation(_) | UnaryPrefixOperator::BitwiseNot(_) => {
                scalar(unary.operand)
            }
            _ => is_scalar_cast(&unary.operator),
        },
        _ => false,
    }
}

fn scope_hazard(node: Node<'_, '_>, names: &ResolvedNames<'_>) -> bool {
    match node {
        Node::Variable(variable) => !matches!(variable, Variable::Direct(_)),
        Node::DirectVariable(variable) => variable.name == b"$GLOBALS",
        Node::MagicConstant(_) | Node::Yield(_) => true,
        Node::Try(statement) => statement.finally_clause.is_some(),
        Node::UnaryPrefix(unary) => matches!(unary.operator, UnaryPrefixOperator::Reference(_)),
        Node::Construct(construct) => matches!(
            construct,
            Construct::Eval(_)
                | Construct::Include(_)
                | Construct::IncludeOnce(_)
                | Construct::Require(_)
                | Construct::RequireOnce(_)
        ),
        Node::FunctionCall(call) => {
            let Expression::Identifier(identifier) = call.function.unparenthesized() else {
                return true;
            };
            let Some(resolved) = names.resolve(identifier) else { return true };
            let tail = short_name(resolved);
            [
                b"extract".as_slice(),
                b"get_defined_vars",
                b"compact",
                b"parse_str",
                b"mb_parse_str",
                b"assert",
                b"await",
                b"func_get_args",
                b"func_get_arg",
                b"func_num_args",
                b"debug_backtrace",
                b"debug_print_backtrace",
                b"call_user_func",
                b"call_user_func_array",
                b"forward_static_call",
                b"forward_static_call_array",
            ]
            .iter()
            .any(|name| tail.eq_ignore_ascii_case(name))
        }
        _ => false,
    }
}

fn expression_hazard(node: Node<'_, '_>) -> bool {
    match node {
        Node::MethodCall(call) => suspends(&call.method),
        Node::StaticMethodCall(call) => suspends(&call.method),
        Node::Conditional(_)
        | Node::Match(_)
        | Node::Yield(_)
        | Node::Throw(_)
        | Node::Construct(_)
        | Node::NullSafeMethodCall(_)
        | Node::NullSafePropertyAccess(_)
        | Node::Closure(_)
        | Node::ArrowFunction(_)
        | Node::AnonymousClass(_)
        | Node::Assignment(_)
        | Node::Pipe(_) => true,
        Node::Binary(binary) => {
            binary.operator.is_logical() || matches!(binary.operator, BinaryOperator::NullCoalesce(_))
        }
        Node::UnaryPrefix(unary) => matches!(unary.operator, UnaryPrefixOperator::Reference(_)),
        _ => false,
    }
}

fn suspends(selector: &ClassLikeMemberSelector<'_>) -> bool {
    let ClassLikeMemberSelector::Identifier(name) = selector else { return true };
    name.value.eq_ignore_ascii_case(b"await") || name.value.eq_ignore_ascii_case(b"suspend")
}

pub(super) const fn is_scalar_cast(operator: &UnaryPrefixOperator<'_>) -> bool {
    operator.is_cast()
        && !matches!(
            operator,
            UnaryPrefixOperator::ArrayCast(..)
                | UnaryPrefixOperator::ObjectCast(..)
                | UnaryPrefixOperator::UnsetCast(..)
                | UnaryPrefixOperator::VoidCast(..)
        )
}
