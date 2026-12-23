use strum::Display;

use mago_span::Span;

use crate::cst::cst::class_like::member::ClassLikeConstantSelector;
use crate::cst::cst::class_like::member::ClassLikeMemberSelector;
use crate::cst::cst::expression::Expression;
use crate::cst::cst::identifier::Identifier;
use crate::cst::cst::variable::Variable;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ConstantAccess<'arena> {
    pub name: Identifier<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum Access<'arena> {
    Property(PropertyAccess<'arena>),
    NullSafeProperty(NullSafePropertyAccess<'arena>),
    StaticProperty(StaticPropertyAccess<'arena>),
    ClassConstant(ClassConstantAccess<'arena>),
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PropertyAccess<'arena> {
    pub object: &'arena Expression<'arena>,
    pub arrow: Span,
    pub property: ClassLikeMemberSelector<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NullSafePropertyAccess<'arena> {
    pub object: &'arena Expression<'arena>,
    pub question_mark_arrow: Span,
    pub property: ClassLikeMemberSelector<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StaticPropertyAccess<'arena> {
    pub class: &'arena Expression<'arena>,
    pub double_colon: Span,
    pub property: Variable<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ClassConstantAccess<'arena> {
    pub class: &'arena Expression<'arena>,
    pub double_colon: Span,
    pub constant: ClassLikeConstantSelector<'arena>,
}

mago_span::span_of_fields!(ConstantAccess<'_>, name);

mago_span::span_of_variants!(Access<'_>, Property, NullSafeProperty, StaticProperty, ClassConstant);

mago_span::span_of_fields!(PropertyAccess<'_>, object, property);

mago_span::span_of_fields!(NullSafePropertyAccess<'_>, object, property);

mago_span::span_of_fields!(StaticPropertyAccess<'_>, class, property);

mago_span::span_of_fields!(ClassConstantAccess<'_>, class, constant);
