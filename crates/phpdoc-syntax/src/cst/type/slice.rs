use mago_span::Span;

use crate::cst::r#type::Type;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct SliceType<'arena> {
    pub inner: &'arena Type<'arena>,
    pub left_bracket: Span,
    pub right_bracket: Span,
}

mago_span::span_of_fields!(SliceType<'_>, inner, right_bracket);

impl std::fmt::Display for SliceType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}[]", self.inner)
    }
}
