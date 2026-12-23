use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::Hint;
use mago_syntax::cst::IntersectionHint;
use mago_syntax::cst::NullableHint;
use mago_syntax::cst::ParenthesizedHint;
use mago_syntax::cst::UnionHint;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Hint<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            Hint::Identifier(id) => {
                id.fingerprint_with_hasher(hasher, names, opts);
            }
            Hint::Parenthesized(p) => p.fingerprint_with_hasher(hasher, names, opts),
            Hint::Nullable(n) => n.fingerprint_with_hasher(hasher, names, opts),
            Hint::Union(u) => u.fingerprint_with_hasher(hasher, names, opts),
            Hint::Intersection(i) => i.fingerprint_with_hasher(hasher, names, opts),
            Hint::Null(_) => "null".hash(hasher),
            Hint::True(_) => "true".hash(hasher),
            Hint::False(_) => "false".hash(hasher),
            Hint::Array(_) => "array".hash(hasher),
            Hint::Callable(_) => "callable".hash(hasher),
            Hint::Static(_) => "static".hash(hasher),
            Hint::Self_(_) => "self".hash(hasher),
            Hint::Parent(_) => "parent".hash(hasher),
            Hint::Void(_) => "void".hash(hasher),
            Hint::Never(_) => "never".hash(hasher),
            Hint::Float(_) => "float".hash(hasher),
            Hint::Bool(_) => "bool".hash(hasher),
            Hint::Integer(_) => "int".hash(hasher),
            Hint::String(_) => "string".hash(hasher),
            Hint::Object(_) => "object".hash(hasher),
            Hint::Mixed(_) => "mixed".hash(hasher),
            Hint::Iterable(_) => "iterable".hash(hasher),
        }
    }
}

impl Fingerprintable for ParenthesizedHint<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        self.hint.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for NullableHint<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "nullable".hash(hasher);
        self.hint.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for UnionHint<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "union".hash(hasher);
        self.left.fingerprint_with_hasher(hasher, names, opts);
        self.right.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for IntersectionHint<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "intersection".hash(hasher);
        self.left.fingerprint_with_hasher(hasher, names, opts);
        self.right.fingerprint_with_hasher(hasher, names, opts);
    }
}
