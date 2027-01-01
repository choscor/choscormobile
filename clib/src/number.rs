use crate::text::{bytes, is_space};
use core::ffi::{c_char, c_double, c_int, c_ulong, c_ulonglong};
use core::sync::atomic::{AtomicI32, Ordering};

const MANTISSA_BITS: u32 = 52;
const MIDDLE: i32 = 1022;
const EXPONENT_MASK: u64 = 0x7FF;
const LARGEST_EXPONENT: i32 = 5000;
const OUT_OF_RANGE: i32 = 34;

static LAST_ERROR: AtomicI32 = AtomicI32::new(0);

pub fn split(value: f64) -> (f64, i32) {
    if value == 0.0 || !value.is_finite() {
        return (value, 0);
    }
    if value.is_subnormal() {
        let (fraction, exponent) = split(value * power_of_two(64));
        return (fraction, exponent - 64);
    }
    let bits = value.to_bits();
    let biased = (bits >> MANTISSA_BITS) & EXPONENT_MASK;
    let exponent = i32::try_from(biased).unwrap_or(0) - MIDDLE;
    let kept = bits & !(EXPONENT_MASK << MANTISSA_BITS);
    let half = 0.5_f64.to_bits();
    (f64::from_bits(kept | half), exponent)
}

fn without_fraction(value: f64) -> f64 {
    let (_, exponent) = split(value);
    if !value.is_finite() {
        return value;
    }
    let whole_bits = u32::try_from(exponent - 1);
    let mask = match whole_bits {
        Err(_) => 1 << 63,
        Ok(whole_bits) => !(u64::MAX >> 12).checked_shr(whole_bits).unwrap_or(0),
    };
    f64::from_bits(value.to_bits() & mask)
}

fn power_of_two(exponent: i32) -> f64 {
    let biased = u64::try_from(exponent + MIDDLE + 1).unwrap_or(0);
    f64::from_bits(biased << MANTISSA_BITS)
}

fn scale(mut value: f64, mut exponent: i32) -> f64 {
    while exponent > 1000 {
        value *= power_of_two(1000);
        exponent -= 1000;
    }
    while exponent < -900 {
        value *= power_of_two(-900);
        exponent += 900;
    }
    value * power_of_two(exponent)
}

fn sign(text: &[u8]) -> (bool, usize) {
    let spaces = text.iter().take_while(|byte| is_space(**byte)).count();
    match text.get(spaces) {
        Some(b'-') => (true, spaces + 1),
        Some(b'+') => (false, spaces + 1),
        _ => (false, spaces),
    }
}

fn digits(text: &[u8]) -> usize {
    text.iter().take_while(|byte| byte.is_ascii_digit()).count()
}

fn exponent(text: &[u8], marker: u8) -> (i32, usize) {
    if text.first().map(u8::to_ascii_lowercase) != Some(marker) {
        return (0, 0);
    }
    let signed = usize::from(matches!(text.get(1), Some(b'+' | b'-')));
    let count = digits(&text[1 + signed..]);
    if count == 0 {
        return (0, 0);
    }
    let size = text[1 + signed..][..count].iter().fold(0, |total, digit| {
        (total * 10 + i32::from(digit - b'0')).min(LARGEST_EXPONENT)
    });
    let value = if text[1] == b'-' { -size } else { size };
    (value, 1 + signed + count)
}

fn starts_with(text: &[u8], word: &[u8]) -> bool {
    text.get(..word.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(word))
}

fn from_sixteens(text: &[u8]) -> Option<(f64, usize)> {
    let mut mantissa = 0_u64;
    let mut shift = 0;
    let mut length = 0;
    let mut has_digit = false;
    let mut is_after_point = false;
    for byte in text {
        let digit = char::from(*byte).to_digit(16);
        match digit {
            None if *byte == b'.' && !is_after_point => is_after_point = true,
            None => break,
            Some(digit) => {
                has_digit = true;
                if mantissa >> 58 == 0 {
                    mantissa = mantissa << 4 | u64::from(digit);
                    shift -= if is_after_point { 4 } else { 0 };
                } else {
                    mantissa |= u64::from(digit != 0);
                    shift += if is_after_point { 0 } else { 4 };
                }
            }
        }
        length += 1;
    }
    let (power, more) = exponent(&text[length..], b'p');
    has_digit.then(|| (scale(rounded(mantissa), shift + power), length + more))
}

fn rounded(mantissa: u64) -> f64 {
    let [low, high] = [mantissa & 0xFFFF_FFFF, mantissa >> 32]
        .map(|part| f64::from(u32::try_from(part).unwrap_or(0)));
    high * 4_294_967_296.0 + low
}

fn from_tens(text: &[u8]) -> Option<(f64, usize)> {
    let whole = digits(text);
    let has_point = text.get(whole) == Some(&b'.');
    let fraction = if has_point {
        digits(&text[whole + 1..])
    } else {
        0
    };
    if whole + fraction == 0 {
        return None;
    }
    let plain = whole + usize::from(has_point) + fraction;
    let length = plain + exponent(&text[plain..], b'e').1;
    let value = str::from_utf8(&text[..length]).ok()?.parse().ok()?;
    Some((value, length))
}

pub fn read_number(text: &[u8]) -> (f64, usize) {
    let (is_negative, start) = sign(text);
    let rest = &text[start..];
    let found = if starts_with(rest, b"infinity") {
        Some((f64::INFINITY, 8))
    } else if starts_with(rest, b"inf") {
        Some((f64::INFINITY, 3))
    } else if starts_with(rest, b"nan") {
        Some((f64::NAN, 3))
    } else {
        starts_with(rest, b"0x")
            .then(|| from_sixteens(&rest[2..]))
            .flatten()
            .map(|(value, length)| (value, length + 2))
            .or_else(|| from_tens(rest))
    };
    found.map_or((0.0, 0), |(value, length)| {
        let value = if is_negative { -value } else { value };
        (value, start + length)
    })
}

pub fn read_whole(text: &[u8], base: c_int) -> (u64, usize) {
    let (is_negative, mut start) = sign(text);
    let mut base = u32::try_from(base).unwrap_or(0);
    let is_sixteen = starts_with(&text[start..], b"0x")
        && text.get(start + 2).is_some_and(u8::is_ascii_hexdigit);
    if is_sixteen && matches!(base, 0 | 16) {
        start += 2;
        base = 16;
    } else if base == 0 {
        base = if text.get(start) == Some(&b'0') {
            8
        } else {
            10
        };
    }
    if !(2..=36).contains(&base) {
        return (0, 0);
    }
    let mut total = Some(0_u64);
    let mut length = start;
    while let Some(digit) = text
        .get(length)
        .and_then(|byte| char::from(*byte).to_digit(base))
    {
        total = total
            .and_then(|total| total.checked_mul(base.into()))
            .and_then(|total| total.checked_add(digit.into()));
        length += 1;
    }
    if length == start {
        return (0, 0);
    }
    let value = match total {
        None => {
            LAST_ERROR.store(OUT_OF_RANGE, Ordering::Relaxed);
            u64::MAX
        }
        Some(total) if is_negative => total.wrapping_neg(),
        Some(total) => total,
    };
    (value, length)
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub const extern "C" fn __errno_location() -> *mut c_int {
    LAST_ERROR.as_ptr()
}

unsafe fn finish(text: *const c_char, end: *mut *mut c_char, length: usize) {
    if !end.is_null() {
        unsafe { *end = text.add(length).cast_mut() };
    }
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strtod(text: *const c_char, end: *mut *mut c_char) -> c_double {
    let (value, length) = read_number(unsafe { bytes(text) });
    unsafe { finish(text, end, length) };
    value
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strtoul(
    text: *const c_char,
    end: *mut *mut c_char,
    base: c_int,
) -> c_ulong {
    let (value, length) = read_whole(unsafe { bytes(text) }, base);
    unsafe { finish(text, end, length) };
    value
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn strtoull(
    text: *const c_char,
    end: *mut *mut c_char,
    base: c_int,
) -> c_ulonglong {
    let (value, length) = read_whole(unsafe { bytes(text) }, base);
    unsafe { finish(text, end, length) };
    value
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn frexp(value: c_double, exponent: *mut c_int) -> c_double {
    let (fraction, power) = split(value);
    unsafe { *exponent = power };
    fraction
}

#[cfg_attr(target_os = "none", unsafe(no_mangle))]
pub unsafe extern "C" fn modf(value: c_double, whole: *mut c_double) -> c_double {
    let kept = without_fraction(value);
    unsafe { *whole = kept };
    let rest = if value.is_infinite() {
        0.0
    } else {
        value - kept
    };
    rest.copysign(value)
}
