use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::Constant;
use mago_syntax::cst::ConstantItem;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Constant<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "const_stmt".hash(hasher);
        for attr_list in &self.attribute_lists {
            attr_list.fingerprint_with_hasher(hasher, names, opts);
        }
        for item in &self.items {
            item.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for ConstantItem<'_> {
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
