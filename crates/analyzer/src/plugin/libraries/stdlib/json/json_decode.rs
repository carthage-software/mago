//! `json_decode()` throw type provider.

use foldhash::HashSet;
use mago_word::Word;
use mago_word::word;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::libraries::stdlib::json::json_encode::JSON_THROW_ON_ERROR;
use crate::plugin::libraries::stdlib::json::json_encode::flags_contain;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionTarget;
use crate::plugin::provider::throw::FunctionThrowTypeProvider;

static META: ProviderMeta = ProviderMeta::new(
    "php::json::json_decode::throws",
    "json_decode",
    "Throws JsonException when JSON_THROW_ON_ERROR is set",
);

/// Provider for the `JsonException` that `json_decode()` throws with `JSON_THROW_ON_ERROR`.
#[derive(Default)]
pub struct JsonDecodeThrowProvider;

impl Provider for JsonDecodeThrowProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionThrowTypeProvider for JsonDecodeThrowProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"json_decode")
    }

    fn get_thrown_exceptions(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> HashSet<Word> {
        let mut exceptions = HashSet::default();
        if let Some(flags) = invocation.get_argument(3, &[b"flags"])
            && flags_contain(context, flags, JSON_THROW_ON_ERROR)
        {
            exceptions.insert(word("JsonException"));
        }

        exceptions
    }
}
