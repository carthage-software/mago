use mago_names::ResolvedNames;
use mago_syntax::cst::Echo;
use mago_syntax::cst::EchoTag;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Echo<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "echo".hash(hasher);

        for value in &self.values {
            value.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for EchoTag<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "echo_tag".hash(hasher);

        for value in &self.values {
            value.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}
