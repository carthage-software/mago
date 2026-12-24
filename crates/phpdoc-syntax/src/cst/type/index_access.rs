use mago_span::Span;

use crate::cst::r#type::Type;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct IndexAccessType<'arena> {
    pub target: &'arena Type<'arena>,
    pub left_bracket: Span,
    pub index: &'arena Type<'arena>,
    pub right_bracket: Span,
}

mago_span::span_of_fields!(IndexAccessType<'_>, target, right_bracket);

impl std::fmt::Display for IndexAccessType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}[{}]", self.target, self.index)
    }
}
