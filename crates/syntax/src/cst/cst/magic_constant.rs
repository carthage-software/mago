use strum::Display;

use crate::cst::cst::identifier::LocalIdentifier;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum MagicConstant<'arena> {
    Line(LocalIdentifier<'arena>),
    File(LocalIdentifier<'arena>),
    Directory(LocalIdentifier<'arena>),
    Trait(LocalIdentifier<'arena>),
    Method(LocalIdentifier<'arena>),
    Function(LocalIdentifier<'arena>),
    Property(LocalIdentifier<'arena>),
    Namespace(LocalIdentifier<'arena>),
    Class(LocalIdentifier<'arena>),
}

impl<'arena> MagicConstant<'arena> {
    #[must_use]
    pub fn value(&self) -> &LocalIdentifier<'arena> {
        match self {
            MagicConstant::Line(value) => value,
            MagicConstant::File(value) => value,
            MagicConstant::Directory(value) => value,
            MagicConstant::Trait(value) => value,
            MagicConstant::Method(value) => value,
            MagicConstant::Function(value) => value,
            MagicConstant::Property(value) => value,
            MagicConstant::Namespace(value) => value,
            MagicConstant::Class(value) => value,
        }
    }
}

mago_span::span_of_variants!(
    MagicConstant<'_>,
    Line,
    File,
    Directory,
    Trait,
    Method,
    Function,
    Property,
    Namespace,
    Class
);
