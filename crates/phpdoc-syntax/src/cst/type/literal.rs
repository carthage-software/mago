use ordered_float::OrderedFloat;

use mago_span::Span;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LiteralIntType<'arena> {
    pub span: Span,
    pub value: u64,
    pub raw: &'arena [u8],
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LiteralFloatType<'arena> {
    pub span: Span,
    pub value: OrderedFloat<f64>,
    pub raw: &'arena [u8],
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum LiteralIntOrFloatType<'arena> {
    Int(LiteralIntType<'arena>),
    Float(LiteralFloatType<'arena>),
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LiteralStringType<'arena> {
    pub span: Span,
    pub value: &'arena [u8],
    pub raw: &'arena [u8],
}

mago_span::span_of_fields!(LiteralFloatType<'_>, span);

mago_span::span_of_fields!(LiteralIntType<'_>, span);

mago_span::span_of_variants!(LiteralIntOrFloatType<'_>, Int, Float);

mago_span::span_of_fields!(LiteralStringType<'_>, span);

impl std::fmt::Display for LiteralIntType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(self.raw))
    }
}

impl std::fmt::Display for LiteralFloatType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(self.raw))
    }
}

impl std::fmt::Display for LiteralIntOrFloatType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LiteralIntOrFloatType::Int(int) => write!(f, "{int}"),
            LiteralIntOrFloatType::Float(float) => write!(f, "{float}"),
        }
    }
}

impl std::fmt::Display for LiteralStringType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(self.raw))
    }
}
