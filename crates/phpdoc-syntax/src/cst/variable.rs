use mago_database::file::FileId;
use mago_span::HasSpan;
use mago_span::Span;

use crate::cst::identifier::Identifier;
use crate::cst::r#type::Type;
use crate::token::Token;
use crate::token::TokenKind;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Variable<'arena> {
    pub span: Span,
    pub value: &'arena [u8],
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum VariablePathSegment<'arena> {
    Property {
        question_mark: Option<Span>,
        arrow: Span,
        property: Identifier<'arena>,
    },
    Method {
        question_mark: Option<Span>,
        arrow: Span,
        method: Identifier<'arena>,
        left_parenthesis: Span,
        right_parenthesis: Span,
    },
    Index {
        left_bracket: Span,
        index: &'arena Type<'arena>,
        right_bracket: Span,
    },
}

mago_span::span_of_fields!(Variable<'_>, span);

impl<'arena> Variable<'arena> {
    #[inline]
    #[must_use]
    pub fn from_token(token: Token<'arena>, file_id: FileId) -> Self {
        debug_assert!(matches!(token.kind, TokenKind::Variable | TokenKind::ThisVariable), "expected a Variable token");

        Variable { span: token.span_for(file_id), value: token.value }
    }
}

impl HasSpan for VariablePathSegment<'_> {
    fn span(&self) -> Span {
        match self {
            VariablePathSegment::Property { question_mark, arrow, property } => {
                question_mark.unwrap_or(*arrow).join(property.span)
            }
            VariablePathSegment::Method { question_mark, arrow, right_parenthesis, .. } => {
                question_mark.unwrap_or(*arrow).join(*right_parenthesis)
            }
            VariablePathSegment::Index { left_bracket, right_bracket, .. } => left_bracket.join(*right_bracket),
        }
    }
}

impl std::fmt::Display for Variable<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(self.value))
    }
}
