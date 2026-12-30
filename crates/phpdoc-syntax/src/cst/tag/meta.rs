use mago_span::HasSpan;
use mago_span::Span;

use crate::cst::text::Text;
use crate::cst::variable::Variable;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct DeprecatedTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct FinalTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct InternalTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ApiTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ExperimentalTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PureTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ImpureTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ReadonlyTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ImmutableTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct AllowPrivateMutationTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ReadonlyAllowPrivateMutationTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MustUseTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NoNamedArgumentsTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NotDeprecatedTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct EnumInterfaceTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ConsistentConstructorTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ConsistentTemplatesTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct SealPropertiesTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NoSealPropertiesTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct SealMethodsTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NoSealMethodsTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MutationFreeTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ExternalMutationFreeTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct SuspendsFiberTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct IgnoreNullableReturnTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct IgnoreFalsableReturnTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct InheritDocTagValue<'arena> {
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TraceTagValue<'arena> {
    pub variable: Variable<'arena>,
    pub description: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PureUnlessCallableIsImpureTagValue<'arena> {
    pub parameter: Variable<'arena>,
    pub description: Option<Text<'arena>>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct GenericTagValue<'arena> {
    pub value: Text<'arena>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct InvalidTagValue<'arena> {
    pub value: Text<'arena>,
}

mago_span::span_of_fields!(DeprecatedTagValue<'_>, description);

mago_span::span_of_fields!(FinalTagValue<'_>, description);

mago_span::span_of_fields!(InternalTagValue<'_>, description);

mago_span::span_of_fields!(ApiTagValue<'_>, description);

mago_span::span_of_fields!(ExperimentalTagValue<'_>, description);

mago_span::span_of_fields!(PureTagValue<'_>, description);

mago_span::span_of_fields!(ImpureTagValue<'_>, description);

mago_span::span_of_fields!(ReadonlyTagValue<'_>, description);

mago_span::span_of_fields!(ImmutableTagValue<'_>, description);

mago_span::span_of_fields!(AllowPrivateMutationTagValue<'_>, description);

mago_span::span_of_fields!(ReadonlyAllowPrivateMutationTagValue<'_>, description);

mago_span::span_of_fields!(MustUseTagValue<'_>, description);

mago_span::span_of_fields!(NoNamedArgumentsTagValue<'_>, description);

mago_span::span_of_fields!(NotDeprecatedTagValue<'_>, description);

mago_span::span_of_fields!(EnumInterfaceTagValue<'_>, description);

mago_span::span_of_fields!(ConsistentConstructorTagValue<'_>, description);

mago_span::span_of_fields!(ConsistentTemplatesTagValue<'_>, description);

mago_span::span_of_fields!(SealPropertiesTagValue<'_>, description);

mago_span::span_of_fields!(NoSealPropertiesTagValue<'_>, description);

mago_span::span_of_fields!(SealMethodsTagValue<'_>, description);

mago_span::span_of_fields!(NoSealMethodsTagValue<'_>, description);

mago_span::span_of_fields!(MutationFreeTagValue<'_>, description);

mago_span::span_of_fields!(ExternalMutationFreeTagValue<'_>, description);

mago_span::span_of_fields!(SuspendsFiberTagValue<'_>, description);

mago_span::span_of_fields!(IgnoreNullableReturnTagValue<'_>, description);

mago_span::span_of_fields!(IgnoreFalsableReturnTagValue<'_>, description);

mago_span::span_of_fields!(InheritDocTagValue<'_>, description);

impl HasSpan for TraceTagValue<'_> {
    fn span(&self) -> Span {
        self.variable.span.join(self.description.span)
    }
}

impl HasSpan for PureUnlessCallableIsImpureTagValue<'_> {
    fn span(&self) -> Span {
        let end = self.description.as_ref().map_or_else(|| self.parameter.span(), HasSpan::span);

        self.parameter.span().join(end)
    }
}

mago_span::span_of_fields!(GenericTagValue<'_>, value);

mago_span::span_of_fields!(InvalidTagValue<'_>, value);
