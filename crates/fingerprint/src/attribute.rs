use crate::FingerprintOptions;
use crate::Fingerprintable;
use mago_names::ResolvedNames;
use mago_syntax::cst::Attribute;
use mago_syntax::cst::AttributeList;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for AttributeList<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        for attribute in &self.attributes {
            attribute.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for Attribute<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "attr".hash(hasher);
        self.name.fingerprint_with_hasher(hasher, names, opts);
        self.argument_list.fingerprint_with_hasher(hasher, names, opts);
    }
}
