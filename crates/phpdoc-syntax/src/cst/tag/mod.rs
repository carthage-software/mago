use mago_span::Span;

use crate::cst::identifier::Identifier;

pub use crate::cst::tag::assert::*;
pub use crate::cst::tag::inheritance::*;
pub use crate::cst::tag::meta::*;
pub use crate::cst::tag::method::*;
pub use crate::cst::tag::param::*;
pub use crate::cst::tag::property::*;
pub use crate::cst::tag::template::*;
pub use crate::cst::tag::type_alias::*;
pub use crate::cst::tag::value::*;
pub use crate::cst::tag::vendor::*;
pub use crate::cst::tag::where_clause::*;

pub mod assert;
pub mod inheritance;
pub mod meta;
pub mod method;
pub mod param;
pub mod property;
pub mod template;
pub mod type_alias;
pub mod value;
pub mod vendor;
pub mod where_clause;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Tag<'arena> {
    pub at: Span,
    pub name: Identifier<'arena>,
    pub vendor: Option<TagVendor>,
    pub value: TagValue<'arena>,
}

mago_span::span_of_fields!(Tag<'_>, at, value);

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "kind", content = "value"))]
pub enum TagValue<'arena> {
    Param(ParamTagValue<'arena>),
    TypelessParam(TypelessParamTagValue<'arena>),
    ParamOut(ParamOutTagValue<'arena>),
    ParamClosureThis(ParamClosureThisTagValue<'arena>),
    ParamImmediatelyInvokedCallable(ParamImmediatelyInvokedCallableTagValue<'arena>),
    ParamLaterInvokedCallable(ParamLaterInvokedCallableTagValue<'arena>),
    Return(ReturnTagValue<'arena>),
    RealReturn(ReturnTagValue<'arena>),
    Var(VarTagValue<'arena>),
    Throws(ThrowsTagValue<'arena>),
    Mixin(MixinTagValue<'arena>),
    Yield(YieldTagValue<'arena>),
    SelfOut(SelfOutTagValue<'arena>),
    Template(TemplateTagValue<'arena>),
    Extends(ExtendsTagValue<'arena>),
    Implements(ImplementsTagValue<'arena>),
    Use(UseTagValue<'arena>),
    RequireExtends(RequireExtendsTagValue<'arena>),
    RequireImplements(RequireImplementsTagValue<'arena>),
    Sealed(SealedTagValue<'arena>),
    Inheritors(InheritorsTagValue<'arena>),
    Method(MethodTagValue<'arena>),
    Property(PropertyTagValue<'arena>),
    PropertyRead(PropertyTagValue<'arena>),
    PropertyWrite(PropertyTagValue<'arena>),
    Assert(AssertTagValue<'arena>),
    AssertIfTrue(AssertTagValue<'arena>),
    AssertIfFalse(AssertTagValue<'arena>),
    Where(WhereTagValue<'arena>),
    Deprecated(DeprecatedTagValue<'arena>),
    Final(FinalTagValue<'arena>),
    Internal(InternalTagValue<'arena>),
    Api(ApiTagValue<'arena>),
    Experimental(ExperimentalTagValue<'arena>),
    Pure(PureTagValue<'arena>),
    Impure(ImpureTagValue<'arena>),
    Readonly(ReadonlyTagValue<'arena>),
    Immutable(ImmutableTagValue<'arena>),
    AllowPrivateMutation(AllowPrivateMutationTagValue<'arena>),
    ReadonlyAllowPrivateMutation(ReadonlyAllowPrivateMutationTagValue<'arena>),
    MustUse(MustUseTagValue<'arena>),
    NoNamedArguments(NoNamedArgumentsTagValue<'arena>),
    NotDeprecated(NotDeprecatedTagValue<'arena>),
    EnumInterface(EnumInterfaceTagValue<'arena>),
    ConsistentConstructor(ConsistentConstructorTagValue<'arena>),
    ConsistentTemplates(ConsistentTemplatesTagValue<'arena>),
    SealProperties(SealPropertiesTagValue<'arena>),
    NoSealProperties(NoSealPropertiesTagValue<'arena>),
    SealMethods(SealMethodsTagValue<'arena>),
    NoSealMethods(NoSealMethodsTagValue<'arena>),
    MutationFree(MutationFreeTagValue<'arena>),
    ExternalMutationFree(ExternalMutationFreeTagValue<'arena>),
    SuspendsFiber(SuspendsFiberTagValue<'arena>),
    IgnoreNullableReturn(IgnoreNullableReturnTagValue<'arena>),
    IgnoreFalsableReturn(IgnoreFalsableReturnTagValue<'arena>),
    InheritDoc(InheritDocTagValue<'arena>),
    Trace(TraceTagValue<'arena>),
    TypeAlias(TypeAliasTagValue<'arena>),
    TypeAliasImport(TypeAliasImportTagValue<'arena>),
    PureUnlessCallableIsImpure(PureUnlessCallableIsImpureTagValue<'arena>),
    Generic(GenericTagValue<'arena>),
    Invalid(InvalidTagValue<'arena>),
}

mago_span::span_of_variants!(
    TagValue<'_>,
    Param,
    TypelessParam,
    ParamOut,
    ParamClosureThis,
    ParamImmediatelyInvokedCallable,
    ParamLaterInvokedCallable,
    Return,
    RealReturn,
    Var,
    Throws,
    Mixin,
    Yield,
    SelfOut,
    Template,
    Extends,
    Implements,
    Use,
    RequireExtends,
    RequireImplements,
    Sealed,
    Inheritors,
    Method,
    Property,
    PropertyRead,
    PropertyWrite,
    Assert,
    AssertIfTrue,
    AssertIfFalse,
    Where,
    Deprecated,
    Final,
    Internal,
    Api,
    Experimental,
    Pure,
    Impure,
    Readonly,
    Immutable,
    AllowPrivateMutation,
    ReadonlyAllowPrivateMutation,
    MustUse,
    NoNamedArguments,
    NotDeprecated,
    EnumInterface,
    ConsistentConstructor,
    ConsistentTemplates,
    SealProperties,
    NoSealProperties,
    SealMethods,
    NoSealMethods,
    MutationFree,
    ExternalMutationFree,
    SuspendsFiber,
    IgnoreNullableReturn,
    IgnoreFalsableReturn,
    InheritDoc,
    Trace,
    TypeAlias,
    TypeAliasImport,
    PureUnlessCallableIsImpure,
    Generic,
    Invalid
);
