use strum::Display;

use crate::cst::keyword::Keyword;
use crate::cst::r#type::generics::SingleGenericParameter;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum PropertiesOfFilter {
    All,
    Public,
    Protected,
    Private,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PropertiesOfType<'arena> {
    pub filter: PropertiesOfFilter,
    pub keyword: Keyword<'arena>,
    pub parameter: SingleGenericParameter<'arena>,
}

mago_span::span_of_fields!(PropertiesOfType<'_>, keyword, parameter);

impl std::fmt::Display for PropertiesOfType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.keyword, self.parameter)
    }
}
