use mago_names::ResolvedNames;
use mago_syntax::cst::MaybeTypedUseItem;
use mago_syntax::cst::MixedUseItemList;
use mago_syntax::cst::TypedUseItemList;
use mago_syntax::cst::TypedUseItemSequence;
use mago_syntax::cst::Use;
use mago_syntax::cst::UseItem;
use mago_syntax::cst::UseItemAlias;
use mago_syntax::cst::UseItemSequence;
use mago_syntax::cst::UseItems;
use mago_syntax::cst::UseType;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Use<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        if !opts.include_use_statements {
            return;
        }

        "use".hash(hasher);
        self.items.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for UseItems<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            UseItems::Sequence(items) => items.fingerprint_with_hasher(hasher, names, opts),
            UseItems::TypedSequence(items) => items.fingerprint_with_hasher(hasher, names, opts),
            UseItems::TypedList(items) => items.fingerprint_with_hasher(hasher, names, opts),
            UseItems::MixedList(items) => items.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for UseType<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            UseType::Function(_) => "function".hash(hasher),
            UseType::Const(_) => "const".hash(hasher),
        }
    }
}

impl Fingerprintable for UseItemSequence<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "use_sequence".hash(hasher);
        for item in &self.items {
            item.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for TypedUseItemSequence<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "use_typed_sequence".hash(hasher);
        self.r#type.fingerprint_with_hasher(hasher, names, opts);
        for item in &self.items {
            item.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for TypedUseItemList<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "use_typed_list".hash(hasher);
        self.r#type.fingerprint_with_hasher(hasher, names, opts);
        self.namespace.fingerprint_with_hasher(hasher, names, opts);
        for item in &self.items {
            item.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for MixedUseItemList<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "use_mixed_list".hash(hasher);
        self.namespace.fingerprint_with_hasher(hasher, names, opts);
        for item in &self.items {
            item.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for MaybeTypedUseItem<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "use_maybe_typed_item".hash(hasher);
        self.r#type.fingerprint_with_hasher(hasher, names, opts);
        self.item.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for UseItem<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "use_item".hash(hasher);
        self.name.fingerprint_with_hasher(hasher, names, opts);
        self.alias.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for UseItemAlias<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "as".hash(hasher);
        self.identifier.fingerprint_with_hasher(hasher, names, opts);
    }
}
