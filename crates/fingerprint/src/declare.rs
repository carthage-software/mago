use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::Declare;
use mago_syntax::cst::DeclareBody;
use mago_syntax::cst::DeclareColonDelimitedBody;
use mago_syntax::cst::DeclareItem;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Declare<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "declare".hash(hasher);

        for item in &self.items {
            item.fingerprint_with_hasher(hasher, names, opts);
        }

        self.body.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for DeclareItem<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "declare_item".hash(hasher);
        crate::hash_ascii_lowercase(self.name.value, hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for DeclareBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            DeclareBody::Statement(statement) => {
                "declare_statement".hash(hasher);
                statement.fingerprint_with_hasher(hasher, names, opts);
            }
            DeclareBody::ColonDelimited(body) => {
                body.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for DeclareColonDelimitedBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "declare_colon_delimited".hash(hasher);

        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}
