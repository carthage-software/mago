use mago_names::ResolvedNames;
use mago_syntax::cst::HaltCompiler;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for HaltCompiler<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "halt_compiler".hash(hasher);
    }
}
