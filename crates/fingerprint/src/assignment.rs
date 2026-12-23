use mago_names::ResolvedNames;
use mago_syntax::cst::Assignment;
use mago_syntax::cst::AssignmentOperator;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Assignment<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "assignment".hash(hasher);
        self.lhs.fingerprint_with_hasher(hasher, names, opts);
        self.operator.fingerprint_with_hasher(hasher, names, opts);
        self.rhs.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for AssignmentOperator {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        self.as_str().hash(hasher);
    }
}
