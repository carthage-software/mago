use mago_names::ResolvedNames;
use mago_syntax::cst::Yield;
use mago_syntax::cst::YieldFrom;
use mago_syntax::cst::YieldPair;
use mago_syntax::cst::YieldValue;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Yield<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        use Yield::From;
        use Yield::Pair;
        use Yield::Value;

        match self {
            Value(y) => y.fingerprint_with_hasher(hasher, names, opts),
            Pair(y) => y.fingerprint_with_hasher(hasher, names, opts),
            From(y) => y.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for YieldValue<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "yield".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for YieldPair<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "yield_pair".hash(hasher);
        self.key.fingerprint_with_hasher(hasher, names, opts);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for YieldFrom<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "yield_from".hash(hasher);
        self.iterator.fingerprint_with_hasher(hasher, names, opts);
    }
}
