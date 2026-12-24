use crate::cst::keyword::Keyword;
use crate::cst::r#type::generics::GenericParameters;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TemplateTypeType<'arena> {
    pub keyword: Keyword<'arena>,
    pub parameters: GenericParameters<'arena>,
}

mago_span::span_of_fields!(TemplateTypeType<'_>, keyword, parameters);

impl std::fmt::Display for TemplateTypeType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.keyword, self.parameters)
    }
}
