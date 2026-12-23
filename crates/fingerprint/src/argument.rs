use mago_names::ResolvedNames;
use mago_syntax::cst::Argument;
use mago_syntax::cst::ArgumentList;
use mago_syntax::cst::NamedArgument;
use mago_syntax::cst::NamedPlaceholderArgument;
use mago_syntax::cst::PartialArgument;
use mago_syntax::cst::PartialArgumentList;
use mago_syntax::cst::PlaceholderArgument;
use mago_syntax::cst::PositionalArgument;
use mago_syntax::cst::VariadicPlaceholderArgument;

use crate::FingerprintOptions;
use crate::Fingerprintable;

use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for ArgumentList<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        if self.arguments.is_empty() {
            return;
        }

        "args".hash(hasher);
        for argument in &self.arguments {
            argument.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for Argument<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            Argument::Positional(arg) => arg.fingerprint_with_hasher(hasher, names, opts),
            Argument::Named(arg) => arg.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for PositionalArgument<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "pos_arg".hash(hasher);
        self.ellipsis.is_some().hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for NamedArgument<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "named_arg".hash(hasher);
        self.name.fingerprint_with_hasher(hasher, names, opts);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for PartialArgumentList<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        if self.arguments.is_empty() {
            return;
        }

        "partial_args".hash(hasher);
        for argument in &self.arguments {
            argument.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for PartialArgument<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            PartialArgument::Positional(arg) => arg.fingerprint_with_hasher(hasher, names, opts),
            PartialArgument::Named(arg) => arg.fingerprint_with_hasher(hasher, names, opts),
            PartialArgument::Placeholder(placeholder) => {
                placeholder.fingerprint_with_hasher(hasher, names, opts);
            }
            PartialArgument::VariadicPlaceholder(placeholder) => {
                placeholder.fingerprint_with_hasher(hasher, names, opts);
            }
            PartialArgument::NamedPlaceholder(placeholder) => {
                placeholder.fingerprint_with_hasher(hasher, names, opts);
            }
        }
    }
}

impl Fingerprintable for PlaceholderArgument {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "placeholder".hash(hasher);
    }
}

impl Fingerprintable for VariadicPlaceholderArgument {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "variadic_placeholder".hash(hasher);
    }
}

impl Fingerprintable for NamedPlaceholderArgument<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "named_placeholder".hash(hasher);
        self.name.fingerprint_with_hasher(hasher, names, opts);
    }
}
