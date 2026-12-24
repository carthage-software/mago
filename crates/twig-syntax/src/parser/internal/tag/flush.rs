use crate::cst::Flush;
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
    pub(crate) fn parse_flush(
        &mut self,
        open_tag: Span,
        keyword: Keyword<'arena>,
    ) -> Result<Statement<'arena>, ParseError<'arena>> {
        let close_tag = self.stream.expect_block_end()?;
        Ok(Statement::Flush(Flush { open_tag, keyword, close_tag }))
    }
}
