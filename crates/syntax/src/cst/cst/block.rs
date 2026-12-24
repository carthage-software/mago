use mago_span::Span;

use crate::cst::cst::statement::Statement;
use crate::cst::sequence::Sequence;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Block<'arena> {
    pub left_brace: Span,
    pub statements: Sequence<'arena, Statement<'arena>>,
    pub right_brace: Span,
}

mago_span::span_of_fields!(Block<'_>, left_brace, right_brace);
