use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::Call;
use mago_syntax::cst::FunctionCall;
use mago_syntax::cst::MethodCall;
use mago_syntax::cst::NullSafeMethodCall;
use mago_syntax::cst::StaticMethodCall;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Call<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            Call::Function(call) => call.fingerprint_with_hasher(hasher, names, opts),
            Call::Method(call) => call.fingerprint_with_hasher(hasher, names, opts),
            Call::NullSafeMethod(call) => call.fingerprint_with_hasher(hasher, names, opts),
            Call::StaticMethod(call) => call.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for FunctionCall<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "fn_call".hash(hasher);
        self.function.fingerprint_with_hasher(hasher, names, opts);
        self.argument_list.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for MethodCall<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "method_call".hash(hasher);
        self.object.fingerprint_with_hasher(hasher, names, opts);
        self.method.fingerprint_with_hasher(hasher, names, opts);
        self.argument_list.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for NullSafeMethodCall<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "null_safe_method_call".hash(hasher);

        self.object.fingerprint_with_hasher(hasher, names, opts);
        self.method.fingerprint_with_hasher(hasher, names, opts);
        self.argument_list.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for StaticMethodCall<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "static_method_call".hash(hasher);
        self.class.fingerprint_with_hasher(hasher, names, opts);
        self.method.fingerprint_with_hasher(hasher, names, opts);
        self.argument_list.fingerprint_with_hasher(hasher, names, opts);
    }
}
