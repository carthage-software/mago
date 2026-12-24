use mago_span::Span;

use crate::cst::r#type::Type;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ParenthesizedType<'arena> {
    pub left_parenthesis: Span,
    pub inner: &'arena Type<'arena>,
    pub right_parenthesis: Span,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct UnionType<'arena> {
    pub left: &'arena Type<'arena>,
    pub pipe: Span,
    pub right: &'arena Type<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct IntersectionType<'arena> {
    pub left: &'arena Type<'arena>,
    pub ampersand: Span,
    pub right: &'arena Type<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NullableType<'arena> {
    pub question_mark: Span,
    pub inner: &'arena Type<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TrailingPipeType<'arena> {
    pub inner: &'arena Type<'arena>,
    pub pipe: Span,
}

mago_span::span_of_fields!(ParenthesizedType<'_>, left_parenthesis, right_parenthesis);

mago_span::span_of_fields!(UnionType<'_>, left, right);

mago_span::span_of_fields!(IntersectionType<'_>, left, right);

mago_span::span_of_fields!(NullableType<'_>, question_mark, inner);

mago_span::span_of_fields!(TrailingPipeType<'_>, inner, pipe);

impl std::fmt::Display for ParenthesizedType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({})", self.inner)
    }
}

impl std::fmt::Display for UnionType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} | {}", self.left, self.right)
    }
}

impl std::fmt::Display for IntersectionType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} & {}", self.left, self.right)
    }
}

impl std::fmt::Display for NullableType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "?{}", self.inner)
    }
}

impl std::fmt::Display for TrailingPipeType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}|", self.inner)
    }
}
