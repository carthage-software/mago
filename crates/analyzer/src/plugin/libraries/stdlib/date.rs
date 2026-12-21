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

    let mut types = Vec::new();
    for atomic in format_type.types.iter() {
        let TAtomic::Scalar(TScalar::String(format)) = atomic else {
            return None;
        };

        let format = format.get_known_literal_value()?;
        let formatted: Vec<TAtomic> = match (fixed_date_values(format), literal_date_format(format)) {
            (Some(values), _) => values
                .iter()
                .map(|value| TAtomic::Scalar(TScalar::String(TString::known_literal(word(value)))))
                .collect(),
            (None, Some(literal)) => vec![TAtomic::Scalar(TScalar::String(TString::known_literal(word(literal))))],
            (None, None) => vec![formatted_date_type(format, signed_year)],
        };

        for atomic in formatted {
            if !types.contains(&atomic) {
                types.push(atomic);
            }
        }
    }

    Some(TUnion::from_vec(types))
}

/// The values of a format character that has a fixed set of them.
fn fixed_date_values(format: &[u8]) -> Option<&'static [&'static str]> {
    Some(match format {
        b"D" => &["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        b"l" => &["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
        b"M" => &["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
        b"F" => &[
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        b"S" => &["st", "nd", "rd", "th"],
        b"a" => &["am", "pm"],
        b"A" => &["AM", "PM"],
        b"N" => &["1", "2", "3", "4", "5", "6", "7"],
        b"w" => &["0", "1", "2", "3", "4", "5", "6"],
        b"L" | b"I" => &["0", "1"],
        _ => return None,
    })
}

/// The output of a format without format characters: its text with the escapes removed.
fn literal_date_format(format: &[u8]) -> Option<Vec<u8>> {
    let mut literal = Vec::with_capacity(format.len());
    let mut bytes = format.iter();
    while let Some(&byte) = bytes.next() {
        match byte {
            b'\\' => literal.push(*bytes.next()?),
            b'a'..=b'z' | b'A'..=b'Z' if !b"bfkqCEJKQRV".contains(&byte) => return None,
            _ => literal.push(byte),
        }
    }

    Some(literal)
}

fn formatted_date_type(format: &[u8], signed_year: bool) -> TAtomic {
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
