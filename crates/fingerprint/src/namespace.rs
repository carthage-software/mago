use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::Namespace;
use mago_syntax::cst::NamespaceBody;
use mago_syntax::cst::NamespaceImplicitBody;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Namespace<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "namespace".hash(hasher);
        self.name.fingerprint_with_hasher(hasher, names, opts);
        self.body.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for NamespaceBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            NamespaceBody::Implicit(body) => body.fingerprint_with_hasher(hasher, names, opts),
            NamespaceBody::BraceDelimited(body) => body.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for NamespaceImplicitBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "namespace_implicit".hash(hasher);

        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}
