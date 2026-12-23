use mago_names::ResolvedNames;
use mago_syntax::cst::Try;
use mago_syntax::cst::TryCatchClause;
use mago_syntax::cst::TryFinallyClause;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Try<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "try".hash(hasher);
        self.block.fingerprint_with_hasher(hasher, names, opts);
        for catch_clause in &self.catch_clauses {
            catch_clause.fingerprint_with_hasher(hasher, names, opts);
        }
        self.finally_clause.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for TryCatchClause<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "catch".hash(hasher);
        self.hint.fingerprint_with_hasher(hasher, names, opts);
        self.variable.fingerprint_with_hasher(hasher, names, opts);
        self.block.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for TryFinallyClause<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "finally".hash(hasher);
        self.block.fingerprint_with_hasher(hasher, names, opts);
    }
}
