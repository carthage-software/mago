//! Pure string and number functions called with literal arguments.

use std::fmt::Write;

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::union::TUnion;
use mago_syntax::cst::Expression;
use mago_syntax::cst::MagicConstant;
use mago_word::word;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

const MAXIMUM_FOLDED_LENGTH: usize = 1024;

static META: ProviderMeta = ProviderMeta::new(
    "php::string::literal",
    "strrev",
    "Returns the literal result of pure string and number functions called with literal arguments",
);

#[derive(Default)]
pub struct LiteralCallProvider;

impl Provider for LiteralCallProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for LiteralCallProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[
            b"strrev",
            b"ucfirst",
            b"lcfirst",
            b"bin2hex",
            b"str_repeat",
            b"substr",
            b"decbin",
            b"dechex",
            b"decoct",
            b"sqrt",
        ])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let argument = |index: usize, name: &[u8]| {
            invocation.get_argument(index, &[name]).and_then(|argument| context.get_expression_type(argument))
        };
        // `__DIR__` and `__FILE__` hold the path at analysis time, which may differ where the code runs.
        let string = |index: usize| {
            let argument = invocation.get_argument(index, &[b"string"])?;
            if matches!(
                argument.unparenthesized(),
                Expression::MagicConstant(MagicConstant::Directory(_) | MagicConstant::File(_))
            ) {
                return None;
            }

            context.get_expression_type(argument)?.get_single_literal_string_value()
        };
        let int = |index: usize, name: &[u8]| argument(index, name)?.get_single_literal_int_value();

        let name = invocation.function_name().to_ascii_lowercase();
        let result = match name.as_str() {
            "strrev" => string(0)?.iter().rev().copied().collect(),
            "ucfirst" | "lcfirst" => {
                let mut value = string(0)?.to_vec();
                if let Some(first) = value.first_mut().filter(|first| first.is_ascii()) {
                    *first = if name == "ucfirst" { first.to_ascii_uppercase() } else { first.to_ascii_lowercase() };
                } else if !value.is_empty() {
                    return None;
                }

                value
            }
            "bin2hex" => {
                let value = string(0)?;
                if value.len() * 2 > MAXIMUM_FOLDED_LENGTH {
                    return None;
                }

                value
                    .iter()
                    .fold(String::new(), |mut hex, byte| {
                        let _ = write!(hex, "{byte:02x}");
                        hex
                    })
                    .into_bytes()
            }
            "str_repeat" => {
                let value = string(0)?;
                let times = usize::try_from(int(1, b"times")?).ok()?;
                if value.len().checked_mul(times)? > MAXIMUM_FOLDED_LENGTH {
                    return None;
                }

                value.repeat(times)
            }
            "substr" => {
                let value = string(0)?;
                let length = match invocation.get_argument(2, &[b"length"]) {
                    Some(argument) => {
                        let length = context.get_expression_type(argument)?;
                        if length.is_null() { None } else { Some(length.get_single_literal_int_value()?) }
                    }
                    None => None,
                };

                substr(value, int(1, b"offset")?, length).to_vec()
            }
            "decbin" => format!("{:b}", int(0, b"num")? as u64).into_bytes(),
            "dechex" => format!("{:x}", int(0, b"num")? as u64).into_bytes(),
            "decoct" => format!("{:o}", int(0, b"num")? as u64).into_bytes(),
            "sqrt" => {
                let number = argument(0, b"num")?;
                let number = number
                    .get_single_literal_float_value()
                    .or_else(|| number.get_single_literal_int_value().map(|int| int as f64))?;
                if number < 0.0 {
                    return None;
                }

                return Some(TUnion::from_atomic(TAtomic::Scalar(TScalar::literal_float(number.sqrt()))));
            }
            _ => return None,
        };

        Some(TUnion::from_atomic(TAtomic::Scalar(TScalar::literal_string(word(&result)))))
    }
}

fn substr(value: &[u8], offset: i64, length: Option<i64>) -> &[u8] {
    let total = value.len() as i64;
    if offset > total {
        return &[];
    }

    let start = if offset < 0 { (total + offset).max(0) } else { offset };
    let remaining = total - start;
    let length = match length {
        Some(length) if length < 0 => (remaining + length).max(0),
        Some(length) => length.min(remaining),
        None => remaining,
    };

    &value[start as usize..(start + length) as usize]
}
