use mago_names::ResolvedNames;
use mago_syntax::cst::FunctionPartialApplication;
use mago_syntax::cst::MethodPartialApplication;
use mago_syntax::cst::PartialApplication;
use mago_syntax::cst::StaticMethodPartialApplication;

use crate::FingerprintOptions;
use crate::Fingerprintable;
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

fingerprint_fields!(FunctionPartialApplication<'_>, "fn_partial", function, argument_list);

fingerprint_fields!(MethodPartialApplication<'_>, "method_partial", object, method, argument_list);

fingerprint_fields!(StaticMethodPartialApplication<'_>, "static_method_partial", class, method, argument_list);
