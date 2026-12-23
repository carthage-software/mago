use mago_names::ResolvedNames;
use mago_syntax::cst::Return;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Return<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "return".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}
