use mago_span::Span;

use crate::cst::r#type::Type;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NegatedType<'arena> {
    pub minus: Span,
    pub operand: &'arena Type<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PositedType<'arena> {
    pub plus: Span,
    pub operand: &'arena Type<'arena>,
}

mago_span::span_of_fields!(NegatedType<'_>, minus, operand);

mago_span::span_of_fields!(PositedType<'_>, plus, operand);

impl std::fmt::Display for NegatedType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "-{}", self.operand)
    }
}

impl std::fmt::Display for PositedType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "+{}", self.operand)
    }
}
