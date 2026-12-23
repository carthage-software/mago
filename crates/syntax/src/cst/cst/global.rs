use crate::cst::cst::keyword::Keyword;
use crate::cst::cst::terminator::Terminator;
use crate::cst::cst::variable::Variable;
use crate::cst::sequence::TokenSeparatedSequence;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Global<'arena> {
    pub global: Keyword<'arena>,
    pub variables: TokenSeparatedSequence<'arena, Variable<'arena>>,
    pub terminator: Terminator<'arena>,
}

mago_span::span_of_fields!(Global<'_>, global, terminator);
