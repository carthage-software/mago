use crate::T;
use crate::cst::cst::Declare;
use crate::cst::cst::DeclareBody;
use crate::cst::cst::DeclareColonDelimitedBody;
use crate::cst::cst::DeclareItem;
use crate::cst::sequence::TokenSeparatedSequence;
use crate::error::ParseError;
use crate::parser::Parser;
use mago_allocator::prelude::*;

impl<'arena, A> Parser<'_, 'arena, A>
where
    A: Arena,
{
    pub(crate) fn parse_declare(&mut self) -> Result<Declare<'arena>, ParseError> {
        Ok(Declare {
            declare: self.expect_keyword(T!["declare"])?,
            left_parenthesis: self.stream.eat_span(T!["("])?,
            items: {
                let mut items = self.new_vec();
                let mut commas = self.new_vec();
                loop {
                    if let Some(T![")"]) = self.stream.peek_kind(0)? {
                        break;
                    }

                    items.push(self.parse_declare_item()?);

                    if let Some(T![","]) = self.stream.peek_kind(0)? {
                        commas.push(self.stream.consume()?);
                    } else {
                        break;
                    }
                }

                TokenSeparatedSequence::new(items, commas)
            },
            right_parenthesis: self.stream.eat_span(T![")"])?,
            body: self.parse_declare_body()?,
        })
    }

    pub(crate) fn parse_declare_item(&mut self) -> Result<DeclareItem<'arena>, ParseError> {
        Ok(DeclareItem {
            name: self.parse_local_identifier()?,
            equal: self.stream.eat_span(T!["="])?,
            value: self.parse_expression()?,
        })
    }

    pub(crate) fn parse_declare_body(&mut self) -> Result<DeclareBody<'arena>, ParseError> {
        let next = self.stream.lookahead(0)?;

        Ok(match next.map(|t| t.kind) {
            Some(T![":"]) => DeclareBody::ColonDelimited(self.parse_declare_colon_delimited_body()?),
            _ => DeclareBody::Statement(self.arena.alloc(self.parse_statement()?)),
        })
    }

    pub(crate) fn parse_declare_colon_delimited_body(
        &mut self,
    ) -> Result<DeclareColonDelimitedBody<'arena>, ParseError> {
        Ok(DeclareColonDelimitedBody {
            colon: self.stream.eat_span(T![":"])?,
            statements: self.parse_statements_until(|kind| matches!(kind, Some(T!["enddeclare"])))?,
            end_declare: self.expect_keyword(T!["enddeclare"])?,
            terminator: self.parse_terminator()?,
        })
    }
}
