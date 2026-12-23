use std::hash::Hash;
use std::hash::Hasher;

use mago_names::ResolvedNames;
use mago_syntax::cst::DirectVariable;
use mago_syntax::cst::IndirectVariable;
use mago_syntax::cst::NestedVariable;
use mago_syntax::cst::Variable;

use crate::FingerprintOptions;
use crate::Fingerprintable;

fingerprint_variants!(Variable<'_>, Direct, Indirect, Nested);

impl Fingerprintable for DirectVariable<'_> {
    #[inline]
    fn fingerprint_with_hasher<H>(&self, hasher: &mut H, _names: &ResolvedNames, _opts: &FingerprintOptions<'_>)
    where
        H: Hasher,
    {
        "var".hash(hasher);
        self.name.hash(hasher);
    }
}

fingerprint_fields!(IndirectVariable<'_>, "var_indirect", expression);

fingerprint_fields!(NestedVariable<'_>, "var_nested", variable);

#[cfg(test)]
mod tests {
    use crate::tests::fingerprint_code;

    #[test]
    fn test_direct_variables() {
        let var1 = fingerprint_code("<?php $foo;");
        let var2 = fingerprint_code("<?php $bar;");
        let var3 = fingerprint_code("<?php $foo;");

        assert_eq!(var1, var3);
        assert_ne!(var1, var2);
    }

    #[test]
    fn test_variable_names_are_case_sensitive() {
        let var1 = fingerprint_code("<?php $foo;");
        let var2 = fingerprint_code("<?php $Foo;");
        let var3 = fingerprint_code("<?php $FOO;");

        assert_ne!(var1, var2);
        assert_ne!(var1, var3);
        assert_ne!(var2, var3);
    }

    #[test]
    fn test_nested_variables() {
        let var1 = fingerprint_code("<?php $$foo;");
        let var2 = fingerprint_code("<?php $foo;");

        assert_ne!(var1, var2);
    }
}
