use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::Array;
use mago_syntax::cst::ArrayAccess;
use mago_syntax::cst::ArrayAppend;
use mago_syntax::cst::ArrayElement;
use mago_syntax::cst::KeyValueArrayElement;
use mago_syntax::cst::LegacyArray;
use mago_syntax::cst::List;
use mago_syntax::cst::MissingArrayElement;
use mago_syntax::cst::ValueArrayElement;
use mago_syntax::cst::VariadicArrayElement;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Array<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "array".hash(hasher);
        for element in &self.elements {
            element.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for LegacyArray<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "array".hash(hasher);
        for element in &self.elements {
            element.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for List<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "list".hash(hasher);
        for element in &self.elements {
            element.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for ArrayElement<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            ArrayElement::KeyValue(element) => element.fingerprint_with_hasher(hasher, names, opts),
            ArrayElement::Value(element) => element.fingerprint_with_hasher(hasher, names, opts),
            ArrayElement::Variadic(element) => element.fingerprint_with_hasher(hasher, names, opts),
            ArrayElement::Missing(element) => element.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for KeyValueArrayElement<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "key_value".hash(hasher);
        self.key.fingerprint_with_hasher(hasher, names, opts);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for ValueArrayElement<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "value".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for VariadicArrayElement<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "variadic".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for MissingArrayElement {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "missing".hash(hasher);
    }
}

impl Fingerprintable for ArrayAccess<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "array_access".hash(hasher);
        self.array.fingerprint_with_hasher(hasher, names, opts);
        self.index.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for ArrayAppend<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "array_append".hash(hasher);
        self.array.fingerprint_with_hasher(hasher, names, opts);
    }
}
