use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::Pipe;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Pipe<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "|>".hash(hasher);
        self.input.fingerprint_with_hasher(hasher, names, opts);
        self.callable.fingerprint_with_hasher(hasher, names, opts);
    }
}
