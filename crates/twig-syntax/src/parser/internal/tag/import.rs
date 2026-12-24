use crate::cst::Import;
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
    pub(crate) fn parse_import(
        &mut self,
        open_tag: Span,
        keyword: Keyword<'arena>,
    ) -> Result<Statement<'arena>, ParseError<'arena>> {
        let template = self.parse_expression()?;
        let as_tok = self.stream.expect_name_value(b"as")?;
        let as_keyword = self.keyword_from(&as_tok);
        let alias = self.expect_flexible_identifier(b"expected alias name")?;
        let close_tag = self.stream.expect_block_end()?;
        Ok(Statement::Import(Import { open_tag, keyword, template, as_keyword, alias, close_tag }))
    }
}
