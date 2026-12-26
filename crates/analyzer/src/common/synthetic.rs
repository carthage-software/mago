use mago_allocator::Arena;
use mago_allocator::vec_in;

use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax::cst::Argument;
use mago_syntax::cst::ArgumentList;
use mago_syntax::cst::Binary;
use mago_syntax::cst::BinaryOperator;
use mago_syntax::cst::Call;
use mago_syntax::cst::DirectVariable;
use mago_syntax::cst::Expression;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::Literal;
use mago_syntax::cst::LiteralString;
use mago_syntax::cst::LiteralStringKind;
use mago_syntax::cst::MethodCall;
use mago_syntax::cst::NamedArgument;
use mago_syntax::cst::PartialApplication;
use mago_syntax::cst::PartialArgument;
use mago_syntax::cst::PartialArgumentList;
use mago_syntax::cst::PositionalArgument;
use mago_syntax::cst::StaticMethodCall;
use mago_syntax::cst::UnaryPrefix;
use mago_syntax::cst::UnaryPrefixOperator;
use mago_syntax::cst::Variable;
use mago_syntax::cst::sequence::TokenSeparatedSequence;

pub fn new_synthetic_call<'arena, A>(arena: &'arena A, f: &str, expression: Expression<'arena>) -> Expression<'arena>
where
    A: Arena,
{
    Expression::Call(Call::Function(FunctionCall {
        function: arena.alloc(Expression::Literal(Literal::String(LiteralString {
            kind: LiteralStringKind::SingleQuoted,
            span: Span::zero(),
            raw: arena.alloc_slice_copy(format!("'{f}'").as_bytes()),
            value: Some(arena.alloc_slice_copy(f.as_bytes())),
        }))),
        argument_list: ArgumentList {
            left_parenthesis: Span::zero(),
            arguments: TokenSeparatedSequence::new(
                vec_in![arena; Argument::Positional(PositionalArgument { ellipsis: None, value: arena.alloc(expression) })],
                vec_in![arena],
            ),
            right_parenthesis: Span::zero(),
        },
    }))
}

/// Turns `$input |> f(?, 1)` into the call it stands for, `f($input, 1)`.
///
/// Returns `None` if the input alone does not complete the partial application.
pub fn new_synthetic_piped_call<'arena, A>(
    arena: &'arena A,
    input: &'arena Expression<'arena>,
    partial: &PartialApplication<'arena>,
) -> Option<Call<'arena>>
where
    A: Arena,
{
    let argument_list = new_synthetic_piped_argument_list(arena, input, partial.get_argument_list())?;

    Some(match partial {
        PartialApplication::Function(partial) => {
            Call::Function(FunctionCall { function: partial.function, argument_list })
        }
        PartialApplication::Method(partial) => Call::Method(MethodCall {
            object: partial.object,
            arrow: partial.arrow,
            method: partial.method.clone(),
            argument_list,
        }),
        PartialApplication::StaticMethod(partial) => Call::StaticMethod(StaticMethodCall {
            class: partial.class,
            double_colon: partial.double_colon,
            method: partial.method.clone(),
            argument_list,
        }),
    })
}

fn new_synthetic_piped_argument_list<'arena, A>(
    arena: &'arena A,
    input: &'arena Expression<'arena>,
    partial: &PartialArgumentList<'arena>,
) -> Option<ArgumentList<'arena>>
where
    A: Arena,
{
    if partial.is_first_class_callable() {
        return None;
    }

    let mut has_input = false;
    let mut arguments = vec_in![arena];
    for argument in &partial.arguments {
        arguments.push(match argument {
            PartialArgument::Positional(argument) => Argument::Positional(argument.clone()),
            PartialArgument::Named(argument) => Argument::Named(argument.clone()),
            PartialArgument::VariadicPlaceholder(_) if has_input => continue,
            PartialArgument::VariadicPlaceholder(_)
                if arguments
                    .iter()
                    .all(|argument: &Argument<'_>| argument.is_positional() && !argument.is_unpacked()) =>
            {
                has_input = true;
                Argument::Positional(PositionalArgument { ellipsis: None, value: input })
            }
            PartialArgument::VariadicPlaceholder(_) => return None,
            PartialArgument::Placeholder(_) | PartialArgument::NamedPlaceholder(_) if has_input => return None,
            PartialArgument::Placeholder(_) => {
                has_input = true;
                Argument::Positional(PositionalArgument { ellipsis: None, value: input })
            }
            PartialArgument::NamedPlaceholder(placeholder) => {
                has_input = true;
                Argument::Named(NamedArgument { name: placeholder.name, colon: placeholder.colon, value: input })
            }
        });
    }

    has_input.then(|| ArgumentList {
        left_parenthesis: partial.left_parenthesis,
        arguments: TokenSeparatedSequence::new(arguments, vec_in![arena]),
        right_parenthesis: partial.right_parenthesis,
    })
}

pub fn new_synthetic_disjunctive_equality<'ast, 'arena, A>(
    arena: &'arena A,
    subject: &'ast Expression<'arena>,
    left: &'ast Expression<'arena>,
    right: Vec<&'ast Expression<'arena>>,
) -> Expression<'arena>
where
    A: Arena,
{
    let mut expr = new_synthetic_equals(arena, subject, left);
    for r in right {
        expr = new_synthetic_or(arena, &expr, &new_synthetic_equals(arena, subject, r));
    }

    expr
}

pub fn new_synthetic_disjunctive_identity<'ast, 'arena, A>(
    arena: &'arena A,
    subject: &'ast Expression<'arena>,
    left: &'ast Expression<'arena>,
    right: Vec<&'ast Expression<'arena>>,
) -> Expression<'arena>
where
    A: Arena,
{
    let mut expr = match subject {
        Expression::Literal(Literal::False(_)) => new_synthetic_negation(arena, left),
        Expression::Literal(Literal::True(_)) => left.clone(),
        _ => new_synthetic_identical(arena, subject, left),
    };

    for r in right {
        expr = new_synthetic_or(arena, &expr, &new_synthetic_identical(arena, subject, r));
    }

    expr
}

pub fn new_synthetic_negation<'arena, A>(arena: &'arena A, expression: &Expression<'arena>) -> Expression<'arena>
where
    A: Arena,
{
    if let Expression::Binary(Binary { lhs, operator: BinaryOperator::And(_), rhs }) = expression {
        return new_synthetic_or(arena, &new_synthetic_negation(arena, lhs), &new_synthetic_negation(arena, rhs));
    }

    Expression::UnaryPrefix(UnaryPrefix {
        operator: UnaryPrefixOperator::Not(expression.span()),
        operand: arena.alloc(expression.clone()),
    })
}

pub fn new_synthetic_variable<'arena, A>(arena: &'arena A, name: &[u8], span: Span) -> Expression<'arena>
where
    A: Arena,
{
    Expression::Variable(Variable::Direct(DirectVariable { span, name: arena.alloc_slice_copy(name) }))
}

pub fn new_synthetic_identical<'ast, 'arena, A>(
    arena: &'arena A,
    left: &'ast Expression<'arena>,
    right: &'ast Expression<'arena>,
) -> Expression<'arena>
where
    A: Arena,
{
    new_synthetic_binary(arena, left, BinaryOperator::Identical(Span::zero()), right)
}

pub fn new_synthetic_equals<'ast, 'arena, A>(
    arena: &'arena A,
    left: &'ast Expression<'arena>,
    right: &'ast Expression<'arena>,
) -> Expression<'arena>
where
    A: Arena,
{
    new_synthetic_binary(arena, left, BinaryOperator::Equal(Span::zero()), right)
}

pub fn new_synthetic_or<'ast, 'arena, A>(
    arena: &'arena A,
    left: &'ast Expression<'arena>,
    right: &'ast Expression<'arena>,
) -> Expression<'arena>
where
    A: Arena,
{
    new_synthetic_binary(arena, left, BinaryOperator::Or(Span::zero()), right)
}

pub fn new_synthetic_binary<'ast, 'arena, A>(
    arena: &'arena A,
    left: &'ast Expression<'arena>,
    operator: BinaryOperator<'arena>,
    right: &'ast Expression<'arena>,
) -> Expression<'arena>
where
    A: Arena,
{
    Expression::Binary(Binary { lhs: arena.alloc(left.clone()), operator, rhs: arena.alloc(right.clone()) })
}
