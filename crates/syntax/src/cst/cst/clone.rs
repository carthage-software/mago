use crate::cst::cst::expression::Expression;
use crate::cst::cst::keyword::Keyword;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Clone<'arena> {
    pub clone: Keyword<'arena>,
    pub object: &'arena Expression<'arena>,
}

mago_span::span_of_fields!(Clone<'_>, clone, object);
