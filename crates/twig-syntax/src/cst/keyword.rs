use mago_span::Span;

/// A keyword (tag name, `in`, `as`, `with`, `only`, `if`/`elseif`/`else`,
/// `endX`, etc.) paired with its span.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Keyword<'arena> {
    pub span: Span,
    pub value: &'arena [u8],
}

/// A plain identifier (loop target, macro argument name, block name,
/// macro name, alias) paired with its span.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Identifier<'arena> {
    pub span: Span,
    pub value: &'arena [u8],
}

mago_span::span_of_fields!(Keyword<'_>, span);

mago_span::span_of_fields!(Identifier<'_>, span);
