use strum::Display;

use mago_span::Span;

use crate::cst::Identifier;
use crate::cst::Keyword;
use crate::cst::Sequence;
use crate::cst::TokenSeparatedSequence;
use crate::cst::expression::Expression;
use crate::cst::statement::Statement;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct SetInline<'arena> {
    pub equal: Span,
    pub values: TokenSeparatedSequence<'arena, Expression<'arena>>,
    pub close_tag: Span,
}

mago_span::span_of_fields!(SetInline<'_>, equal, close_tag);

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct SetCapture<'arena> {
    pub close_tag: Span,
    pub body: Sequence<'arena, Statement<'arena>>,
    pub end_open_tag: Span,
    pub end_keyword: Keyword<'arena>,
    pub end_close_tag: Span,
}

mago_span::span_of_fields!(SetCapture<'_>, close_tag, end_close_tag);

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum SetBody<'arena> {
    Inline(SetInline<'arena>),
    Capture(SetCapture<'arena>),
}

mago_span::span_of_variants!(SetBody<'_>, Inline, Capture);

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Set<'arena> {
    pub open_tag: Span,
    pub keyword: Keyword<'arena>,
    pub names: TokenSeparatedSequence<'arena, Identifier<'arena>>,
    pub body: SetBody<'arena>,
}

mago_span::span_of_fields!(Set<'_>, open_tag, body);
