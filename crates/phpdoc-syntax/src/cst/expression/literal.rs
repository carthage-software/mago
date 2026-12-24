use ordered_float::OrderedFloat;

use mago_span::Span;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct IntegerConstant<'arena> {
    pub span: Span,
    pub value: u64,
    pub raw: &'arena [u8],
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct FloatConstant<'arena> {
    pub span: Span,
    pub value: OrderedFloat<f64>,
    pub raw: &'arena [u8],
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StringConstant<'arena> {
    pub span: Span,
    pub value: &'arena [u8],
    pub raw: &'arena [u8],
}

mago_span::span_of_fields!(IntegerConstant<'_>, span);

mago_span::span_of_fields!(FloatConstant<'_>, span);

mago_span::span_of_fields!(StringConstant<'_>, span);
