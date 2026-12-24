use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::Goto;
use mago_syntax::cst::Label;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Goto<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "goto".hash(hasher);
        crate::hash_ascii_lowercase(self.label.value, hasher);
    }
}

impl Fingerprintable for Label<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "label".hash(hasher);
        crate::hash_ascii_lowercase(self.name.value, hasher);
    }
}
