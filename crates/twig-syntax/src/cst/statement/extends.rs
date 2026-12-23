use mago_span::Span;

use crate::cst::Keyword;
use crate::cst::expression::Expression;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Extends<'arena> {
    pub open_tag: Span,
    pub keyword: Keyword<'arena>,
    pub template: Expression<'arena>,
    pub close_tag: Span,
}

mago_span::span_of_fields!(Extends<'_>, open_tag, close_tag);
