use mago_span::Span;

use crate::cst::expression::Expression;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Parenthesized<'arena> {
    pub left_parenthesis: Span,
    pub inner: &'arena Expression<'arena>,
    pub right_parenthesis: Span,
}

mago_span::span_of_fields!(Parenthesized<'_>, left_parenthesis, right_parenthesis);
