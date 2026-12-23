//! Tag dispatcher. Each `{% name ... %}` tag has its own module under
//! `parser::internal::tag::*`; every parser is a method on `Parser`.

use crate::cst::Statement;
use crate::error::ParseError;
use crate::parser::Parser;
use crate::token::TwigToken;
use mago_allocator::prelude::*;

pub mod apply;
pub mod autoescape;
pub mod block;
pub mod cache;
pub mod deprecated;
pub mod do_;
pub mod embed;
pub mod extends;
pub mod flush;
pub mod r#for;
pub mod from;
pub mod guard;
pub mod r#if;
pub mod import;
pub mod include;
pub mod r#macro;
pub mod sandbox;
pub mod set;
pub mod types;
pub mod unknown;
pub mod r#use;
pub mod verbatim;
pub mod with;

impl<'arena, A> Parser<'_, 'arena, A>
where
    A: Arena,
{
    /// Dispatch a `{% keyword ...` tag to the matching per-tag parser.
    pub(crate) fn parse_tag(
        &mut self,
        open_tag: TwigToken<'arena>,
        keyword: TwigToken<'arena>,
    ) -> Result<Statement<'arena>, ParseError<'arena>> {
        let span = self.stream.span_of(&open_tag);
        let word = self.keyword_from(&keyword);
        match keyword.value {
            b"if" => self.parse_if(span, word),
            b"for" => self.parse_for(span, word),
            b"set" => self.parse_set(span, word),
            b"block" => self.parse_block(span, word),
            b"extends" => self.parse_extends(span, word),
            b"use" => self.parse_use(span, word),
            b"include" => self.parse_include(span, word),
            b"embed" => self.parse_embed(span, word),
            b"import" => self.parse_import(span, word),
            b"from" => self.parse_from(span, word),
            b"macro" => self.parse_macro(span, word),
            b"with" => self.parse_with(span, word),
            b"apply" => self.parse_apply(span, word),
            b"autoescape" => self.parse_autoescape(span, word),
            b"sandbox" => self.parse_sandbox(span, word),
            b"deprecated" => self.parse_deprecated(span, word),
            b"do" => self.parse_do(span, word),
            b"flush" => self.parse_flush(span, word),
            b"guard" => self.parse_guard(span, word),
            b"cache" => self.parse_cache(span, word),
            b"types" => self.parse_types(span, word),
            b"verbatim" | b"raw" => self.parse_verbatim(span, word),
            _ => self.parse_unknown_tag(open_tag, keyword),
        }
    }
}
