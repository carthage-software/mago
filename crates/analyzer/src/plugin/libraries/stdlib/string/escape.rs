//! `htmlspecialchars()` and `htmlentities()` keep a non-empty string non-empty under `ENT_SUBSTITUTE`.

use mago_codex::ttype::get_non_empty_string;
use mago_codex::ttype::union::TUnion;
use mago_php_version::PHPVersion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

const ENT_IGNORE: i64 = 4;
const ENT_SUBSTITUTE: i64 = 8;

static META: ProviderMeta = ProviderMeta::new(
    "php::string::escape",
    "htmlspecialchars",
    "Returns a non-empty string for a non-empty string when invalid code units are substituted",
);

#[derive(Default)]
pub struct HtmlEscapeProvider;

impl Provider for HtmlEscapeProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for HtmlEscapeProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"htmlspecialchars", b"htmlentities"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        if !context.get_expression_type(invocation.get_argument(0, &[b"string"])?)?.is_non_empty_string() {
            return None;
        }

        let substitutes = match invocation.get_argument(1, &[b"flags"]) {
            Some(flags) => context.get_expression_type(flags)?.types.iter().all(|atomic| {
                atomic
                    .get_literal_int_value()
                    .is_some_and(|flags| flags & ENT_SUBSTITUTE != 0 && flags & ENT_IGNORE == 0)
            }),
            None => context.settings().version >= PHPVersion::PHP81,
        };

        substitutes.then(get_non_empty_string)
    }
}
