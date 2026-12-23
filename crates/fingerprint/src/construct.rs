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

fingerprint_fields!(EmptyConstruct<'_>, "empty", value);

fingerprint_fields!(EvalConstruct<'_>, "eval", value);

fingerprint_fields!(IncludeConstruct<'_>, "include", value);

fingerprint_fields!(IncludeOnceConstruct<'_>, "include_once", value);

fingerprint_fields!(RequireConstruct<'_>, "require", value);

fingerprint_fields!(RequireOnceConstruct<'_>, "require_once", value);

fingerprint_fields!(PrintConstruct<'_>, "print", value);

fingerprint_fields!(ExitConstruct<'_>, "exit", arguments);

fingerprint_fields!(DieConstruct<'_>, "exit", arguments);
