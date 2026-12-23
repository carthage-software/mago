use strum::Display;

use mago_span::HasSpan;
use mago_span::Span;

use crate::cst::cst::identifier::Identifier;
use crate::cst::cst::identifier::LocalIdentifier;
use crate::cst::cst::keyword::Keyword;
use crate::cst::cst::modifier::Modifier;
use crate::cst::cst::terminator::Terminator;
use crate::cst::sequence::Sequence;
use crate::cst::sequence::TokenSeparatedSequence;

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TraitUse<'arena> {
    pub r#use: Keyword<'arena>,
    pub trait_names: TokenSeparatedSequence<'arena, Identifier<'arena>>,
    pub specification: TraitUseSpecification<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum TraitUseSpecification<'arena> {
    Abstract(TraitUseAbstractSpecification<'arena>),
    Concrete(TraitUseConcreteSpecification<'arena>),
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TraitUseAbstractSpecification<'arena>(pub Terminator<'arena>);

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TraitUseConcreteSpecification<'arena> {
    pub left_brace: Span,
    pub adaptations: Sequence<'arena, TraitUseAdaptation<'arena>>,
    pub right_brace: Span,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum TraitUseAdaptation<'arena> {
    Precedence(TraitUsePrecedenceAdaptation<'arena>),
    Alias(TraitUseAliasAdaptation<'arena>),
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TraitUsePrecedenceAdaptation<'arena> {
    pub method_reference: TraitUseAbsoluteMethodReference<'arena>,
    pub insteadof: Keyword<'arena>,
    pub trait_names: TokenSeparatedSequence<'arena, Identifier<'arena>>,
    pub terminator: Terminator<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TraitUseAliasAdaptation<'arena> {
    pub method_reference: TraitUseMethodReference<'arena>,
    pub r#as: Keyword<'arena>,
    pub modifier: Option<Modifier<'arena>>,
    pub alias: Option<LocalIdentifier<'arena>>,
    pub terminator: Terminator<'arena>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord, Display)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "value"))]
pub enum TraitUseMethodReference<'arena> {
    Identifier(LocalIdentifier<'arena>),
    Absolute(TraitUseAbsoluteMethodReference<'arena>),
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TraitUseAbsoluteMethodReference<'arena> {
    pub trait_name: Identifier<'arena>,
    pub double_colon: Span,
    pub method_name: LocalIdentifier<'arena>,
}

impl HasSpan for TraitUse<'_> {
    fn span(&self) -> Span {
        Span::between(self.r#use.span(), self.specification.span())
    }
}

mago_span::span_of_variants!(TraitUseSpecification<'_>, Abstract, Concrete);

mago_span::span_of_fields!(TraitUseAbstractSpecification<'_>, 0);

mago_span::span_of_fields!(TraitUseConcreteSpecification<'_>, left_brace, right_brace);

mago_span::span_of_variants!(TraitUseAdaptation<'_>, Precedence, Alias);

mago_span::span_of_fields!(TraitUsePrecedenceAdaptation<'_>, method_reference, terminator);

mago_span::span_of_fields!(TraitUseAliasAdaptation<'_>, method_reference, terminator);

mago_span::span_of_variants!(TraitUseMethodReference<'_>, Identifier, Absolute);

mago_span::span_of_fields!(TraitUseAbsoluteMethodReference<'_>, trait_name, method_name);
