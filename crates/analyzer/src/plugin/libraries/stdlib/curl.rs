use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::combiner::combine;
use mago_codex::ttype::get_false;
use mago_codex::ttype::get_float;
use mago_codex::ttype::get_int;
use mago_codex::ttype::get_keyed_array;
use mago_codex::ttype::get_list;
use mago_codex::ttype::get_mixed;
use mago_codex::ttype::get_string;
use mago_codex::ttype::union::TUnion;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta = ProviderMeta::new(
    "php::curl::curl_getinfo",
    "curl_getinfo",
    "Types the result of curl_getinfo() from a literal option",
);

const CURLINFO_HEADER_OUT: i64 = 2;
const CURLINFO_EFFECTIVE_URL: i64 = 0x0010_0001;
const CURLINFO_PRIVATE: i64 = 0x0010_0015;
const CURLINFO_PRIMARY_IP: i64 = 0x0010_0020;
const CURLINFO_LOCAL_IP: i64 = 0x0010_0029;
const CURLINFO_EFFECTIVE_METHOD: i64 = 0x0010_003A;
const CURLINFO_CERTINFO: i64 = 0x0040_0022;

#[derive(Default)]
pub struct CurlGetinfoProvider;

impl Provider for CurlGetinfoProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for CurlGetinfoProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"curl_getinfo")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let option_type = context.get_expression_type(invocation.get_argument(1, &[b"option"])?)?;

        let atomics = option_type
            .types
            .iter()
            .map(|atomic| atomic.get_literal_int_value().map(option_type_of))
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .flat_map(|union| union.types.into_owned())
            .collect::<Vec<TAtomic>>();

        Some(TUnion::from_vec(combine(atomics, context.codebase(), CombinerOptions::default())))
    }
}

/// The C `CURLINFO_*` values hold their result kind in the bits under `0xF00000`.
fn option_type_of(option: i64) -> TUnion {
    match option {
        CURLINFO_HEADER_OUT => string_or_false(),
        CURLINFO_PRIVATE => get_mixed(),
        CURLINFO_CERTINFO => get_list(get_keyed_array(
            get_string(),
            TUnion::from_vec(vec![
                get_string().get_single_owned(),
                get_keyed_array(get_string(), get_string()).get_single_owned(),
            ]),
        )),
        CURLINFO_EFFECTIVE_URL | CURLINFO_PRIMARY_IP | CURLINFO_LOCAL_IP | CURLINFO_EFFECTIVE_METHOD => get_string(),
        _ => match option & 0x00F0_0000 {
            0x0010_0000 => string_or_false(),
            0x0020_0000 | 0x0060_0000 => get_int(),
            0x0030_0000 => get_float(),
            0x0040_0000 => get_list(get_string()),
            _ => get_false(),
        },
    }
}

fn string_or_false() -> TUnion {
    TUnion::from_vec(vec![get_string().get_single_owned(), get_false().get_single_owned()])
}
