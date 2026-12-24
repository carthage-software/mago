use mago_span::Span;

use crate::cst::Keyword;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Flush<'arena> {
    pub open_tag: Span,
    pub keyword: Keyword<'arena>,
    pub close_tag: Span,
}

mago_span::span_of_fields!(Flush<'_>, open_tag, close_tag);
