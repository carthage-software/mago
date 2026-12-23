use mago_names::ResolvedNames;
use mago_syntax::cst::Throw;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Throw<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "throw".hash(hasher);
        self.exception.fingerprint_with_hasher(hasher, names, opts);
    }
}
