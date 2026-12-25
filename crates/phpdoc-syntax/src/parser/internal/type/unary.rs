use crate::cst::r#type::NegatedType;
use crate::cst::r#type::PositedType;
use crate::cst::r#type::Type;
use crate::error::ParseError;
use crate::parser::PHPDocParser;
use mago_allocator::Arena;

impl<'arena, A> PHPDocParser<'arena, A>
where
    A: Arena,
{
    pub(crate) fn parse_negated_type(&mut self) -> Result<Type<'arena>, ParseError> {
        let minus = self.stream.consume_span()?;
        self.stream.enter_recursion()?;
        let operand = self.parse_primary_type();
        self.stream.leave_recursion();
        let operand = operand?;

        Ok(Type::Negated(NegatedType { minus, operand: self.alloc(operand) }))
    }

    pub(crate) fn parse_posited_type(&mut self) -> Result<Type<'arena>, ParseError> {
        let plus = self.stream.consume_span()?;
        self.stream.enter_recursion()?;
        let operand = self.parse_primary_type();
        self.stream.leave_recursion();
        let operand = operand?;

        Ok(Type::Posited(PositedType { plus, operand: self.alloc(operand) }))
    }
}
