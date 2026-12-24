use mago_allocator::Arena;
use ordered_float::OrderedFloat;

use mago_syntax_core::utils::parse_literal_float;
use mago_syntax_core::utils::parse_literal_integer;
use mago_syntax_core::utils::parse_literal_integer_as_float;

use crate::cst::r#type::LiteralFloatType;
use crate::cst::r#type::LiteralIntType;
use crate::cst::r#type::LiteralStringType;
use crate::cst::r#type::Type;
use crate::error::ParseError;
use crate::parser::PHPDocParser;
use crate::token::TokenKind;

impl<'arena, A> PHPDocParser<'arena, A>
where
    A: Arena,
{
    pub(crate) fn parse_literal_type(&mut self) -> Result<Type<'arena>, ParseError> {
        let file_id = self.file_id();
        let token = self.stream.consume()?;

        let ty = match token.kind {
            TokenKind::LiteralInteger => match parse_literal_integer(token.value).filter(|value| *value != u64::MAX) {
                Some(value) => {
                    Type::LiteralInt(LiteralIntType { span: token.span_for(file_id), value, raw: token.value })
                }
                None => Type::LiteralFloat(LiteralFloatType {
                    span: token.span_for(file_id),
                    value: OrderedFloat(parse_literal_integer_as_float(token.value).unwrap_or(f64::INFINITY)),
                    raw: token.value,
                }),
            },
            TokenKind::LiteralFloat => {
                let value = parse_literal_float(token.value).unwrap_or(0.0);

                Type::LiteralFloat(LiteralFloatType {
                    span: token.span_for(file_id),
                    value: OrderedFloat(value),
                    raw: token.value,
                })
            }
            _ => {
                let value = token.value.get(1..token.value.len().saturating_sub(1)).unwrap_or(&[]);

                Type::LiteralString(LiteralStringType { span: token.span_for(file_id), value, raw: token.value })
            }
        };

        Ok(ty)
    }
}
