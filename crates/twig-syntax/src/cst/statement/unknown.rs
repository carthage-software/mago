use mago_span::Span;

use crate::cst::Identifier;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Unknown<'arena> {
    pub open_tag: Span,
    pub name: Identifier<'arena>,
    pub raw: &'arena [u8],
    pub close_tag: Span,
}

mago_span::span_of_fields!(Unknown<'_>, open_tag, close_tag);
