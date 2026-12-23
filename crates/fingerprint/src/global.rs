use mago_names::ResolvedNames;
use mago_syntax::cst::Global;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Global<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "global".hash(hasher);

        for variable in &self.variables {
            variable.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}
