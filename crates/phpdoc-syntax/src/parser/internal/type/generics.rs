use mago_allocator::Arena;
use mago_span::HasSpan;
use mago_syntax_core::cst::Sequence;

use crate::cst::keyword::Keyword;
use crate::cst::r#type::GenericParameterEntry;
use crate::cst::r#type::GenericParameterVariance;
use crate::cst::r#type::GenericParameters;
use crate::cst::r#type::KeyTemplate;
use crate::cst::r#type::SingleGenericParameter;
use crate::error::ParseError;
use crate::parser::PHPDocParser;
use crate::token::TokenKind;

impl<'arena, A> PHPDocParser<'arena, A>
where
    A: Arena,
{
    fn parse_optional_generic_parameter_variance(
        &mut self,
    ) -> Result<Option<GenericParameterVariance<'arena>>, ParseError> {
        let Some(token) = self.stream.lookahead(0) else {
            return Ok(None);
        };

        if token.kind != TokenKind::Identifier {
            return Ok(None);
        }

        if matches!(self.stream.peek_kind(1), None | Some(TokenKind::Comma | TokenKind::RightAngleBracket)) {
            return Ok(None);
        }

        let variance = if token.value.eq_ignore_ascii_case(b"covariant") {
            GenericParameterVariance::Covariant(Keyword::from_token(self.stream.consume()?, self.file_id()))
        } else if token.value.eq_ignore_ascii_case(b"contravariant") {
            GenericParameterVariance::Contravariant(Keyword::from_token(self.stream.consume()?, self.file_id()))
        } else if token.value.eq_ignore_ascii_case(b"invariant") {
            GenericParameterVariance::Invariant(Keyword::from_token(self.stream.consume()?, self.file_id()))
        } else {
            return Ok(None);
        };

        Ok(Some(variance))
    }

    pub(crate) fn parse_single_generic_parameter(&mut self) -> Result<SingleGenericParameter<'arena>, ParseError> {
        let less_than = self.stream.eat_span(TokenKind::LeftAngleBracket)?;
        let variance = self.parse_optional_generic_parameter_variance()?;
        let inner = self.parse_type()?;
        let comma = if self.stream.is_at(TokenKind::Comma) { Some(self.stream.consume_span()?) } else { None };
        let entry = self.alloc(GenericParameterEntry { variance, template: None, inner, comma });
        let greater_than = self.stream.eat_span(TokenKind::RightAngleBracket)?;

        Ok(SingleGenericParameter { less_than, entry, greater_than })
    }

    fn parse_optional_key_template(&mut self) -> Result<Option<KeyTemplate<'arena>>, ParseError> {
        if self.stream.peek_kind(0) != Some(TokenKind::Identifier)
            || !self
                .stream
                .lookahead(1)
                .is_some_and(|token| token.value.eq_ignore_ascii_case(b"of") || token.value.eq_ignore_ascii_case(b"as"))
        {
            return Ok(None);
        }

        Ok(Some(KeyTemplate { name: self.parse_identifier()?, of: self.parse_keyword()? }))
    }

    pub(crate) fn parse_array_parameters_or_none(&mut self) -> Result<Option<GenericParameters<'arena>>, ParseError> {
        if self.stream.is_at(TokenKind::LeftAngleBracket) && !self.stream.starts_line(0) && !self.is_at_html_tag() {
            Ok(Some(self.parse_generic_parameters_with(true)?))
        } else {
            Ok(None)
        }
    }

    pub(crate) fn parse_generic_parameters(&mut self) -> Result<GenericParameters<'arena>, ParseError> {
        self.parse_generic_parameters_with(false)
    }

    fn parse_generic_parameters_with(
        &mut self,
        allows_key_template: bool,
    ) -> Result<GenericParameters<'arena>, ParseError> {
        let less_than = self.stream.eat_span(TokenKind::LeftAngleBracket)?;
        let mut entries = self.new_vec::<GenericParameterEntry<'arena>>();

        loop {
            let variance = self.parse_optional_generic_parameter_variance()?;
            let template =
                if allows_key_template && entries.is_empty() { self.parse_optional_key_template()? } else { None };
            let inner = self.parse_type()?;
            let comma = if self.stream.is_at(TokenKind::Comma) { Some(self.stream.consume_span()?) } else { None };
            let has_comma = comma.is_some();
            entries.push(GenericParameterEntry { variance, template, inner, comma });

            if !has_comma || self.stream.is_at(TokenKind::RightAngleBracket) {
                break;
            }
        }

        let greater_than = self.stream.eat_span(TokenKind::RightAngleBracket)?;

        Ok(GenericParameters { less_than, entries: Sequence::new(entries), greater_than })
    }

    pub(crate) fn parse_single_generic_parameter_or_none(
        &mut self,
    ) -> Result<Option<SingleGenericParameter<'arena>>, ParseError> {
        if self.stream.is_at(TokenKind::LeftAngleBracket) && !self.stream.starts_line(0) && !self.is_at_html_tag() {
            Ok(Some(self.parse_single_generic_parameter()?))
        } else {
            Ok(None)
        }
    }

    /// A `<p>` or `<b>` after a space starts an HTML description, as in `@return int <p>`, not type arguments.
    pub(crate) fn is_at_html_tag(&mut self) -> bool {
        self.stream.is_preceded_by_whitespace(0)
            && self.stream.peek_kind(2) == Some(TokenKind::RightAngleBracket)
            && self.is_html_tag_next()
    }

    pub(crate) fn is_html_tag_next(&mut self) -> bool {
        const HTML_TAGS: [&[u8]; 16] = [
            b"p",
            b"b",
            b"i",
            b"u",
            b"br",
            b"em",
            b"strong",
            b"code",
            b"pre",
            b"tt",
            b"ul",
            b"ol",
            b"li",
            b"span",
            b"div",
            b"blockquote",
        ];

        self.stream.lookahead(1).is_some_and(|token| {
            token.kind == TokenKind::Identifier && HTML_TAGS.iter().any(|tag| token.value.eq_ignore_ascii_case(tag))
        })
    }

    pub(crate) fn parse_generic_parameters_or_none(&mut self) -> Result<Option<GenericParameters<'arena>>, ParseError> {
        if self.stream.is_at(TokenKind::LeftAngleBracket) && !self.stream.starts_line(0) && !self.is_at_html_tag() {
            Ok(Some(self.parse_generic_parameters()?))
        } else {
            Ok(None)
        }
    }

    pub(crate) fn report_arguments_after(&mut self, limit: usize, parameters: Option<&GenericParameters<'arena>>) {
        if let Some([first, rest @ ..]) = parameters.and_then(|parameters| parameters.entries.as_slice().get(limit..)) {
            let last = rest.last().unwrap_or(first);

            self.record_error(ParseError::UnusedTypeArguments(first.span().join(last.span())));
        }
    }
}
