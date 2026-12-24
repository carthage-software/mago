use crate::cst::Extends;
use crate::cst::Keyword;
use crate::cst::Statement;
use crate::error::ParseError;
use crate::parser::Parser;
use mago_allocator::prelude::*;
use mago_span::Span;

impl<'arena, A> Parser<'_, 'arena, A>
where
    A: Arena,
{
    pub(crate) fn parse_extends(
        &mut self,
        open_tag: Span,
        keyword: Keyword<'arena>,
    ) -> Result<Statement<'arena>, ParseError<'arena>> {
        let template = self.parse_expression()?;
        let close_tag = self.stream.expect_block_end()?;
        Ok(Statement::Extends(Extends { open_tag, keyword, template, close_tag }))
    }
}
