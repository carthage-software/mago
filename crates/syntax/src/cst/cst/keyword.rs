use mago_span::Span;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Keyword<'arena> {
    pub span: Span,
    pub value: &'arena [u8],
}

mago_span::span_of_fields!(Keyword<'_>, span);
