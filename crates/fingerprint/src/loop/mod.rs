use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::Break;
use mago_syntax::cst::Continue;
use mago_syntax::cst::DoWhile;
use mago_syntax::cst::For;
use mago_syntax::cst::ForBody;
use mago_syntax::cst::ForColonDelimitedBody;
use mago_syntax::cst::Foreach;
use mago_syntax::cst::ForeachBody;
use mago_syntax::cst::ForeachColonDelimitedBody;
use mago_syntax::cst::ForeachKeyValueTarget;
use mago_syntax::cst::ForeachTarget;
use mago_syntax::cst::ForeachValueTarget;
use mago_syntax::cst::While;
use mago_syntax::cst::WhileBody;
use mago_syntax::cst::WhileColonDelimitedBody;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for For<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "for".hash(hasher);
        for init in &self.initializations {
            init.fingerprint_with_hasher(hasher, names, opts);
        }
        for condition in &self.conditions {
            condition.fingerprint_with_hasher(hasher, names, opts);
        }
        for increment in &self.increments {
            increment.fingerprint_with_hasher(hasher, names, opts);
        }
        self.body.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for ForBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            ForBody::Statement(statement) => statement.fingerprint_with_hasher(hasher, names, opts),
            ForBody::ColonDelimited(body) => body.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for ForColonDelimitedBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "for_colon_body".hash(hasher);
        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for Foreach<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "foreach".hash(hasher);
        self.expression.fingerprint_with_hasher(hasher, names, opts);
        self.target.fingerprint_with_hasher(hasher, names, opts);
        self.body.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for ForeachTarget<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            ForeachTarget::Value(target) => target.fingerprint_with_hasher(hasher, names, opts),
            ForeachTarget::KeyValue(target) => target.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for ForeachValueTarget<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "foreach_value".hash(hasher);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for ForeachKeyValueTarget<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "foreach_key_value".hash(hasher);
        self.key.fingerprint_with_hasher(hasher, names, opts);
        self.value.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for ForeachBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            ForeachBody::Statement(statement) => statement.fingerprint_with_hasher(hasher, names, opts),
            ForeachBody::ColonDelimited(body) => body.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for ForeachColonDelimitedBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "foreach_colon_body".hash(hasher);
        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for While<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "while".hash(hasher);
        self.condition.fingerprint_with_hasher(hasher, names, opts);
        self.body.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for WhileBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            WhileBody::Statement(statement) => statement.fingerprint_with_hasher(hasher, names, opts),
            WhileBody::ColonDelimited(body) => body.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for WhileColonDelimitedBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "while_colon_body".hash(hasher);
        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for DoWhile<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "do_while".hash(hasher);
        self.statement.fingerprint_with_hasher(hasher, names, opts);
        self.condition.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for Continue<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "continue".hash(hasher);
        self.level.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for Break<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "break".hash(hasher);
        self.level.fingerprint_with_hasher(hasher, names, opts);
    }
}
