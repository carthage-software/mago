use strum::Display;

use mago_span::Span;

use crate::cst::Identifier;
use crate::cst::Keyword;
use crate::cst::Sequence;
use crate::cst::expression::Expression;
use crate::cst::statement::Statement;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct BlockShort<'arena> {
    pub expression: Expression<'arena>,
    pub close_tag: Span,
}

mago_span::span_of_fields!(BlockShort<'_>, expression, close_tag);

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct BlockLong<'arena> {
    pub close_tag: Span,
    pub body: Sequence<'arena, Statement<'arena>>,
    pub end_open_tag: Span,
    pub end_keyword: Keyword<'arena>,
    pub end_name: Option<Identifier<'arena>>,
    pub end_close_tag: Span,
}

mago_span::span_of_fields!(BlockLong<'_>, close_tag, end_close_tag);

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum BlockBody<'arena> {
    Short(BlockShort<'arena>),
    Long(BlockLong<'arena>),
}

mago_span::span_of_variants!(BlockBody<'_>, Short, Long);

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Block<'arena> {
    pub open_tag: Span,
    pub keyword: Keyword<'arena>,
    pub name: Identifier<'arena>,
    pub body: BlockBody<'arena>,
}

mago_span::span_of_fields!(Block<'_>, open_tag, body);
