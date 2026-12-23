use mago_span::Span;

use crate::cst::Tag;
use crate::cst::code::Code;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Text<'arena> {
    pub span: Span,
    pub segments: &'arena [TextSegment<'arena>],
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum TextSegment<'arena> {
    PlainText(PlainText<'arena>),
    InlineCode(Code<'arena>),
    InlineTag(InlineTag<'arena>),
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct InlineTag<'arena> {
    pub left_brace: Span,
    pub tag: &'arena Tag<'arena>,
    pub right_brace: Span,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PlainText<'arena> {
    pub span: Span,
    pub value: &'arena [u8],
}

mago_span::span_of_fields!(Text<'_>, span);

mago_span::span_of_variants!(TextSegment<'_>, InlineCode, PlainText, InlineTag);

mago_span::span_of_fields!(InlineTag<'_>, left_brace, right_brace);

mago_span::span_of_fields!(PlainText<'_>, span);
