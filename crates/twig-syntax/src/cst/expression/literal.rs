use mago_span::Span;

use crate::cst::expression::Expression;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Number<'arena> {
    pub raw: &'arena [u8],
    pub is_float: bool,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StringLiteral<'arena> {
    pub raw: &'arena [u8],
    pub span: Span,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct InterpolatedLiteral<'arena> {
    pub value: &'arena [u8],
    pub span: Span,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Interpolation<'arena> {
    pub open_brace: Span,
    pub expression: &'arena Expression<'arena>,
    pub close_brace: Span,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum StringPart<'arena> {
    Literal(InterpolatedLiteral<'arena>),
    Interpolation(Interpolation<'arena>),
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct InterpolatedString<'arena> {
    pub open_quote: Span,
    pub parts: &'arena [StringPart<'arena>],
    pub close_quote: Span,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StringConcatenation<'arena> {
    pub lhs: &'arena Expression<'arena>,
    pub rhs: &'arena Expression<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Bool {
    pub value: bool,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Null {
    pub span: Span,
}

mago_span::span_of_fields!(Number<'_>, span);

mago_span::span_of_fields!(StringLiteral<'_>, span);

mago_span::span_of_fields!(InterpolatedLiteral<'_>, span);

mago_span::span_of_fields!(Interpolation<'_>, open_brace, close_brace);

mago_span::span_of_variants!(StringPart<'_>, Literal, Interpolation);

mago_span::span_of_fields!(InterpolatedString<'_>, open_quote, close_quote);

mago_span::span_of_fields!(StringConcatenation<'_>, lhs, rhs);

mago_span::span_of_fields!(Bool, span);

mago_span::span_of_fields!(Null, span);
