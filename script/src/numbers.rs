use crate::letters::Letters;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use choscormobile_math as math;
use core::fmt::Write as _;

#[must_use]
pub fn in_radix(digits: &[u8], radix: u32) -> f64 {
    let value = |byte: u8| char::from(byte).to_digit(radix).unwrap_or(0);
    if radix == 10 {
        let text = str::from_utf8(digits).unwrap_or("0");
        return text.parse().unwrap_or(f64::NAN);
    }
    if !radix.is_power_of_two() {
        return digits.iter().fold(0.0, |sum, digit| {
            sum * f64::from(radix) + f64::from(value(*digit))
        });
    }
    let size = radix.trailing_zeros();
    let bits = digits
        .iter()
        .flat_map(|digit| (0..size).rev().map(move |at| value(*digit) >> at & 1));
    let (mut whole, mut more, mut rest) = (0_u64, 0_i32, 0_u32);
    let (mut half, mut count) = (0, 0);
    for bit in bits {
        if whole >> 52 == 0 {
            whole = whole << 1 | u64::from(bit);
            continue;
        }
        more = more.saturating_add(1);
        if count == 0 {
            half = bit;
        } else {
            rest |= bit;
        }
        count = 1;
    }
    if half == 1 && (rest == 1 || whole & 1 == 1) {
        whole += 1;
    }
    math::scale(from_u64(whole), more)
}

#[must_use]
pub fn from_u64(value: u64) -> f64 {
    let [low, high] = [value & 0xFFFF_FFFF, value >> 32];
    let part = |part: u64| f64::from(u32::try_from(part).unwrap_or(0));
    part(high) * 4_294_967_296.0 + part(low)
}

#[must_use]
pub fn from_usize(value: usize) -> f64 {
    u32::try_from(value).map_or_else(|_| from_u64(value as u64), f64::from)
}

#[must_use]
#[expect(clippy::cast_possible_truncation)]
pub const fn cut(value: f64) -> i64 {
    value as i64
}

#[must_use]
pub fn to_i32(value: f64) -> i32 {
    to_u32(value).cast_signed()
}

#[must_use]
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn to_u32(value: f64) -> u32 {
    const SAFE: f64 = 9_007_199_254_740_992.0;
    if (-SAFE..=SAFE).contains(&value) {
        return cut(value) as u32;
    }
    if !value.is_finite() {
        return 0;
    }
    let bits = value.to_bits();
    let power = i32::try_from(bits >> 52 & 0x7FF).unwrap_or(0) - 1075;
    let whole = bits & 0xF_FFFF_FFFF_FFFF | 1 << 52;
    let low = if power >= 64 {
        0
    } else {
        whole.checked_shl(power.unsigned_abs()).unwrap_or(0) as u32
    };
    if value < 0.0 { low.wrapping_neg() } else { low }
}

#[must_use]
pub fn to_index(value: f64) -> Option<u32> {
    if (0.0..4_294_967_295.0).contains(&value) {
        let index = u32::try_from(cut(value)).ok()?;
        if f64::from(index).to_bits() == value.to_bits() || value == 0.0 {
            return Some(index);
        }
    }
    None
}

#[must_use]
pub fn to_whole(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        math::truncate(value) + 0.0
    }
}

#[must_use]
pub fn to_usize(value: f64) -> usize {
    usize::try_from(cut(value.clamp(0.0, 9e15))).unwrap_or(0)
}

#[must_use]
pub fn from_letters(letters: &Letters) -> f64 {
    let text = letters.text();
    let is_space = |letter| crate::lexer::is_space(letter) || crate::lexer::is_line_end(letter);
    let text = text.trim_matches(is_space);
    if text.is_empty() {
        return 0.0;
    }
    let bytes = text.as_bytes();
    if let [b'0', kind, rest @ ..] = bytes {
        let radix = match kind {
            b'x' | b'X' => 16,
            b'o' | b'O' => 8,
            b'b' | b'B' => 2,
            _ => 0,
        };
        if radix != 0 {
            let is_right = |byte: &u8| char::from(*byte).is_digit(radix);
            return if !rest.is_empty() && rest.iter().all(is_right) {
                in_radix(rest, radix)
            } else {
                f64::NAN
            };
        }
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if unsigned == "Infinity" {
        return if bytes[0] == b'-' {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let is_plain = unsigned
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-'));
    if !is_plain {
        return f64::NAN;
    }
    text.parse().unwrap_or(f64::NAN)
}

#[must_use]
pub fn leading_float(letters: &Letters) -> f64 {
    let text = letters.text();
    let is_space = |letter| crate::lexer::is_space(letter) || crate::lexer::is_line_end(letter);
    let text = text.trim_start_matches(is_space);
    let bytes = text.as_bytes();
    let mut at = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    if text.get(at..).unwrap_or_default().starts_with("Infinity") {
        return if bytes[0] == b'-' {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let digits = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count()
    };
    let whole = digits(at);
    at += whole;
    let mut part = 0;
    if bytes.get(at) == Some(&b'.') {
        part = digits(at + 1);
        if part > 0 || whole > 0 {
            at += part + 1;
        }
    }
    if whole + part == 0 {
        return f64::NAN;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'+' | b'-')));
        let power = digits((at + 1 + sign).min(bytes.len()));
        if power > 0 {
            at += 1 + sign + power;
        }
    }
    text.get(..at)
        .unwrap_or_default()
        .parse()
        .unwrap_or(f64::NAN)
}

pub(crate) fn digits_of(value: f64) -> (Vec<u8>, i32) {
    let text = format!("{value:e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let digits = digits.bytes().filter(u8::is_ascii_digit).collect();
    (digits, power.parse::<i32>().unwrap_or(0) + 1)
}

#[must_use]
pub fn text_of(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value == 0.0 {
        return "0".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if value.abs() < 1e15 && math::truncate(value).to_bits() == value.to_bits() {
        return format!("{}", cut(value));
    }
    let (digits, point) = digits_of(value.abs());
    let mut text = String::new();
    if value < 0.0 {
        text.push('-');
    }
    let count = i32::try_from(digits.len()).unwrap_or(0);
    let digits = str::from_utf8(&digits).unwrap_or_default();
    let repeat = |count: i32| "0".repeat(usize::try_from(count).unwrap_or(0));
    if count <= point && point <= 21 {
        text += digits;
        text += &repeat(point - count);
    } else if 0 < point && point <= 21 {
        let (whole, part) = digits.split_at(usize::try_from(point).unwrap_or(0));
        write!(text, "{whole}.{part}").ok();
    } else if -6 < point && point <= 0 {
        write!(text, "0.{}{digits}", repeat(-point)).ok();
    } else {
        let (first, rest) = digits.split_at(1);
        let sign = if point > 0 { '+' } else { '-' };
        let power = (point - 1).abs();
        text += first;
        if !rest.is_empty() {
            text.push('.');
            text += rest;
        }
        write!(text, "e{sign}{power}").ok();
    }
    text
}

#[must_use]
pub fn letters_of(value: f64) -> Letters {
    Letters::of(&text_of(value))
}
