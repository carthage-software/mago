use strum::Display;

use mago_allocator::prelude::*;

use mago_span::HasSpan;
use mago_span::Span;

use crate::cst::cst::expression::Expression;
use crate::cst::cst::identifier::LocalIdentifier;
use crate::cst::sequence::TokenSeparatedSequence;

/// Represents a list of arguments.
///
/// Example: `($bar, 42)` in `foo($bar, 42)`
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ArgumentList<'arena> {
    pub left_parenthesis: Span,
    pub arguments: TokenSeparatedSequence<'arena, Argument<'arena>>,
    pub right_parenthesis: Span,
}

/// Represents a list of arguments in a partial function application.
///
/// Example: `(1, ?, 3, ...)` in `foo(1, ?, 3, ...)`
///
/// Reference: <https://wiki.php.net/rfc/partial_function_application_v2>
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PartialArgumentList<'arena> {
    pub left_parenthesis: Span,
    pub arguments: TokenSeparatedSequence<'arena, PartialArgument<'arena>>,
    pub right_parenthesis: Span,
}

/// Represents an argument.
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum Argument<'arena> {
    Positional(PositionalArgument<'arena>),
    Named(NamedArgument<'arena>),
}

/// Represents an argument or placeholder in a partial function application.
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum PartialArgument<'arena> {
    Positional(PositionalArgument<'arena>),
    Named(NamedArgument<'arena>),
    NamedPlaceholder(NamedPlaceholderArgument<'arena>),
    Placeholder(PlaceholderArgument),
    VariadicPlaceholder(VariadicPlaceholderArgument),
}

/// Represents a positional argument.
///
/// Example: `$foo` in `foo($foo)`, `...$bar` in `foo(...$bar)`
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PositionalArgument<'arena> {
    pub ellipsis: Option<Span>,
    pub value: &'arena Expression<'arena>,
}

/// Represents a named argument.
///
/// Example: `foo: 42` in `foo(foo: 42)`, `bar: ...$bar` in `foo(bar: ...$bar)`
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NamedArgument<'arena> {
    pub name: LocalIdentifier<'arena>,
    pub colon: Span,
    pub value: &'arena Expression<'arena>,
}

/// Represents a named placeholder in a partial function application.
///
/// Example: `foo: ?` in `foo(foo: ?, bar: 2)`
///
/// Reference: <https://wiki.php.net/rfc/partial_function_application_v2>
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NamedPlaceholderArgument<'arena> {
    pub name: LocalIdentifier<'arena>,
    pub colon: Span,
    pub question_mark: Span,
}

/// Represents a placeholder in a partial function application.
///
/// Example: `?` in `foo(1, ?, 3)`
///
/// Reference: <https://wiki.php.net/rfc/partial_function_application_v2>
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PlaceholderArgument {
    pub span: Span,
}

/// Represents a variadic placeholder in a partial function application.
///
/// Example: `...` in `foo(1, 2, ...)`
///
/// Reference: <https://wiki.php.net/rfc/partial_function_application_v2>
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct VariadicPlaceholderArgument {
    pub span: Span,
}

impl<'arena> PartialArgumentList<'arena> {
    #[inline]
    #[must_use]
    pub fn is_first_class_callable(&self) -> bool {
        self.arguments.len() == 1 && matches!(self.arguments.first(), Some(PartialArgument::VariadicPlaceholder(_)))
    }

    #[inline]
    pub(crate) fn has_placeholders(&self) -> bool {
        self.arguments.iter().any(|arg| {
            matches!(
                arg,
                PartialArgument::Placeholder(_)
                    | PartialArgument::VariadicPlaceholder(_)
                    | PartialArgument::NamedPlaceholder(_)
            )
        })
    }

    #[inline]
    pub(crate) fn into_argument_list<A>(self, arena: &'arena A) -> ArgumentList<'arena>
    where
        A: Arena,
    {
        debug_assert!(!self.has_placeholders(), "Cannot convert PartialArgumentList with placeholders to ArgumentList");

        let mut arguments = Vec::with_capacity_in(self.arguments.nodes.len(), arena);
        for arg in self.arguments.nodes {
            match arg {
                PartialArgument::Positional(p) => arguments.push(Argument::Positional(p.clone())),
                PartialArgument::Named(n) => arguments.push(Argument::Named(n.clone())),
                PartialArgument::Placeholder(_)
                | PartialArgument::NamedPlaceholder(_)
                | PartialArgument::VariadicPlaceholder(_) => {}
            }
        }

        ArgumentList {
            left_parenthesis: self.left_parenthesis,
            arguments: TokenSeparatedSequence::from_slices(arguments.leak(), self.arguments.tokens),
            right_parenthesis: self.right_parenthesis,
        }
    }
}

impl<'arena> Argument<'arena> {
    #[inline]
    #[must_use]
    pub const fn is_positional(&self) -> bool {
        matches!(self, Argument::Positional(_))
    }

    #[inline]
    #[must_use]
    pub const fn is_unpacked(&self) -> bool {
        match self {
            Argument::Positional(arg) => arg.ellipsis.is_some(),
            Argument::Named(_) => false,
        }
    }

    #[inline]
    #[must_use]
    pub const fn value(&self) -> &'arena Expression<'arena> {
        match self {
            Argument::Positional(arg) => arg.value,
            Argument::Named(arg) => arg.value,
        }
    }
}

impl<'arena> PartialArgument<'arena> {
    #[inline]
    #[must_use]
    pub const fn is_positional(&self) -> bool {
        matches!(self, PartialArgument::Positional(_))
    }

    #[inline]
    #[must_use]
    pub const fn is_named(&self) -> bool {
        matches!(self, PartialArgument::Named(_))
    }

    #[inline]
    #[must_use]
    pub const fn is_named_placeholder(&self) -> bool {
        matches!(self, PartialArgument::NamedPlaceholder(_))
    }

    #[inline]
    #[must_use]
    pub const fn is_placeholder(&self) -> bool {
        matches!(self, PartialArgument::Placeholder(_))
    }

    #[inline]
    #[must_use]
    pub const fn is_variadic_placeholder(&self) -> bool {
        matches!(self, PartialArgument::VariadicPlaceholder(_))
    }

    #[inline]
    #[must_use]
    pub fn value(&self) -> Option<&Expression<'arena>> {
        match self {
            PartialArgument::Positional(arg) => Some(arg.value),
            PartialArgument::Named(arg) => Some(arg.value),
            _ => None,
        }
    }
}

mago_span::span_of_fields!(ArgumentList<'_>, left_parenthesis, right_parenthesis);

mago_span::span_of_fields!(PartialArgumentList<'_>, left_parenthesis, right_parenthesis);

mago_span::span_of_variants!(Argument<'_>, Positional, Named);

mago_span::span_of_variants!(
    PartialArgument<'_>,
    Positional,
    Named,
    NamedPlaceholder,
    Placeholder,
    VariadicPlaceholder
);

impl HasSpan for PositionalArgument<'_> {
    fn span(&self) -> Span {
        if let Some(ellipsis) = &self.ellipsis {
            Span::between(*ellipsis, self.value.span())
        } else {
            self.value.span()
        }
    }
}

mago_span::span_of_fields!(NamedArgument<'_>, name, value);

mago_span::span_of_fields!(NamedPlaceholderArgument<'_>, name, question_mark);

mago_span::span_of_fields!(PlaceholderArgument, span);

mago_span::span_of_fields!(VariadicPlaceholderArgument, span);
