use crate::cst::keyword::Keyword;
use crate::cst::r#type::generics::GenericParameters;
use crate::cst::r#type::generics::SingleGenericParameter;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct IntMaskType<'arena> {
    pub keyword: Keyword<'arena>,
    pub parameters: GenericParameters<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct IntMaskOfType<'arena> {
    pub keyword: Keyword<'arena>,
    pub parameter: SingleGenericParameter<'arena>,
}

mago_span::span_of_fields!(IntMaskType<'_>, keyword, parameters);

mago_span::span_of_fields!(IntMaskOfType<'_>, keyword, parameter);

impl std::fmt::Display for IntMaskType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.keyword, self.parameters)
    }
}

impl std::fmt::Display for IntMaskOfType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.keyword, self.parameter)
    }
}
