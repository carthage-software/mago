use mago_names::ResolvedNames;
use mago_syntax::cst::Static;
use mago_syntax::cst::StaticAbstractItem;
use mago_syntax::cst::StaticConcreteItem;
use mago_syntax::cst::StaticItem;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Static<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "static".hash(hasher);

        for item in &self.items {
            item.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

fingerprint_variants!(StaticItem<'_>, Abstract, Concrete);

fingerprint_fields!(StaticAbstractItem<'_>, "static_abstract", variable);

fingerprint_fields!(StaticConcreteItem<'_>, "static_concrete", variable, value);
