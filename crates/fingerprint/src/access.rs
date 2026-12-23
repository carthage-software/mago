use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::Access;
use mago_syntax::cst::ClassConstantAccess;
use mago_syntax::cst::ClassLikeConstantSelector;
use mago_syntax::cst::ClassLikeMemberExpressionSelector;
use mago_syntax::cst::ClassLikeMemberSelector;
use mago_syntax::cst::ConstantAccess;
use mago_syntax::cst::NullSafePropertyAccess;
use mago_syntax::cst::PropertyAccess;
use mago_syntax::cst::StaticPropertyAccess;

use crate::FingerprintOptions;
use crate::Fingerprintable;

fingerprint_fields!(ConstantAccess<'_>, name);

fingerprint_variants!(Access<'_>, Property, NullSafeProperty, StaticProperty, ClassConstant);

fingerprint_fields!(PropertyAccess<'_>, "prop_access", object, property);

fingerprint_fields!(NullSafePropertyAccess<'_>, "null_safe_prop_access", object, property);

fingerprint_fields!(StaticPropertyAccess<'_>, "static_prop_access", class, property);

fingerprint_fields!(ClassConstantAccess<'_>, "class_const_access", class, constant);

impl Fingerprintable for ClassLikeMemberSelector<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            ClassLikeMemberSelector::Identifier(id) => id.fingerprint_with_hasher(hasher, names, opts),
            ClassLikeMemberSelector::Variable(var) => var.fingerprint_with_hasher(hasher, names, opts),
            ClassLikeMemberSelector::Expression(expr) => expr.fingerprint_with_hasher(hasher, names, opts),
            ClassLikeMemberSelector::Missing(_) => {
                hasher.write(b"__missing__");
            }
        }
    }
}

impl Fingerprintable for ClassLikeConstantSelector<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, names: &ResolvedNames, opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        match self {
            ClassLikeConstantSelector::Identifier(id) => id.fingerprint_with_hasher(hasher, names, opts),
            ClassLikeConstantSelector::Expression(expr) => {
                expr.fingerprint_with_hasher(hasher, names, opts);
            }
            ClassLikeConstantSelector::Missing(_) => {
                hasher.write(b"__missing__");
            }
        }
    }
}

fingerprint_fields!(ClassLikeMemberExpressionSelector<'_>, "expr_selector", expression);

#[cfg(test)]
mod tests {
    use crate::tests::fingerprint_code;

    #[test]
    fn test_property_access_vs_null_safe() {
        let regular = fingerprint_code("<?php $obj->prop;");
        let null_safe = fingerprint_code("<?php $obj?->prop;");

        assert_ne!(regular, null_safe);
    }

    #[test]
    fn test_property_names_case_insensitive() {
        let lower = fingerprint_code("<?php $obj->prop;");
        let upper = fingerprint_code("<?php $obj->PROP;");

        assert_ne!(lower, upper);
    }

    #[test]
    fn test_class_constant_case_sensitive() {
        let lower = fingerprint_code("<?php Foo::const;");
        let upper = fingerprint_code("<?php Foo::CONST;");

        assert_ne!(lower, upper);
    }

    #[test]
    fn test_different_access_types() {
        let prop = fingerprint_code("<?php $obj->prop;");
        let static_prop = fingerprint_code("<?php Foo::$prop;");
        let const_access = fingerprint_code("<?php Foo::CONST;");

        assert_ne!(prop, static_prop);
        assert_ne!(prop, const_access);
        assert_ne!(static_prop, const_access);
    }
}
