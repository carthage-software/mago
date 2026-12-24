use crate::cst::code::Code;
use crate::cst::tag::Tag;
use crate::cst::text::Text;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "kind", content = "value"))]
pub enum Element<'arena> {
    Tag(&'arena Tag<'arena>),
    Text(&'arena Text<'arena>),
    Code(&'arena Code<'arena>),
}

mago_span::span_of_variants!(Element<'_>, Tag, Text, Code);
