use crate::cst::keyword::Keyword;
use crate::cst::r#type::generics::SingleGenericParameter;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct KeyOfType<'arena> {
    pub keyword: Keyword<'arena>,
    pub parameter: SingleGenericParameter<'arena>,
}

mago_span::span_of_fields!(KeyOfType<'_>, keyword, parameter);

impl std::fmt::Display for KeyOfType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.keyword, self.parameter)
    }
}
