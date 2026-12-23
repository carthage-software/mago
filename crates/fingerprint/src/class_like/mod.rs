use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_span::HasSpan;
use mago_syntax::comments::docblock::PrecedingDocblocks;
use mago_syntax::cst::AnonymousClass;
use mago_syntax::cst::Class;
use mago_syntax::cst::ClassLikeConstant;
use mago_syntax::cst::ClassLikeConstantItem;
use mago_syntax::cst::ClassLikeMember;
use mago_syntax::cst::Enum;
use mago_syntax::cst::EnumBackingTypeHint;
use mago_syntax::cst::EnumCase;
use mago_syntax::cst::EnumCaseItem;
use mago_syntax::cst::Extends;
use mago_syntax::cst::HookedProperty;
use mago_syntax::cst::Implements;
use mago_syntax::cst::Interface;
use mago_syntax::cst::Method;
use mago_syntax::cst::MethodBody;
use mago_syntax::cst::PlainProperty;
use mago_syntax::cst::Property;
use mago_syntax::cst::PropertyHook;
use mago_syntax::cst::PropertyHookBody;
use mago_syntax::cst::PropertyHookConcreteBody;
use mago_syntax::cst::PropertyHookList;
use mago_syntax::cst::PropertyItem;
use mago_syntax::cst::Trait;
use mago_syntax::cst::TraitUse;
use mago_syntax::cst::TraitUseAbsoluteMethodReference;
use mago_syntax::cst::TraitUseAdaptation;
use mago_syntax::cst::TraitUseMethodReference;
use mago_syntax::cst::TraitUseSpecification;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use crate::modifier::fingerprint_modifiers;

impl Fingerprintable for AnonymousClass<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "anon_class".hash(hasher);
        for attribute_list in &self.attribute_lists {
            attribute_list.fingerprint_with_hasher(hasher, names, opts);
        }

        fingerprint_modifiers(self.modifiers.iter(), hasher);
        self.argument_list.fingerprint_with_hasher(hasher, names, opts);
        self.extends.fingerprint_with_hasher(hasher, names, opts);
        self.implements.fingerprint_with_hasher(hasher, names, opts);
        for member in &self.members {
            member.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for Extends<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "extends".hash(hasher);
        for type_name in &self.types {
            type_name.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for Implements<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "implements".hash(hasher);
        for type_name in &self.types {
            type_name.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for ClassLikeMember<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            ClassLikeMember::TraitUse(trait_use) => {
                trait_use.fingerprint_with_hasher(hasher, names, opts);
            }
            ClassLikeMember::Constant(constant) => {
                constant.fingerprint_with_hasher(hasher, names, opts);
            }
            ClassLikeMember::Property(property) => {
                property.fingerprint_with_hasher(hasher, names, opts);
            }
            ClassLikeMember::EnumCase(enum_case) => {
                enum_case.fingerprint_with_hasher(hasher, names, opts);
            }
            ClassLikeMember::Method(method) => {
                method.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for TraitUse<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "trait_use".hash(hasher);
        for trait_name in &self.trait_names {
            trait_name.fingerprint_with_hasher(hasher, names, opts);
        }
        self.specification.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for TraitUseSpecification<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            TraitUseSpecification::Abstract(spec) => {
                "trait_use_abstract".hash(hasher);
                spec.0.fingerprint_with_hasher(hasher, names, opts);
            }
            TraitUseSpecification::Concrete(spec) => {
                "trait_use_concrete".hash(hasher);
                for adaptation in &spec.adaptations {
                    adaptation.fingerprint_with_hasher(hasher, names, opts);
                }
            }
        }
    }
}

impl Fingerprintable for TraitUseAdaptation<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            TraitUseAdaptation::Precedence(adaptation) => {
                "precedence".hash(hasher);
                adaptation.method_reference.fingerprint_with_hasher(hasher, names, opts);
                for trait_name in &adaptation.trait_names {
                    trait_name.fingerprint_with_hasher(hasher, names, opts);
                }
                adaptation.terminator.fingerprint_with_hasher(hasher, names, opts);
            }
            TraitUseAdaptation::Alias(adaptation) => {
                "alias".hash(hasher);
                adaptation.method_reference.fingerprint_with_hasher(hasher, names, opts);
                adaptation.modifier.fingerprint_with_hasher(hasher, names, opts);
                adaptation.alias.fingerprint_with_hasher(hasher, names, opts);
                adaptation.terminator.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for TraitUseMethodReference<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            TraitUseMethodReference::Identifier(id) => {
                "method_ref_id".hash(hasher);
                id.fingerprint_with_hasher(hasher, names, opts);
            }
            TraitUseMethodReference::Absolute(abs) => {
                "method_ref_abs".hash(hasher);
                abs.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for TraitUseAbsoluteMethodReference<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        self.trait_name.fingerprint_with_hasher(hasher, names, opts);
        self.method_name.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for ClassLikeConstant<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "class_const".hash(hasher);
        for attribute_list in &self.attribute_lists {
            attribute_list.fingerprint_with_hasher(hasher, names, opts);
        }

        fingerprint_modifiers(self.modifiers.iter(), hasher);
        self.hint.fingerprint_with_hasher(hasher, names, opts);
        for item in &self.items {
            item.fingerprint_with_hasher(hasher, names, opts);
        }
        self.terminator.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for ClassLikeConstantItem<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "const_item".hash(hasher);
        self.name.fingerprint_with_hasher(hasher, names, opts);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for Property<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            Property::Plain(plain) => {
                "property_plain".hash(hasher);
                plain.fingerprint_with_hasher(hasher, names, opts);
            }
            Property::Hooked(hooked) => {
                "property_hooked".hash(hasher);
                hooked.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for PlainProperty<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        for attribute_list in &self.attribute_lists {
            attribute_list.fingerprint_with_hasher(hasher, names, opts);
        }

        fingerprint_modifiers(self.modifiers.iter(), hasher);
        self.var.is_some().hash(hasher);
        self.hint.fingerprint_with_hasher(hasher, names, opts);
        for item in &self.items {
            item.fingerprint_with_hasher(hasher, names, opts);
        }
        self.terminator.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for HookedProperty<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        for attribute_list in &self.attribute_lists {
            attribute_list.fingerprint_with_hasher(hasher, names, opts);
        }

        fingerprint_modifiers(self.modifiers.iter(), hasher);
        self.var.is_some().hash(hasher);
        self.hint.fingerprint_with_hasher(hasher, names, opts);
        self.item.fingerprint_with_hasher(hasher, names, opts);
        self.hook_list.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for PropertyItem<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            PropertyItem::Abstract(item) => {
                "prop_item_abstract".hash(hasher);
                item.variable.fingerprint_with_hasher(hasher, names, opts);
            }
            PropertyItem::Concrete(item) => {
                "prop_item_concrete".hash(hasher);
                item.variable.fingerprint_with_hasher(hasher, names, opts);
                item.value.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for PropertyHookList<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "hook_list".hash(hasher);
        for hook in &self.hooks {
            hook.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for PropertyHook<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "hook".hash(hasher);
        for attribute_list in &self.attribute_lists {
            attribute_list.fingerprint_with_hasher(hasher, names, opts);
        }

        fingerprint_modifiers(self.modifiers.iter(), hasher);
        if self.ampersand.is_some() {
            "by_ref".hash(hasher);
        }
        self.name.fingerprint_with_hasher(hasher, names, opts);
        self.parameter_list.fingerprint_with_hasher(hasher, names, opts);
        self.body.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for PropertyHookBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            PropertyHookBody::Abstract(_) => {
                "hook_body_abstract".hash(hasher);
            }
            PropertyHookBody::Concrete(body) => {
                "hook_body_concrete".hash(hasher);
                body.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for PropertyHookConcreteBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            PropertyHookConcreteBody::Block(block) => {
                "hook_block".hash(hasher);
                block.fingerprint_with_hasher(hasher, names, opts);
            }
            PropertyHookConcreteBody::Expression(expr) => {
                "hook_expr".hash(hasher);
                expr.expression.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for EnumCase<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "enum_case".hash(hasher);
        for attribute_list in &self.attribute_lists {
            attribute_list.fingerprint_with_hasher(hasher, names, opts);
        }
        self.item.fingerprint_with_hasher(hasher, names, opts);
        self.terminator.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for EnumCaseItem<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            EnumCaseItem::Unit(item) => {
                "enum_case_unit".hash(hasher);
                item.name.fingerprint_with_hasher(hasher, names, opts);
            }
            EnumCaseItem::Backed(item) => {
                "enum_case_backed".hash(hasher);
                item.name.fingerprint_with_hasher(hasher, names, opts);
                item.value.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for Method<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        if let Some(trivia) = opts.trivia_context {
            for t in PrecedingDocblocks::new(trivia, self.span().start.offset)
                .important_only(opts.important_comment_patterns)
            {
                t.value.hash(hasher);
            }
        }
        "method".hash(hasher);
        for attribute_list in &self.attribute_lists {
            attribute_list.fingerprint_with_hasher(hasher, names, opts);
        }

        fingerprint_modifiers(self.modifiers.iter(), hasher);
        if self.ampersand.is_some() {
            "by_ref".hash(hasher);
        }
        self.name.fingerprint_with_hasher(hasher, names, opts);
        self.parameter_list.fingerprint_with_hasher(hasher, names, opts);
        self.return_type_hint.fingerprint_with_hasher(hasher, names, opts);

        if !opts.signature_only {
            self.body.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for MethodBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            MethodBody::Abstract(_) => {
                "method_abstract".hash(hasher);
            }
            MethodBody::Concrete(block) => {
                "method_concrete".hash(hasher);
                block.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for Class<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        if let Some(trivia) = opts.trivia_context {
            for t in PrecedingDocblocks::new(trivia, self.span().start.offset)
                .important_only(opts.important_comment_patterns)
            {
                t.value.hash(hasher);
            }
        }
        "class".hash(hasher);
        for attribute_list in &self.attribute_lists {
            attribute_list.fingerprint_with_hasher(hasher, names, opts);
        }

        fingerprint_modifiers(self.modifiers.iter(), hasher);
        self.name.fingerprint_with_hasher(hasher, names, opts);
        self.extends.fingerprint_with_hasher(hasher, names, opts);
        self.implements.fingerprint_with_hasher(hasher, names, opts);
        for member in &self.members {
            member.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for Interface<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        if let Some(trivia) = opts.trivia_context {
            for t in PrecedingDocblocks::new(trivia, self.span().start.offset)
                .important_only(opts.important_comment_patterns)
            {
                t.value.hash(hasher);
            }
        }
        "interface".hash(hasher);
        for attribute_list in &self.attribute_lists {
            attribute_list.fingerprint_with_hasher(hasher, names, opts);
        }
        self.name.fingerprint_with_hasher(hasher, names, opts);
        self.extends.fingerprint_with_hasher(hasher, names, opts);
        for member in &self.members {
            member.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for Trait<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        if let Some(trivia) = opts.trivia_context {
            for t in PrecedingDocblocks::new(trivia, self.span().start.offset)
                .important_only(opts.important_comment_patterns)
            {
                t.value.hash(hasher);
            }
        }
        "trait".hash(hasher);
        for attribute_list in &self.attribute_lists {
            attribute_list.fingerprint_with_hasher(hasher, names, opts);
        }
        self.name.fingerprint_with_hasher(hasher, names, opts);
        for member in &self.members {
            member.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for Enum<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        if let Some(trivia) = opts.trivia_context {
            for t in PrecedingDocblocks::new(trivia, self.span().start.offset)
                .important_only(opts.important_comment_patterns)
            {
                t.value.hash(hasher);
            }
        }
        "enum".hash(hasher);
        for attribute_list in &self.attribute_lists {
            attribute_list.fingerprint_with_hasher(hasher, names, opts);
        }
        self.name.fingerprint_with_hasher(hasher, names, opts);
        self.backing_type_hint.fingerprint_with_hasher(hasher, names, opts);
        self.implements.fingerprint_with_hasher(hasher, names, opts);
        for member in &self.members {
            member.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for EnumBackingTypeHint<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "enum_backing_type".hash(hasher);
        self.hint.fingerprint_with_hasher(hasher, names, opts);
    }
}
