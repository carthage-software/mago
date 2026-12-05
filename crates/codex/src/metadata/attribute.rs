use mago_php_version::PHPVersion;
use mago_span::HasSpan;
use mago_span::Span;
use mago_word::Word;

use crate::metadata::flags::MetadataFlags;
use crate::ttype::union::TUnion;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct AttributeArgumentMetadata {
    pub name: Option<Word>,
    pub span: Span,
    pub name_span: Option<Span>,
    pub value_span: Option<Span>,
    pub value_type: Option<TUnion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct AttributeMetadata {
    pub name: Word,
    pub span: Span,
    pub arguments: Vec<AttributeArgumentMetadata>,
}

impl HasSpan for AttributeMetadata {
    fn span(&self) -> Span {
        self.span
    }
}

#[must_use]
pub fn is_deprecated_in_version(flags: MetadataFlags, attributes: &[AttributeMetadata], version: PHPVersion) -> bool {
    if !flags.is_deprecated() {
        return false;
    }

    if !flags.is_built_in() {
        return true;
    }

    attributes
        .iter()
        .filter(|attribute| attribute.name.as_bytes().eq_ignore_ascii_case(b"Deprecated"))
        .flat_map(|attribute| attribute.arguments.iter())
        .filter(|argument| argument.name.is_some_and(|name| name.as_bytes() == b"since"))
        .filter_map(|argument| argument.value_type.as_ref()?.get_single_literal_string_value())
        .filter_map(|since| std::str::from_utf8(since).ok()?.parse::<PHPVersion>().ok())
        .all(|since| since <= version)
}
