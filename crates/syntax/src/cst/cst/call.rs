use strum::Display;

use mago_span::Span;

use crate::cst::cst::argument::ArgumentList;
use crate::cst::cst::class_like::member::ClassLikeMemberSelector;
use crate::cst::cst::expression::Expression;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum Call<'arena> {
    Function(FunctionCall<'arena>),
    Method(MethodCall<'arena>),
    NullSafeMethod(NullSafeMethodCall<'arena>),
    StaticMethod(StaticMethodCall<'arena>),
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct FunctionCall<'arena> {
    pub function: &'arena Expression<'arena>,
    pub argument_list: ArgumentList<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MethodCall<'arena> {
    pub object: &'arena Expression<'arena>,
    pub arrow: Span,
    pub method: ClassLikeMemberSelector<'arena>,
    pub argument_list: ArgumentList<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NullSafeMethodCall<'arena> {
    pub object: &'arena Expression<'arena>,
    pub question_mark_arrow: Span,
    pub method: ClassLikeMemberSelector<'arena>,
    pub argument_list: ArgumentList<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct StaticMethodCall<'arena> {
    pub class: &'arena Expression<'arena>,
    pub double_colon: Span,
    pub method: ClassLikeMemberSelector<'arena>,
    pub argument_list: ArgumentList<'arena>,
}

impl<'arena> Call<'arena> {
    #[inline]
    #[must_use]
    pub const fn is_null_safe(&self) -> bool {
        matches!(self, Call::NullSafeMethod(_))
    }

    #[inline]
    #[must_use]
    pub fn get_argument_list(&self) -> &ArgumentList<'arena> {
        match self {
            Call::Function(f) => &f.argument_list,
            Call::Method(m) => &m.argument_list,
            Call::NullSafeMethod(n) => &n.argument_list,
            Call::StaticMethod(s) => &s.argument_list,
        }
    }
}

mago_span::span_of_variants!(Call<'_>, Function, Method, NullSafeMethod, StaticMethod);

mago_span::span_of_fields!(FunctionCall<'_>, function, argument_list);

mago_span::span_of_fields!(MethodCall<'_>, object, argument_list);

mago_span::span_of_fields!(NullSafeMethodCall<'_>, object, argument_list);

mago_span::span_of_fields!(StaticMethodCall<'_>, class, argument_list);
