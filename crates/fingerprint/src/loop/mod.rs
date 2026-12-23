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

fingerprint_variants!(ForBody<'_>, Statement, ColonDelimited);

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

fingerprint_fields!(Foreach<'_>, "foreach", expression, target, body);

fingerprint_variants!(ForeachTarget<'_>, Value, KeyValue);

fingerprint_fields!(ForeachValueTarget<'_>, "foreach_value", value);

fingerprint_fields!(ForeachKeyValueTarget<'_>, "foreach_key_value", key, value);

fingerprint_variants!(ForeachBody<'_>, Statement, ColonDelimited);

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

fingerprint_fields!(While<'_>, "while", condition, body);

fingerprint_variants!(WhileBody<'_>, Statement, ColonDelimited);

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

fingerprint_fields!(DoWhile<'_>, "do_while", statement, condition);

fingerprint_fields!(Continue<'_>, "continue", level);

fingerprint_fields!(Break<'_>, "break", level);
