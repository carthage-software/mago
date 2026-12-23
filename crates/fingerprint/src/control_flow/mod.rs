use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::If;
use mago_syntax::cst::IfBody;
use mago_syntax::cst::IfColonDelimitedBody;
use mago_syntax::cst::IfColonDelimitedBodyElseClause;
use mago_syntax::cst::IfColonDelimitedBodyElseIfClause;
use mago_syntax::cst::IfStatementBody;
use mago_syntax::cst::IfStatementBodyElseClause;
use mago_syntax::cst::IfStatementBodyElseIfClause;
use mago_syntax::cst::Match;
use mago_syntax::cst::MatchArm;
use mago_syntax::cst::MatchDefaultArm;
use mago_syntax::cst::MatchExpressionArm;
use mago_syntax::cst::Switch;
use mago_syntax::cst::SwitchBody;
use mago_syntax::cst::SwitchBraceDelimitedBody;
use mago_syntax::cst::SwitchCase;
use mago_syntax::cst::SwitchCaseSeparator;
use mago_syntax::cst::SwitchColonDelimitedBody;
use mago_syntax::cst::SwitchDefaultCase;
use mago_syntax::cst::SwitchExpressionCase;

use crate::FingerprintOptions;
use crate::Fingerprintable;

impl Fingerprintable for Match<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "match".hash(hasher);
        self.expression.fingerprint_with_hasher(hasher, names, opts);
        for arm in &self.arms {
            arm.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for MatchArm<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            MatchArm::Expression(arm) => arm.fingerprint_with_hasher(hasher, names, opts),
            MatchArm::Default(arm) => arm.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for MatchExpressionArm<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "match_expr_arm".hash(hasher);
        for condition in &self.conditions {
            condition.fingerprint_with_hasher(hasher, names, opts);
        }
        self.expression.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for MatchDefaultArm<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "match_default_arm".hash(hasher);
        self.expression.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for If<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "if".hash(hasher);
        self.condition.fingerprint_with_hasher(hasher, names, opts);
        self.body.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for IfBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            IfBody::Statement(body) => body.fingerprint_with_hasher(hasher, names, opts),
            IfBody::ColonDelimited(body) => body.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for IfStatementBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "if_stmt_body".hash(hasher);
        self.statement.fingerprint_with_hasher(hasher, names, opts);
        for elseif in &self.else_if_clauses {
            elseif.fingerprint_with_hasher(hasher, names, opts);
        }
        self.else_clause.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for IfStatementBodyElseIfClause<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "elseif".hash(hasher);
        self.condition.fingerprint_with_hasher(hasher, names, opts);
        self.statement.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for IfStatementBodyElseClause<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "else".hash(hasher);
        self.statement.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for IfColonDelimitedBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "if_colon_body".hash(hasher);
        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
        for elseif in &self.else_if_clauses {
            elseif.fingerprint_with_hasher(hasher, names, opts);
        }
        self.else_clause.fingerprint_with_hasher(hasher, names, opts);
        self.terminator.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for IfColonDelimitedBodyElseIfClause<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "elseif_colon".hash(hasher);
        self.condition.fingerprint_with_hasher(hasher, names, opts);
        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for IfColonDelimitedBodyElseClause<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "else_colon".hash(hasher);
        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for Switch<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "switch".hash(hasher);
        self.expression.fingerprint_with_hasher(hasher, names, opts);
        self.body.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for SwitchBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            SwitchBody::BraceDelimited(body) => body.fingerprint_with_hasher(hasher, names, opts),
            SwitchBody::ColonDelimited(body) => body.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for SwitchBraceDelimitedBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "switch_brace_body".hash(hasher);
        self.optional_terminator.fingerprint_with_hasher(hasher, names, opts);
        for case in &self.cases {
            case.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for SwitchColonDelimitedBody<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "switch_colon_body".hash(hasher);
        self.optional_terminator.fingerprint_with_hasher(hasher, names, opts);
        for case in &self.cases {
            case.fingerprint_with_hasher(hasher, names, opts);
        }
        self.terminator.fingerprint_with_hasher(hasher, names, opts);
    }
}

impl Fingerprintable for SwitchCase<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            SwitchCase::Expression(case) => case.fingerprint_with_hasher(hasher, names, opts),
            SwitchCase::Default(case) => case.fingerprint_with_hasher(hasher, names, opts),
        }
    }
}

impl Fingerprintable for SwitchExpressionCase<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "case".hash(hasher);
        self.expression.fingerprint_with_hasher(hasher, names, opts);
        self.separator.fingerprint_with_hasher(hasher, names, opts);
        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for SwitchDefaultCase<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "default".hash(hasher);
        self.separator.fingerprint_with_hasher(hasher, names, opts);
        for statement in &self.statements {
            statement.fingerprint_with_hasher(hasher, names, opts);
        }
    }
}

impl Fingerprintable for SwitchCaseSeparator {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "switch_case_separator".hash(hasher);
    }
}
