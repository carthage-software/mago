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

fingerprint_variants!(ArrayElement<'_>, KeyValue, Value, Variadic, Missing);

fingerprint_fields!(KeyValueArrayElement<'_>, "key_value", key, value);

fingerprint_fields!(ValueArrayElement<'_>, "value", value);

fingerprint_fields!(VariadicArrayElement<'_>, "variadic", value);

impl Fingerprintable for MissingArrayElement {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "missing".hash(hasher);
    }
}

fingerprint_fields!(ArrayAccess<'_>, "array_access", array, index);

fingerprint_fields!(ArrayAppend<'_>, "array_append", array);
