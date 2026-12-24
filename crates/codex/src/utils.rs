/// Checks if a byte sequence is a numeric string as PHP defines it.
///
/// That is optional whitespace, an optional sign, digits with an optional fraction, an optional exponent, and
/// optional whitespace. `INF`, `NAN` and hexadecimal are not numeric; `0e5` and `.5` are.
#[must_use]
pub fn str_is_numeric(input: &[u8]) -> bool {
    let number = trim_ascii(input);
    let digits_from = |start: usize| number[start..].iter().take_while(|byte| byte.is_ascii_digit()).count();

    let mut offset = usize::from(matches!(number.first(), Some(b'+' | b'-')));
    let integer_digits = digits_from(offset);
    offset += integer_digits;

    let mut fraction_digits = 0;
    if number.get(offset) == Some(&b'.') {
        fraction_digits = digits_from(offset + 1);
        offset += 1 + fraction_digits;
    }

    if integer_digits + fraction_digits == 0 {
        return false;
    }

    if matches!(number.get(offset), Some(b'e' | b'E')) {
        offset += 1;
        offset += usize::from(matches!(number.get(offset), Some(b'+' | b'-')));

        let exponent_digits = digits_from(offset);
        if exponent_digits == 0 {
            return false;
        }

        offset += exponent_digits;
    }

    offset == number.len()
}

/// Strips the whitespace PHP allows around a numeric string: space, `\t`, `\n`, `\r`, `\v` and `\f`.
fn trim_ascii(input: &[u8]) -> &[u8] {
    let is_space = |byte: &u8| matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C);
    let start = input.iter().position(|byte| !is_space(byte)).unwrap_or(input.len());
    let end = input.iter().rposition(|byte| !is_space(byte)).map_or(start, |last| last + 1);

    &input[start..end]
}

/// `base ** exponent` for ints as PHP computes it: square and multiply in ints, then in floats from the first
/// overflow, as php-src's `pow_function_base` does. `Err` holds the float result.
///
/// # Errors
///
/// Returns the float PHP gives when the result leaves the int range.
pub fn php_integer_power(base: i64, exponent: u64) -> Result<i64, f64> {
    if exponent == 0 {
        return Ok(1);
    }

    let (mut result, mut square, mut remaining) = (1i64, base, exponent);
    while remaining >= 1 {
        if remaining % 2 == 1 {
            remaining -= 1;
            match result.checked_mul(square) {
                Some(product) => result = product,
                None => return Err(result as f64 * square as f64 * (square as f64).powf(remaining as f64)),
            }
        } else {
            remaining /= 2;
            match square.checked_mul(square) {
                Some(product) => square = product,
                None => return Err(result as f64 * (square as f64 * square as f64).powf(remaining as f64)),
            }
        }
    }

    Ok(result)
}
