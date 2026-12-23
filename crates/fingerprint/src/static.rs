use mago_names::ResolvedNames;
use mago_syntax::cst::Static;
use mago_syntax::cst::StaticAbstractItem;
use mago_syntax::cst::StaticConcreteItem;
use mago_syntax::cst::StaticItem;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Static<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "static".hash(hasher);

        for item in &self.items {
            item.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for StaticItem<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            StaticItem::Abstract(item) => item.fingerprint_with_hasher(hasher, names, opts),
            StaticItem::Concrete(item) => item.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for StaticAbstractItem<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "static_abstract".hash(hasher);
        self.variable.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for StaticConcreteItem<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "static_concrete".hash(hasher);
        self.variable.fingerprint_with_hasher(hasher, names, opts);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}
