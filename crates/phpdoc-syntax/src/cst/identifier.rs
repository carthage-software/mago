use mago_database::file::FileId;
use mago_span::Span;

use crate::token::Token;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Identifier<'arena> {
    pub span: Span,
    pub value: &'arena [u8],
}

mago_span::span_of_fields!(Identifier<'_>, span);

impl<'arena> Identifier<'arena> {
    #[inline]
    #[must_use]
    pub fn from_token(token: Token<'arena>, file_id: FileId) -> Self {
        Identifier { span: token.span_for(file_id), value: token.value }
    }
}

impl std::fmt::Display for Identifier<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(self.value))
    }
}
