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

fingerprint_variants!(MatchArm<'_>, Expression, Default);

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

fingerprint_fields!(MatchDefaultArm<'_>, "match_default_arm", expression);

fingerprint_fields!(If<'_>, "if", condition, body);

fingerprint_variants!(IfBody<'_>, Statement, ColonDelimited);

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

fingerprint_fields!(IfStatementBodyElseIfClause<'_>, "elseif", condition, statement);

fingerprint_fields!(IfStatementBodyElseClause<'_>, "else", statement);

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

fingerprint_fields!(Switch<'_>, "switch", expression, body);

fingerprint_variants!(SwitchBody<'_>, BraceDelimited, ColonDelimited);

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

fingerprint_variants!(SwitchCase<'_>, Expression, Default);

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
