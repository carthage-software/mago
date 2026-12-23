use mago_span::Span;

use crate::cst::identifier::Identifier;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ConstantAccessExpression<'arena> {
    pub name: Identifier<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ClassLikeConstantAccessExpression<'arena> {
    pub class: Identifier<'arena>,
    pub double_colon: Span,
    pub constant: Identifier<'arena>,
}

mago_span::span_of_fields!(ConstantAccessExpression<'_>, name);

mago_span::span_of_fields!(ClassLikeConstantAccessExpression<'_>, class, constant);
