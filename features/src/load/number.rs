//! The integer and the double reading of a text.

fn skip_blanks(text: &[u8]) -> &[u8] {
    let blanks = text.iter().take_while(|byte| matches!(byte, b' ' | 9..=13)).count();
    &text[blanks..]
}

/// Whether the text starts with a `-`, and what follows its sign.
fn split_sign(text: &[u8]) -> (bool, &[u8]) {
    match text {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        _ => (false, text),
    }
}

/// The digits that the text starts with, and the rest.
fn split_digits(text: &[u8]) -> (&[u8], &[u8]) {
    text.split_at(text.iter().take_while(|byte| byte.is_ascii_digit()).count())
}

/// The digits at the start of the text, modulo 2^32.
pub fn int(text: &[u8]) -> i32 {
    let (negative, text) = split_sign(skip_blanks(text));
    let digits = text.iter().take_while(|byte| byte.is_ascii_digit());
    let value = digits.fold(0u32, |value, digit| value.wrapping_mul(10).wrapping_add((digit - b'0') as u32));
    if negative {
        value.wrapping_neg() as i32
    } else {
        value as i32
    }
}

pub fn double(text: &[u8]) -> f64 {
    /// From here on a digit no longer fits the mantissa.
    const FULL: u64 = 100_000_000_000_000_000;
    /// Far past every exponent a double has.
    const EXPONENT_LIMIT: i32 = 100_000;
    let (negative, text) = split_sign(skip_blanks(text));
    let mut mantissa = 0;
    let mut exponent = 0;
    let (whole, mut rest) = split_digits(text);
    for digit in whole {
        if mantissa < FULL {
            mantissa = mantissa * 10 + (digit - b'0') as u64;
        } else {
            exponent += 1;
        }
    }
    let mut has_digits = !whole.is_empty();
    if let [b'.', after @ ..] = rest {
        let (fraction, after) = split_digits(after);
        rest = after;
        has_digits |= !fraction.is_empty();
        for digit in fraction {
            if mantissa < FULL {
                mantissa = mantissa * 10 + (digit - b'0') as u64;
                exponent -= 1;
            }
        }
    }
    if !has_digits {
        return 0.0;
    }
    if let [b'e' | b'E' | b'd' | b'D', after @ ..] = rest {
        let (down, after) = split_sign(after);
        let mut given = 0;
        for digit in split_digits(after).0 {
            if given < EXPONENT_LIMIT {
                given = given * 10 + (digit - b'0') as i32;
            }
        }
        exponent += if down { -given } else { given };
    }
    let value = scale(mantissa, exponent);
    if negative {
        -value
    } else {
        value
    }
}

/// `mantissa` times 10 to the power of `exponent`.
fn scale(mantissa: u64, exponent: i32) -> f64 {
    let mut value = mantissa as f64;
    if mantissa == 0 {
        return value;
    }
    let mut left = exponent.unsigned_abs();
    if exponent > 0 {
        while left > 0 && value < 1.0e300 {
            value *= 10.0;
            left -= 1;
        }
        if left > 0 {
            value = f64::INFINITY;
        }
    } else {
        /// The powers of ten up to this one are doubles, and one division by them is exact.
        const EXACT_POWERS: u32 = 22;
        if left <= EXACT_POWERS {
            let mut divisor = 1.0;
            while left > 0 {
                divisor *= 10.0;
                left -= 1;
            }
            value /= divisor;
        }
        while left > 0 && value > 0.0 {
            value /= 10.0;
            left -= 1;
        }
    }
    value
}
