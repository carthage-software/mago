use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringCasing;
use mago_codex::ttype::union::TUnion;
use mago_php_version::PHPVersion;
use mago_word::word;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;
use crate::plugin::provider::method::MethodReturnTypeProvider;
use crate::plugin::provider::method::MethodTarget;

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
        FunctionTarget::ExactMultiple(&[b"date", b"gmdate", b"date_format"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let position = usize::from(invocation.function_name().eq_ignore_ascii_case("date_format"));

        get_formatted_date_type(context, invocation, position)
    }
}

static METHOD_META: ProviderMeta = ProviderMeta::new(
    "php::date::format",
    "DateTimeInterface::format",
    "Types the result of DateTimeInterface::format() from a literal format",
);

static METHOD_TARGETS: [MethodTarget; 3] = [
    MethodTarget::exact(b"datetimeinterface", b"format"),
    MethodTarget::exact(b"datetime", b"format"),
    MethodTarget::exact(b"datetimeimmutable", b"format"),
];

#[derive(Default)]
pub struct DateTimeFormatProvider;

impl Provider for DateTimeFormatProvider {
    fn meta() -> &'static ProviderMeta {
        &METHOD_META
    }
}

impl MethodReturnTypeProvider for DateTimeFormatProvider {
    fn targets() -> &'static [MethodTarget] {
        &METHOD_TARGETS
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        _class_name: &[u8],
        _method_name: &[u8],
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        get_formatted_date_type(context, invocation, 0)
    }
}

fn get_formatted_date_type(
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
    position: usize,
) -> Option<TUnion> {
    let format_type = context.get_expression_type(invocation.get_argument(position, &[b"format"])?)?;
    let signed_year = context.settings().version >= PHPVersion::PHP82;

    format_type
        .types
        .iter()
        .map(|atomic| match atomic {
            TAtomic::Scalar(TScalar::String(format)) => {
                format.get_known_literal_value().map(|format| formatted_date_type(format, signed_year))
            }
            _ => None,
        })
        .collect::<Option<Vec<_>>>()
        .map(TUnion::from_vec)
}

fn formatted_date_type(format: &[u8], signed_year: bool) -> TAtomic {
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
        ) || (index == 0
            && (matches!(character, b'Y' | b'o' | b'U' | b'Z' | b'O')
                || (signed_year && matches!(character, b'X' | b'x'))));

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
