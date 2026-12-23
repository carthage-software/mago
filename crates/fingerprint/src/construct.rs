use mago_names::ResolvedNames;
use mago_syntax::cst::Construct;
use mago_syntax::cst::DieConstruct;
use mago_syntax::cst::EmptyConstruct;
use mago_syntax::cst::EvalConstruct;
use mago_syntax::cst::ExitConstruct;
use mago_syntax::cst::IncludeConstruct;
use mago_syntax::cst::IncludeOnceConstruct;
use mago_syntax::cst::IssetConstruct;
use mago_syntax::cst::PrintConstruct;
use mago_syntax::cst::RequireConstruct;
use mago_syntax::cst::RequireOnceConstruct;

use crate::FingerprintOptions;
use crate::Fingerprintable;
use std::hash::Hash;
use std::hash::Hasher;

impl Fingerprintable for Construct<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        use Construct::Die;
        use Construct::Empty;
        use Construct::Eval;
        use Construct::Exit;
        use Construct::Include;
        use Construct::IncludeOnce;
        use Construct::Isset;
        use Construct::Print;
        use Construct::Require;
        use Construct::RequireOnce;

        match self {
            Isset(c) => c.fingerprint_with_hasher(hasher, names, opts),
            Empty(c) => c.fingerprint_with_hasher(hasher, names, opts),
            Eval(c) => c.fingerprint_with_hasher(hasher, names, opts),
            Include(c) => c.fingerprint_with_hasher(hasher, names, opts),
            IncludeOnce(c) => c.fingerprint_with_hasher(hasher, names, opts),
            Require(c) => c.fingerprint_with_hasher(hasher, names, opts),
            RequireOnce(c) => c.fingerprint_with_hasher(hasher, names, opts),
            Print(c) => c.fingerprint_with_hasher(hasher, names, opts),
            Exit(c) => c.fingerprint_with_hasher(hasher, names, opts),
            Die(c) => c.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for IssetConstruct<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "isset".hash(hasher);
        for value in &self.values {
            value.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for EmptyConstruct<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "empty".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for EvalConstruct<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "eval".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for IncludeConstruct<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "include".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for IncludeOnceConstruct<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "include_once".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for RequireConstruct<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "require".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for RequireOnceConstruct<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "require_once".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for PrintConstruct<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "print".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for ExitConstruct<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "exit".hash(hasher);

        self.arguments.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for DieConstruct<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "exit".hash(hasher);

        self.arguments.fingerprint_with_hasher(hasher, names, opts);
    }
}
