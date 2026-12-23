use mago_names::ResolvedNames;
use mago_syntax::cst::Instantiation;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Instantiation<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "new".hash(hasher);
        self.class.fingerprint_with_hasher(hasher, names, opts);
        self.argument_list.fingerprint_with_hasher(hasher, names, opts);
    }
}
