use mago_span::Span;

use crate::cst::cst::expression::Expression;
use crate::cst::cst::keyword::Keyword;
use crate::cst::cst::terminator::Terminator;
use crate::cst::sequence::TokenSeparatedSequence;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Unset<'arena> {
    pub unset: Keyword<'arena>,
    pub left_parenthesis: Span,
    pub values: TokenSeparatedSequence<'arena, &'arena Expression<'arena>>,
    pub right_parenthesis: Span,
    pub terminator: Terminator<'arena>,
}

mago_span::span_of_fields!(Unset<'_>, unset, terminator);
