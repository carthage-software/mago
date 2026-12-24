use mago_names::ResolvedNames;
use mago_syntax::cst::Block;
use std::hash::Hasher;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Block<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}
