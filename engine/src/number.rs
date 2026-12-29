//! The reading of a text as a C integer and as a C double (`specs/engine.md`, 4.10).

/// The powers of ten that a double holds exactly.
const POWERS: [f64; 23] =
    [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22];

fn skip_space(mut text: &[u8]) -> &[u8] {
    while let [b' ' | 9..=13, rest @ ..] = text {
        text = rest;
    }
    text
}

/// Whether a text starts with a minus, and the text after its sign.
fn split_sign(text: &[u8]) -> (bool, &[u8]) {
    match text {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        _ => (false, text),
    }
}

/// Takes the digits at the start of a text, and gives the text after them.
fn read_digits(mut text: &[u8], mut take: impl FnMut(u8)) -> &[u8] {
    while let [digit @ b'0'..=b'9', rest @ ..] = text {
        take(digit - b'0');
        text = rest;
    }
    text
}

fn starts_with_digit(text: &[u8]) -> bool {
    matches!(text, [b'0'..=b'9', ..])
}

pub fn read_int(text: &[u8]) -> i32 {
    let (is_negative, text) = split_sign(skip_space(text));
    let mut value = 0u32;
    read_digits(text, |digit| value = value.wrapping_mul(10).wrapping_add(digit as u32));
    (if is_negative { value.wrapping_neg() } else { value }) as i32
}

/// The digits of a number as an integer of up to 19 of them.
struct Mantissa {
    value: u64,
    digits: u32,
}

impl Mantissa {
    /// Whether there was room for the digit.
    fn push(&mut self, digit: u8) -> bool {
        let has_room = self.digits < 19;
        if has_room {
            self.value = self.value * 10 + digit as u64;
            if self.value != 0 {
                self.digits += 1;
            }
        }
        has_room
    }
}

pub fn read_double(text: &[u8]) -> f64 {
    let (is_negative, text) = split_sign(skip_space(text));
    let mut mantissa = Mantissa { value: 0, digits: 0 };
    let mut exponent = 0i32;
    let mut rest = read_digits(text, |digit| {
        if !mantissa.push(digit) {
            exponent += 1;
        }
    });
    let has_whole = starts_with_digit(text);
    let mut has_fraction = false;
    if let [b'.', fraction @ ..] = rest {
        has_fraction = starts_with_digit(fraction);
        if has_whole || has_fraction {
            rest = read_digits(fraction, |digit| {
                if mantissa.push(digit) {
                    exponent -= 1;
                }
            });
        }
    }
    if !has_whole && !has_fraction {
        return 0.0;
    }
    if let [b'e' | b'E', rest @ ..] = rest {
        exponent += read_exponent(rest);
    }
    let value = scale(mantissa.value, exponent);
    if is_negative {
        -value
    } else {
        value
    }
}

/// One of more than 4 digits is cut to a number that is still past every double.
fn read_exponent(text: &[u8]) -> i32 {
    let (is_negative, text) = split_sign(text);
    let mut value = 0;
    read_digits(text, |digit| {
        if value < 10000 {
            value = value * 10 + digit as i32;
        }
    });
    if is_negative {
        -value
    } else {
        value
    }
}

fn scale(mantissa: u64, mut exponent: i32) -> f64 {
    let mut value = mantissa as f64;
    if mantissa < 1 << 53 {
        // Both factors are exact: one rounding, the nearest double.
        if let Some(&power) = POWERS.get(exponent.unsigned_abs() as usize) {
            return if exponent < 0 { value / power } else { value * power };
        }
    }
    // Not the nearest double: the powers are applied one step at a time.
    while exponent > 0 && value < 1e300 {
        value *= 10.0;
        exponent -= 1;
    }
    while exponent < 0 && value > 1e-300 {
        value /= 10.0;
        exponent += 1;
    }
    value
}
