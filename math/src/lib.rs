#![no_std]
#![expect(clippy::float_arithmetic, clippy::float_cmp)]

mod power;
mod turn;

pub use power::{cube_root, exp, exp_less_one, hypotenuse, ln, ln_one_more, power, square_root};
pub use turn::{arc_cosine, arc_sine, arc_tangent, arc_tangent_of, cosine, sine, tangent};

const FRACTION_BITS: u32 = 52;
const SIGN: u64 = 1 << 63;
const HIGHEST_EXPONENT: i32 = 0x7FF;
const BIAS: i32 = 1023;

fn biased_exponent(value: f64) -> i32 {
    i32::try_from(value.to_bits() >> FRACTION_BITS & 0x7FF).unwrap_or(0)
}

#[must_use]
pub fn truncate(value: f64) -> f64 {
    let exponent = biased_exponent(value) - BIAS;
    if exponent >= FRACTION_BITS.cast_signed() {
        return value;
    }
    if exponent < 0 {
        return f64::from_bits(value.to_bits() & SIGN);
    }
    let fraction = (1_u64 << (FRACTION_BITS.cast_signed() - exponent)) - 1;
    f64::from_bits(value.to_bits() & !fraction)
}

#[must_use]
pub fn floor(value: f64) -> f64 {
    let whole = truncate(value);
    if whole > value { whole - 1.0 } else { whole }
}

#[must_use]
pub fn ceil(value: f64) -> f64 {
    -floor(-value)
}

#[must_use]
pub fn round(value: f64) -> f64 {
    let whole = floor(value);
    let rounded = if value - whole >= 0.5 {
        whole + 1.0
    } else {
        whole
    };
    rounded.copysign(value)
}

#[must_use]
pub fn round_even(value: f64) -> f64 {
    let whole = floor(value);
    let rest = value - whole;
    let is_odd = whole % 2.0 != 0.0;
    let up = rest > 0.5 || rest >= 0.5 && is_odd;
    (if up { whole + 1.0 } else { whole }).copysign(value)
}

#[must_use]
pub fn two_to(exponent: i32) -> f64 {
    let biased = exponent + BIAS;
    if biased >= HIGHEST_EXPONENT {
        return f64::INFINITY;
    }
    if biased <= 0 {
        let shift = FRACTION_BITS.cast_signed() - 1 + biased;
        return u32::try_from(shift).map_or(0.0, |shift| f64::from_bits(1 << shift));
    }
    f64::from_bits(u64::try_from(biased).unwrap_or(0) << FRACTION_BITS)
}

#[must_use]
pub fn scale(value: f64, exponent: i32) -> f64 {
    let first = exponent.clamp(-900, 900);
    let rest = (exponent - first).clamp(-900, 900);
    value * two_to(first) * two_to(rest)
}

#[must_use]
pub fn split(value: f64) -> (f64, i32) {
    let exponent = biased_exponent(value);
    if value == 0.0 || exponent == HIGHEST_EXPONENT {
        return (value, 0);
    }
    if exponent == 0 {
        let (fraction, power) = split(value * two_to(64));
        return (fraction, power - 64);
    }
    let bits = value.to_bits() & !(0x7FF << FRACTION_BITS) | 0x3FE << FRACTION_BITS;
    (f64::from_bits(bits), exponent - BIAS + 1)
}

#[expect(clippy::cast_possible_truncation)]
const fn to_i32(value: f64) -> i32 {
    value as i32
}

#[must_use]
pub fn wrap(value: f64, step: f64) -> f64 {
    let rest = value % step;
    if rest < 0.0 { rest + step } else { rest }
}
