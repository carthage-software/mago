use mago_span::Span;

use crate::cst::cst::keyword::Keyword;
use crate::cst::cst::terminator::Terminator;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct HaltCompiler<'arena> {
    pub halt_compiler: Keyword<'arena>,
    pub left_parenthesis: Span,
    pub right_parenthesis: Span,
    pub terminator: Terminator<'arena>,
}

mago_span::span_of_fields!(HaltCompiler<'_>, halt_compiler, terminator);
