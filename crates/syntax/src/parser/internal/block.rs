use crate::T;
use crate::cst::cst::Block;
use crate::cst::cst::statement::Statement;
use crate::cst::sequence::Sequence;
use crate::error::ParseError;
use crate::parser::Parser;
use crate::token::TokenKind;
use mago_allocator::prelude::*;

impl<'arena, A> Parser<'_, 'arena, A>
where
    A: Arena,
{
    pub(crate) fn parse_statements_until(
        &mut self,
        is_end: impl Fn(Option<TokenKind>) -> bool,
    ) -> Result<Sequence<'arena, Statement<'arena>>, ParseError> {
        let mut statements = self.new_vec();
        while !is_end(self.stream.peek_kind(0)?) {
            let position_before = self.stream.current_position();
            statements.push(self.parse_statement()?);
            if self.stream.current_position() == position_before {
                if let Ok(Some(token)) = self.stream.lookahead(0) {
                    self.errors.push(self.stream.unexpected(Some(token), &[]));
                    let _ = self.stream.consume();
                } else {
                    break;
                }
            }
        }

        Ok(Sequence::new(statements))
    }

    pub(crate) fn parse_block(&mut self) -> Result<Block<'arena>, ParseError> {
        let left_brace = self.stream.eat_span(T!["{"])?;
        let mut statements = self.new_vec();

        loop {
            match self.stream.peek_kind(0)? {
                Some(T!["}"]) => break,
                Some(_) => {
                    let position_before = self.stream.current_position();
                    match self.parse_statement() {
                        Ok(statement) => statements.push(statement),
                        Err(err) => self.errors.push(err),
                    }
                    // Forward-progress guard: prevent an infinite loop if statement parsing didn't advance.
                    if self.stream.current_position() == position_before
                        && let Ok(Some(token)) = self.stream.lookahead(0)
                    {
                        if token.kind == T!["}"] {
                            break;
                        }
                        self.errors.push(self.stream.unexpected(Some(token), &[]));
                        let _ = self.stream.consume();
                    }
                }
                None => {
                    if self.recovery_end.is_some() {
                        break;
                    }

                    // EOF without closing brace
                    return Err(self.stream.unexpected(None, &[T!["}"]]));
                }
            }
        }

        let right_brace = self.parse_closing_span(T!["}"])?;

        Ok(Block { left_brace, statements: Sequence::new(statements), right_brace })
    }
}
