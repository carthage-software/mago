use mago_names::ResolvedNames;
use mago_syntax::cst::Assignment;
use mago_syntax::cst::AssignmentOperator;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

fingerprint_fields!(Assignment<'_>, "assignment", lhs, operator, rhs);

impl Fingerprintable for AssignmentOperator {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        self.as_str().hash(hasher);
    }
}
