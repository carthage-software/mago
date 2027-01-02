use crate::cst::variable::Variable;
use crate::cst::variable::VariablePathSegment;
use crate::error::ParseError;
use crate::parser::PHPDocParser;
use crate::token::TokenKind;
use mago_allocator::Arena;

impl<'arena, A> PHPDocParser<'arena, A>
where
    A: Arena,
{
    pub(crate) fn parse_variable(&mut self) -> Result<Variable<'arena>, ParseError> {
        if self.stream.is_at(TokenKind::Variable) || self.stream.is_at(TokenKind::ThisVariable) {
            let token = self.stream.consume()?;

            Ok(Variable { span: token.span_for(self.file_id()), value: token.value })
        } else {
            Err(ParseError::UnexpectedToken(self.stream.peek()?.span_for(self.file_id())))
        }
    }

    pub(crate) fn parse_variable_path(&mut self) -> Result<&'arena [VariablePathSegment<'arena>], ParseError> {
        let mut path = self.new_vec();
        while !self.stream.is_preceded_by_whitespace(0) {
            let arrow_index = usize::from(self.stream.is_at(TokenKind::Question));
            if self.stream.peek_kind(arrow_index) == Some(TokenKind::Arrow)
                && self.stream.peek_kind(arrow_index + 1) == Some(TokenKind::Identifier)
            {
                let question_mark = if arrow_index == 1 { Some(self.stream.consume_span()?) } else { None };
                let arrow = self.stream.consume_span()?;
                let member = self.parse_identifier()?;

                path.push(
                    if self.stream.is_at(TokenKind::LeftParenthesis)
                        && self.stream.peek_kind(1) == Some(TokenKind::RightParenthesis)
                    {
                        VariablePathSegment::Method {
                            question_mark,
                            arrow,
                            method: member,
                            left_parenthesis: self.stream.consume_span()?,
                            right_parenthesis: self.stream.consume_span()?,
                        }
                    } else {
                        VariablePathSegment::Property { question_mark, arrow, property: member }
                    },
                );
            } else if self.stream.is_at(TokenKind::LeftBracket)
                && self.stream.peek_kind(1).is_some_and(|kind| {
                    kind.is_string_literal() || matches!(kind, TokenKind::LiteralInteger | TokenKind::Variable)
                })
                && self.stream.peek_kind(2) == Some(TokenKind::RightBracket)
            {
                let left_bracket = self.stream.consume_span()?;
                let index = self.parse_type()?;

                path.push(VariablePathSegment::Index {
                    left_bracket,
                    index: self.alloc(index),
                    right_bracket: self.stream.eat_span(TokenKind::RightBracket)?,
                });
            } else {
                break;
            }
        }

        Ok(path.leak())
    }
}
