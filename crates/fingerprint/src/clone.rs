use mago_names::ResolvedNames;
use mago_syntax::cst::Clone;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Clone<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "clone".hash(hasher);
        self.object.fingerprint_with_hasher(hasher, names, opts);
    }
}
