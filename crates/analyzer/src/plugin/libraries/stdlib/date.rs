use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringCasing;
use mago_codex::ttype::union::TUnion;
use mago_word::word;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta =
    ProviderMeta::new("php::date::date", "date", "Types the result of date() and gmdate() from a literal format");

#[derive(Default)]
pub struct DateProvider;

impl Provider for DateProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for DateProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"date", b"gmdate"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let format_type = context.get_expression_type(invocation.get_argument(0, &[b"format"])?)?;

        format_type
            .types
            .iter()
            .map(|atomic| match atomic {
                TAtomic::Scalar(TScalar::String(format)) => format.get_known_literal_value().map(formatted_date_type),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .map(TUnion::from_vec)
    }
}

fn formatted_date_type(format: &[u8]) -> TAtomic {
    if format.is_empty() {
        return TAtomic::Scalar(TScalar::String(TString::known_literal(word(""))));
    }

    let mut is_numeric = true;
    let mut index = 0;
    while index < format.len() {
        let character = format[index];
        is_numeric &= matches!(
            character,
            b'0'..=b'9'
                | b'd'
                | b'j'
                | b'N'
                | b'w'
                | b'z'
                | b'W'
                | b'm'
                | b'n'
                | b't'
                | b'L'
                | b'y'
                | b'B'
                | b'g'
                | b'G'
                | b'h'
                | b'H'
                | b'i'
                | b's'
                | b'u'
                | b'v'
                | b'I'
        ) || (index == 0 && matches!(character, b'Y' | b'o' | b'U' | b'Z' | b'X' | b'x'));

        index += if character == b'\\' { 2 } else { 1 };
    }

    let may_be_zero = matches!(format, [b'0' | b'w' | b'z' | b'G' | b'L' | b'I' | b'U' | b'Z'] | [b'\\', b'0']);

    TAtomic::Scalar(TScalar::String(TString::general_with_props(
        is_numeric,
        !may_be_zero,
        true,
        false,
        TStringCasing::Unspecified,
    )))
}
