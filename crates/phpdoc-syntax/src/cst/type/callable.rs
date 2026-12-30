use strum::Display;

use mago_span::HasSpan;
use mago_span::Span;
use mago_syntax_core::cst::Sequence;

use crate::cst::keyword::Keyword;
use crate::cst::r#type::Type;
use crate::cst::variable::Variable;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum CallableTypeKind {
    Callable,
    PureCallable,
    Closure,
    PureClosure,
    StaticClosure,
    StaticPureClosure,
    CallableObject,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct CallableType<'arena> {
    pub kind: CallableTypeKind,
    pub keyword: Keyword<'arena>,
    pub specification: Option<CallableTypeSpecification<'arena>>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct CallableTypeSpecification<'arena> {
    pub parameters: CallableTypeParameters<'arena>,
    pub return_type: Option<CallableTypeReturnType<'arena>>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct CallableTypeParameters<'arena> {
    pub left_parenthesis: Span,
    pub entries: Sequence<'arena, CallableTypeParameter<'arena>>,
    pub right_parenthesis: Span,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct CallableTypeParameter<'arena> {
    pub parameter_type: Option<Type<'arena>>,
    pub ampersand: Option<Span>,
    pub equals: Option<Span>,
    pub ellipsis: Option<Span>,
    pub variable: Option<Variable<'arena>>,
    /// The `=` written after the parameter name (`string $y=`).
    pub trailing_equals: Option<Span>,
    pub comma: Option<Span>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct CallableTypeReturnType<'arena> {
    pub colon: Span,
    pub return_type: &'arena Type<'arena>,
}

impl CallableTypeKind {
    #[inline]
    #[must_use]
    pub fn is_pure(&self) -> bool {
        matches!(
            self,
            CallableTypeKind::PureCallable | CallableTypeKind::PureClosure | CallableTypeKind::StaticPureClosure
        )
    }

    #[inline]
    #[must_use]
    pub fn is_closure(&self) -> bool {
        matches!(self, CallableTypeKind::Closure | CallableTypeKind::PureClosure) || self.is_static()
    }

    #[inline]
    #[must_use]
    pub fn is_static(&self) -> bool {
        matches!(self, CallableTypeKind::StaticClosure | CallableTypeKind::StaticPureClosure)
    }
}

impl CallableTypeParameter<'_> {
    #[inline]
    #[must_use]
    pub const fn is_variadic(&self) -> bool {
        self.ellipsis.is_some()
    }

    #[inline]
    #[must_use]
    pub const fn is_optional(&self) -> bool {
        self.equals.is_some() || self.trailing_equals.is_some()
    }

    #[inline]
    #[must_use]
    pub const fn is_by_reference(&self) -> bool {
        self.ampersand.is_some()
    }
}

impl HasSpan for CallableType<'_> {
    fn span(&self) -> Span {
        match &self.specification {
            Some(specification) => self.keyword.span.join(specification.span()),
            None => self.keyword.span,
        }
    }
}

impl HasSpan for CallableTypeSpecification<'_> {
    fn span(&self) -> Span {
        match &self.return_type {
            Some(return_type) => self.parameters.span().join(return_type.span()),
            None => self.parameters.span(),
        }
    }
}

mago_span::span_of_fields!(CallableTypeParameters<'_>, left_parenthesis, right_parenthesis);

impl HasSpan for CallableTypeParameter<'_> {
    fn span(&self) -> Span {
        let start = match &self.parameter_type {
            Some(parameter_type) => parameter_type.span(),
            None => self
                .ampersand
                .or(self.equals)
                .or(self.ellipsis)
                .or(self.variable.as_ref().map(mago_span::HasSpan::span))
                .or(self.comma)
                .unwrap_or_else(Span::zero),
        };

        let end = self
            .comma
            .or(self.trailing_equals)
            .or(self.variable.as_ref().map(mago_span::HasSpan::span))
            .or(self.ellipsis)
            .or(self.equals)
            .or(self.ampersand)
            .unwrap_or(start);

        start.join(end)
    }
}

mago_span::span_of_fields!(CallableTypeReturnType<'_>, colon, return_type);

impl std::fmt::Display for CallableTypeReturnType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, ": {}", self.return_type)
    }
}

impl std::fmt::Display for CallableTypeParameter<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(parameter_type) = &self.parameter_type {
            write!(f, "{parameter_type}")?;
        }

        if self.ampersand.is_some() {
            write!(f, " &")?;
        }

        if self.equals.is_some() {
            write!(f, "=")?;
        } else if self.ellipsis.is_some() {
            write!(f, "...")?;
        }

        if let Some(variable) = &self.variable {
            write!(f, " {variable}")?;
        }

        if self.trailing_equals.is_some() {
            write!(f, "=")?;
        }

        Ok(())
    }
}

impl std::fmt::Display for CallableTypeParameters<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "(")?;
        for (i, entry) in self.entries.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{entry}")?;
        }
        write!(f, ")")?;
        Ok(())
    }
}

impl std::fmt::Display for CallableTypeSpecification<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.parameters)?;
        if let Some(return_type) = &self.return_type {
            write!(f, "{return_type}")?;
        }
        Ok(())
    }
}

impl std::fmt::Display for CallableType<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.keyword)?;
        if let Some(specification) = &self.specification {
            write!(f, "{specification}")?;
        }
        Ok(())
    }
}
