//! `sprintf()` / format-string return type provider.
//!
//! When all arguments are known literals, resolves the exact result string.
//! When the format string is known but arguments are not all literals,
//! infers `non-empty-string` or `truthy-string` when the output is guaranteed
//! to be non-empty or longer than one character.
//!
//! The core logic is exposed via [`resolve_sprintf`] so it can be reused by
//! other providers (e.g. `Psl\Str\format`).

use std::borrow::Cow;
use std::fmt::Write;

use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::get_non_empty_string;
use mago_codex::ttype::get_truthy_string;
use mago_codex::ttype::union::TUnion;
use mago_word::word;

use crate::plugin::context::InvocationInfo;
use crate::plugin::context::ProviderContext;
use crate::plugin::provider::Provider;
use crate::plugin::provider::ProviderMeta;
use crate::plugin::provider::function::FunctionReturnTypeProvider;
use crate::plugin::provider::function::FunctionTarget;

static META: ProviderMeta =
    ProviderMeta::new("php::string::sprintf", "sprintf", "Resolves literal string for sprintf with literal args");

#[derive(Default)]
pub struct SprintfProvider;

impl Provider for SprintfProvider {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for SprintfProvider {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"sprintf")
    }

    fn get_return_type(&self, ctx: &ProviderContext<'_, '_, '_>, call: &InvocationInfo<'_, '_, '_>) -> Option<TUnion> {
        resolve_sprintf(ctx, call)
    }
}

/// Resolve the return type of a sprintf-like call.
///
/// Expects the first argument to be the format string and subsequent arguments
/// to be the format values (standard `sprintf` / `Psl\Str\format` signature).
pub fn resolve_sprintf(
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
) -> Option<TUnion> {
    let format_argument = invocation.get_argument(0, &[b"format"])?;
    let format_type = context.get_expression_type(format_argument)?;
    let format_str = format_type.get_single_literal_string_value()?;

    if let Some(results) = resolve_literals(format_str, context, invocation) {
        return Some(TUnion::from_vec(
            results.iter().map(|result| TAtomic::Scalar(TScalar::literal_string(word(result)))).collect(),
        ));
    }

    if prints_one_number(format_str, context, invocation) {
        return Some(TUnion::from_atomic(TAtomic::Scalar(TScalar::numeric_string())));
    }

    let min_len = analyze_min_length(format_str, context, invocation);
    if min_len >= 2 {
        Some(get_truthy_string())
    } else if min_len >= 1 {
        Some(get_non_empty_string())
    } else {
        None
    }
}

/// Whether the format is one `d`, `u`, `f`, `F`, `e` or `E` conversion of an int or a finite float, padded with
/// spaces or zeros: PHP prints a numeric string, like `-5`, `  1.50` or `1.5e+3`.
fn prints_one_number(
    format: &[u8],
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
) -> bool {
    if format.first() != Some(&b'%') {
        return false;
    }

    let mut i = 1;
    if !parse_flags(format, &mut i).is_some_and(|(pad_char, _, _)| matches!(pad_char, ' ' | '0')) {
        return false;
    }

    parse_number(format, &mut i);
    parse_precision(format, &mut i);
    if i + 1 != format.len() || !matches!(format[i], b'd' | b'u' | b'f' | b'F' | b'e' | b'E') {
        return false;
    }

    invocation.get_argument(1, &[]).and_then(|argument| context.get_expression_type(argument)).is_some_and(
        |argument_type| {
            argument_type.types.iter().all(|atomic| match atomic {
                TAtomic::Scalar(TScalar::Integer(_)) => true,
                TAtomic::Scalar(TScalar::Float(float)) => float.is_finite(),
                _ => false,
            })
        },
    )
}

fn argument_string_min_length(
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
    arg_index: usize,
) -> usize {
    let Some(arg) = invocation.get_argument(arg_index, &[]) else {
        return 0;
    };

    let Some(arg_type) = context.get_expression_type(arg) else {
        return 0;
    };

    if let Some(literal) = arg_type.get_single_literal_string_value() {
        return literal.len();
    }

    let mut min_len = usize::MAX;
    for atomic in arg_type.types.as_ref() {
        let atomic_min = match atomic {
            TAtomic::Scalar(TScalar::String(string)) if string.is_non_empty || string.is_numeric => 1,
            TAtomic::Scalar(TScalar::ClassLikeString(_) | TScalar::Integer(_) | TScalar::Float(_)) => 1,
            TAtomic::Scalar(TScalar::Bool(boolean)) if boolean.is_true() => 1,
            _ => 0,
        };

        if atomic_min < min_len {
            min_len = atomic_min;
        }

        if min_len == 0 {
            return 0;
        }
    }

    if min_len == usize::MAX { 0 } else { min_len }
}

/// Parse flags from a format specifier. Advances `i` past all flag characters.
/// Returns `None` if the format string is malformed (unexpected end).
fn parse_flags(bytes: &[u8], i: &mut usize) -> Option<(char, bool, bool)> {
    let len = bytes.len();
    let mut pad_char = ' ';
    let mut left_align = false;
    let mut show_sign = false;

    loop {
        if *i >= len {
            return None;
        }
        match bytes[*i] {
            b'-' => {
                left_align = true;
                *i += 1;
            }
            b'+' => {
                show_sign = true;
                *i += 1;
            }
            b' ' => *i += 1,
            b'0' => {
                pad_char = '0';
                *i += 1;
            }
            b'\'' => {
                *i += 1;
                if *i >= len {
                    return None;
                }

                pad_char = bytes[*i] as char;
                *i += 1;
            }
            _ => break,
        }
    }

    Some((pad_char, left_align, show_sign))
}

/// The widest field folded into a literal; wider ones are valid but not worth building.
const MAXIMUM_FOLDED_WIDTH: usize = 4096;

/// PHP truncates a float's precision to 53 digits, with a notice.
const MAXIMUM_FLOAT_PRECISION: usize = 53;

/// Parse a decimal number from `bytes` starting at `i`. Advances `i` past all digits.
fn parse_number(bytes: &[u8], i: &mut usize) -> usize {
    let len = bytes.len();
    let mut n: usize = 0;
    while *i < len && bytes[*i].is_ascii_digit() {
        n = n.saturating_mul(10).saturating_add((bytes[*i] - b'0') as usize);
        *i += 1;
    }

    n
}

/// Skips an argument position such as the `2$` of `*2$`, telling whether there was one.
fn skip_argument_position(bytes: &[u8], i: &mut usize) -> bool {
    let start = *i;
    parse_number(bytes, i);
    if *i > start && *i < bytes.len() && bytes[*i] == b'$' {
        *i += 1;
        return true;
    }

    *i = start;
    false
}

/// Parse optional precision (`.N`). Advances `i` past the precision if present.
fn parse_precision(bytes: &[u8], i: &mut usize) -> Option<usize> {
    if *i < bytes.len() && bytes[*i] == b'.' {
        *i += 1;
        Some(parse_number(bytes, i))
    } else {
        None
    }
}

/// The most strings a union of literal arguments is folded into.
const MAXIMUM_FOLDED_RESULTS: usize = 32;

/// Resolves sprintf to the literal strings it gives for each combination of the literals its arguments may be.
fn resolve_literals(
    format_str: &[u8],
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
) -> Option<Vec<String>> {
    let mut choices: Vec<Vec<Cow<'_, TUnion>>> = Vec::new();
    let mut combinations = 1;
    for index in 1..invocation.argument_count() {
        let argument_type = context.get_expression_type(invocation.get_argument(index, &[])?)?;
        let values = if argument_type.types.len() > 1 && argument_type.types.iter().all(TAtomic::is_literal) {
            argument_type.types.iter().map(|atomic| Cow::Owned(TUnion::from_atomic(atomic.clone()))).collect()
        } else {
            vec![Cow::Borrowed(argument_type)]
        };

        combinations *= values.len();
        if combinations > MAXIMUM_FOLDED_RESULTS {
            return None;
        }

        choices.push(values);
    }

    let mut results: Vec<String> = Vec::with_capacity(combinations);
    let mut picked = vec![0; choices.len()];
    let mut arguments: Vec<&TUnion> = Vec::with_capacity(choices.len());
    loop {
        arguments.clear();
        arguments.extend(choices.iter().zip(&picked).map(|(values, &index)| values[index].as_ref()));

        let result = resolve_literal(format_str, &arguments)?;
        if !results.contains(&result) {
            results.push(result);
        }

        // Moves to the next combination, the last argument first.
        let Some(position) = picked.iter().zip(&choices).rposition(|(&index, values)| index + 1 < values.len()) else {
            return Some(results);
        };

        picked[position] += 1;
        picked[position + 1..].fill(0);
    }
}

/// Try to fully resolve sprintf to a literal string when all arguments are known literals.
fn resolve_literal(format_str: &[u8], arguments: &[&TUnion]) -> Option<String> {
    let format_str_utf8 = std::str::from_utf8(format_str).ok()?;
    let mut result = String::with_capacity(format_str.len());
    let mut buf = String::new();
    let bytes = format_str;
    let len = bytes.len();
    let mut i = 0;
    let mut arg_index: usize = 1;

    while i < len {
        if bytes[i] != b'%' {
            let start = i;
            i += 1;
            while i < len && bytes[i] != b'%' {
                i += 1;
            }

            result.push_str(&format_str_utf8[start..i]);
            continue;
        }

        i += 1;
        if i >= len {
            return None;
        }

        if bytes[i] == b'%' {
            result.push('%');
            i += 1;
            continue;
        }

        let (pad_char, left_align, show_sign) = parse_flags(bytes, &mut i)?;
        let width = parse_number(bytes, &mut i);
        let precision = parse_precision(bytes, &mut i);

        // PHP throws for a width or precision past `i32::MAX`; a huge but valid width is not worth folding.
        if i >= len || width > MAXIMUM_FOLDED_WIDTH || precision.is_some_and(|precision| precision > i32::MAX as usize)
        {
            return None;
        }

        let specifier = bytes[i];
        let arg_type = *arguments.get(arg_index - 1)?;

        i += 1;
        arg_index += 1;

        let mut padded = true;
        let needs_buf = width > 0 || specifier == b'e' || specifier == b'E';
        let target = if needs_buf {
            buf.clear();
            &mut buf
        } else {
            &mut result
        };

        match specifier {
            b's' => {
                let value = arg_type.get_single_literal_string_value()?;
                let value_str = std::str::from_utf8(value).ok()?;
                if let Some(prec) = precision {
                    target.push_str(&value_str[..value_str.len().min(prec)]);
                } else {
                    target.push_str(value_str);
                }
            }
            b'd' => {
                let value = arg_type.get_single_literal_int_value()?;
                if show_sign && value >= 0 {
                    target.push('+');
                }

                let _ = write!(target, "{value}");
            }
            b'u' => {
                let value = arg_type.get_single_literal_int_value()?;
                let _ = write!(target, "{}", value as u64);
            }
            b'f' | b'F' | b'e' | b'E' if get_float_value(arg_type).is_some_and(|value| !value.is_finite()) => {
                // PHP prints these bare, whatever the width, precision and sign flag.
                let value = get_float_value(arg_type)?;
                target.push_str(if value.is_nan() {
                    "NaN"
                } else if value > 0.0 {
                    "INF"
                } else {
                    "-INF"
                });
                padded = false;
            }
            b'f' | b'F' => {
                // PHP drops the sign of `-0.0` and caps the precision at 53 digits.
                let value = get_float_value(arg_type)? + 0.0;
                let prec = precision.unwrap_or(6).min(MAXIMUM_FLOAT_PRECISION);
                if show_sign && value >= 0.0 {
                    target.push('+');
                }

                let _ = write!(target, "{value:.prec$}");
            }
            b'e' | b'E' => {
                let value = get_float_value(arg_type)? + 0.0;
                let prec = precision.unwrap_or(6).min(MAXIMUM_FLOAT_PRECISION);
                if show_sign && value >= 0.0 {
                    target.push('+');
                }

                let mark = target.len();
                if specifier == b'e' {
                    let _ = write!(target, "{value:.prec$e}");
                } else {
                    let _ = write!(target, "{value:.prec$E}");
                }

                // Rust writes e.g. `1e0`, PHP writes `1e+0`. Insert `+` if needed.
                normalize_scientific_in_place(target, mark);
            }
            b'x' => {
                let value = arg_type.get_single_literal_int_value()?;
                let _ = write!(target, "{:x}", value as u64);
            }
            b'X' => {
                let value = arg_type.get_single_literal_int_value()?;
                let _ = write!(target, "{:X}", value as u64);
            }
            b'o' => {
                let value = arg_type.get_single_literal_int_value()?;
                let _ = write!(target, "{:o}", value as u64);
            }
            b'b' => {
                let value = arg_type.get_single_literal_int_value()?;
                let _ = write!(target, "{:b}", value as u64);
            }
            b'c' => {
                let value = arg_type.get_single_literal_int_value()?;
                target.push(char::from_u32(value as u32)?);
            }
            _ => return None,
        }

        if needs_buf {
            if padded && width > 0 && buf.len() < width {
                let padding = width - buf.len();
                if left_align {
                    result.push_str(&buf);
                    let pad_char = if pad_char == '0' { ' ' } else { pad_char };
                    for _ in 0..padding {
                        result.push(pad_char);
                    }
                } else {
                    // Zeros go between a number's sign and its digits: `%05d` of -3 is `-0003`.
                    let signed = pad_char == '0'
                        && matches!(specifier, b'd' | b'e' | b'E' | b'f' | b'F')
                        && buf.starts_with(['+', '-']);
                    let digits = if signed {
                        result.push_str(&buf[..1]);
                        &buf[1..]
                    } else {
                        buf.as_str()
                    };

                    for _ in 0..padding {
                        result.push(pad_char);
                    }
                    result.push_str(digits);
                }
            } else {
                result.push_str(&buf);
            }
        }
    }

    Some(result)
}

/// Extract a float value from a type union, accepting either a literal float or literal int.
fn get_float_value(t: &TUnion) -> Option<f64> {
    if let Some(v) = t.get_single_literal_float_value() {
        Some(v)
    } else {
        t.get_single_literal_int_value().map(|v| v as f64)
    }
}

/// Insert a `+` sign after `e`/`E` in scientific notation if Rust omitted it.
/// Only scans bytes from `start` onward.
fn normalize_scientific_in_place(s: &mut String, start: usize) {
    let bytes = s.as_bytes();
    for j in start..bytes.len() {
        if bytes[j] == b'e' || bytes[j] == b'E' {
            if j + 1 < bytes.len() && bytes[j + 1] != b'+' && bytes[j + 1] != b'-' {
                s.insert(j + 1, '+');
            }
            return;
        }
    }
}

fn analyze_min_length(
    format_str: &[u8],
    context: &ProviderContext<'_, '_, '_>,
    invocation: &InvocationInfo<'_, '_, '_>,
) -> usize {
    let bytes = format_str;
    let len = bytes.len();
    let mut i = 0;
    let mut min_len: usize = 0;
    let mut arg_index: usize = 1;

    while i < len {
        if bytes[i] != b'%' {
            let start = i;
            i += 1;
            while i < len && bytes[i] != b'%' {
                i += 1;
            }

            min_len += i - start;
            continue;
        }

        i += 1;
        if i >= len {
            return min_len;
        }

        if bytes[i] == b'%' {
            min_len += 1;
            i += 1;
            continue;
        }

        let position_start = i;
        let position = parse_number(bytes, &mut i);
        let position = if i > position_start && i < len && bytes[i] == b'$' {
            i += 1;
            Some(position)
        } else {
            i = position_start;
            None
        };

        // Skip flags.
        loop {
            if i >= len {
                return min_len;
            }

            match bytes[i] {
                b'-' | b'+' | b' ' | b'0' => i += 1,
                b'\'' => {
                    i += 2;
                    if i > len {
                        return min_len;
                    }
                }
                _ => break,
            }
        }

        let width = if i < len && bytes[i] == b'*' {
            i += 1;
            if !skip_argument_position(bytes, &mut i) {
                arg_index += 1;
            }

            0
        } else {
            parse_number(bytes, &mut i)
        };

        let precision = if i + 1 < len && bytes[i] == b'.' && bytes[i + 1] == b'*' {
            i += 2;
            if !skip_argument_position(bytes, &mut i) {
                arg_index += 1;
            }

            Some(0)
        } else {
            parse_precision(bytes, &mut i)
        };

        if i >= len {
            return min_len;
        }

        let specifier = bytes[i];
        i += 1;

        let specifier_min = match specifier {
            b's' => {
                let mut from_arg = argument_string_min_length(context, invocation, position.unwrap_or(arg_index));
                if let Some(prec) = precision {
                    from_arg = from_arg.min(prec);
                }

                from_arg
            }
            b'd' | b'u' | b'f' | b'F' | b'e' | b'E' | b'x' | b'X' | b'o' | b'b' | b'c' => 1,
            _ => 0,
        };

        if position.is_none() {
            arg_index += 1;
        }

        min_len += specifier_min.max(width);
    }

    min_len
}
