use mago_names::ResolvedNames;
use mago_syntax::cst::FunctionPartialApplication;
use mago_syntax::cst::MethodPartialApplication;
use mago_syntax::cst::PartialApplication;
use mago_syntax::cst::StaticMethodPartialApplication;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for PartialApplication<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            PartialApplication::Function(partial) => partial.fingerprint_with_hasher(hasher, names, opts),
            PartialApplication::Method(partial) => partial.fingerprint_with_hasher(hasher, names, opts),
            PartialApplication::StaticMethod(partial) => {
                partial.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for FunctionPartialApplication<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "fn_partial".hash(hasher);
        self.function.fingerprint_with_hasher(hasher, names, opts);
        self.argument_list.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for MethodPartialApplication<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "method_partial".hash(hasher);
        self.object.fingerprint_with_hasher(hasher, names, opts);
        self.method.fingerprint_with_hasher(hasher, names, opts);
        self.argument_list.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for StaticMethodPartialApplication<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "static_method_partial".hash(hasher);
        self.class.fingerprint_with_hasher(hasher, names, opts);
        self.method.fingerprint_with_hasher(hasher, names, opts);
        self.argument_list.fingerprint_with_hasher(hasher, names, opts);
    }
}
