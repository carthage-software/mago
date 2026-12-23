use mago_names::ResolvedNames;
use mago_syntax::cst::Unset;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Unset<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "unset".hash(hasher);

        for value in &self.values {
            value.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}
