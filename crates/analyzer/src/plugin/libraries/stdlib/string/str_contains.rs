use mago_codex::assertion::Assertion;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_word::word;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::assertion::FunctionAssertionProvider;
use crate::plugin::provider::assertion::InvocationAssertions;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "php::string::str_contains",
    "str_contains",
    "A haystack that contains a non-empty needle is not empty, and not falsy for a non-falsy needle",
);

#[derive(Default)]
pub struct StrContainsProvider;

impl Provider for StrContainsProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionAssertionProvider for StrContainsProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"str_contains", b"str_starts_with", b"str_ends_with"])
    }

    fn get_assertions(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<InvocationAssertions> {
        let needle = context.get_expression_type(invocation.get_argument(1, &[b"needle"])?)?;
        if !needle.is_non_empty_string() {
            return None;
        }

        let haystack = context.get_expression_type(invocation.get_argument(0, &[b"haystack"])?)?;
        if !haystack.types.iter().all(TAtomic::is_any_string) {
            return None;
        }

        let mut assertions = InvocationAssertions::new();
        // Only `"0"` contains a single `"0"` and nothing longer, so any other needle leaves a non-falsy haystack.
        let haystack_type = if needle.is_always_truthy() { TString::truthy() } else { TString::non_empty() };
        assertions.add_if_true(
            word("$haystack"),
            vec![Assertion::IsIdentical(TAtomic::Scalar(TScalar::String(haystack_type)))],
        );

        Some(assertions)
    }
}
