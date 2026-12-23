use mago_span::Span;

use crate::cst::expression::Expression;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Print<'arena> {
    pub open_variable: Span,
    pub ellipsis: Option<Span>,
    pub expression: Expression<'arena>,
    pub close_variable: Span,
}

mago_span::span_of_fields!(Print<'_>, open_variable, close_variable);
