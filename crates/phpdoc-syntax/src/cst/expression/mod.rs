use crate::cst::keyword::Keyword;

pub use crate::cst::expression::access::*;
pub use crate::cst::expression::array::*;
pub use crate::cst::expression::literal::*;
pub use crate::cst::expression::unary::*;

pub mod access;
pub mod array;
pub mod literal;
pub mod unary;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "kind", content = "value"))]
pub enum ConstantExpression<'arena> {
    Integer(IntegerConstant<'arena>),
    Float(FloatConstant<'arena>),
    String(StringConstant<'arena>),
    True(Keyword<'arena>),
    False(Keyword<'arena>),
    Null(Keyword<'arena>),
    UnaryPrefix(UnaryPrefixConstantExpression<'arena>),
    ConstantAccess(ConstantAccessExpression<'arena>),
    ClassLikeConstantAccess(ClassLikeConstantAccessExpression<'arena>),
    Array(ArrayConstant<'arena>),
}

mago_span::span_of_variants!(
    ConstantExpression<'_>,
    Integer,
    Float,
    String,
    True,
    False,
    Null,
    UnaryPrefix,
    ConstantAccess,
    ClassLikeConstantAccess,
    Array
);
