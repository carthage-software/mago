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

fingerprint_fields!(TryCatchClause<'_>, "catch", hint, variable, block);

fingerprint_fields!(TryFinallyClause<'_>, "finally", block);
