use mago_span::Span;

use crate::cst::cst::type_hint::Hint;

/// Represents a function-like return type hint in PHP.
#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct FunctionLikeReturnTypeHint<'arena> {
    pub colon: Span,
    pub hint: Hint<'arena>,
}

mago_span::span_of_fields!(FunctionLikeReturnTypeHint<'_>, colon, hint);
