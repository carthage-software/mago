use mago_names::ResolvedNames;
use mago_syntax::cst::Conditional;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Conditional<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "ternary".hash(hasher);
        self.condition.fingerprint_with_hasher(hasher, names, opts);

        match &self.then {
            Some(then) => then.fingerprint_with_hasher(hasher, names, opts),
            None => "short_ternary".hash(hasher),
        }

        self.r#else.fingerprint_with_hasher(hasher, names, opts);
    }
}
