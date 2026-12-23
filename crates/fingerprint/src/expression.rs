use crate::FingerprintOptions;
use crate::Fingerprintable;
use mago_names::ResolvedNames;
use mago_syntax::cst::Expression;
use mago_syntax::cst::Parenthesized;
use std::hash::Hasher;

impl Fingerprintable for Expression<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            Expression::Binary(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::UnaryPrefix(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::UnaryPostfix(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Parenthesized(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Literal(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::CompositeString(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Assignment(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Conditional(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Array(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::LegacyArray(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::List(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::ArrayAccess(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::ArrayAppend(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::AnonymousClass(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Closure(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::ArrowFunction(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Variable(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::ConstantAccess(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Identifier(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Match(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Yield(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Construct(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Throw(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Clone(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Call(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Access(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::PartialApplication(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Parent(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Static(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Self_(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Instantiation(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::MagicConstant(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Pipe(node) => node.fingerprint_with_hasher(hasher, names, opts),
            Expression::Error(_) => {
                hasher.write(b"__error__");
            }
            _ => {
                // Defensive fallback: an unhandled variant still produces a stable hash so the
                // fingerprint stays deterministic if the CST gains a new shape we haven't covered.
                hasher.write(b"__unhandled_expression__");
            }
        }
    }
}

impl Fingerprintable for Parenthesized<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        self.expression.fingerprint_with_hasher(hasher, names, opts);
    }
}

#[cfg(test)]
mod tests {
    use crate::tests::fingerprint_code;

    #[test]
    fn test_parentheses_do_not_affect_fingerprint() {
        let expr1 = fingerprint_code("<?php 1 + 2;");
        let expr2 = fingerprint_code("<?php (1 + 2);");
        let expr3 = fingerprint_code("<?php ((1 + 2));");

        assert_eq!(expr1, expr2);
        assert_eq!(expr1, expr3);
    }

    #[test]
    fn test_expression_delegation() {
        let lit = fingerprint_code("<?php 42;");
        let var = fingerprint_code("<?php $x;");
        let bin = fingerprint_code("<?php 1 + 2;");

        assert_ne!(lit, var);
        assert_ne!(lit, bin);
        assert_ne!(var, bin);
    }
}
