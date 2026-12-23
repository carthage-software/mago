use mago_names::ResolvedNames;
use mago_syntax::cst::ClosingTag;
use mago_syntax::cst::FullOpeningTag;
use mago_syntax::cst::OpeningTag;
use mago_syntax::cst::ShortOpeningTag;
use std::hash::Hasher;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for OpeningTag<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            OpeningTag::Full(tag) => tag.fingerprint_with_hasher(hasher, names, opts),
            OpeningTag::Short(tag) => tag.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for FullOpeningTag<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, _hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        // Opening tags do not contribute to the fingerprint
    }
}

impl Fingerprintable for ShortOpeningTag {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, _hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        // Opening tags do not contribute to the fingerprint
    }
}

impl Fingerprintable for ClosingTag {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, _hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        // Closing tags do not contribute to the fingerprint
    }
}
