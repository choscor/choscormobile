use core::f64::consts::{LN_2, SQRT_2};

use crate::{round, scale, split, to_i32, truncate};

const LN_2_HIGH: f64 = f64::from_bits(0x3FE6_2E42_FEE0_0000);
const LN_2_LOW: f64 = f64::from_bits(0x3DEA_39EF_3579_3C76);
const LARGEST_POWER: f64 = 710.0;
const SMALLEST_POWER: f64 = -746.0;

#[must_use]
pub fn square_root(value: f64) -> f64 {
    if value < 0.0 {
        return f64::NAN;
    }
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let (fraction, exponent) = split(value);
    let (fraction, exponent) = if exponent % 2 == 0 {
        (fraction, exponent)
    } else {
        (fraction * 2.0, exponent - 1)
    };
    let guess = 0.417_319_8 + 0.590_178_53 * fraction;
    let root = (0..4).fold(guess, |root, _| f64::midpoint(root, fraction / root));
    scale(nearest(root, fraction), exponent / 2)
}

fn product(one: f64, two: f64) -> (f64, f64) {
    const SPLITTER: f64 = 134_217_729.0;
    let halves = |value: f64| {
        let large = value * SPLITTER;
        let high = large - (large - value);
        (high, value - high)
    };
    let whole = one * two;
    let ((high, low), (other_high, other_low)) = (halves(one), halves(two));
    let rest = high * other_high - whole + high * other_low + low * other_high + low * other_low;
    (whole, rest)
}

fn nearest(root: f64, value: f64) -> f64 {
    let (square, rest) = product(root, root);
    root + (value - square - rest) / (2.0 * root)
}

#[must_use]
pub fn cube_root(value: f64) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let (fraction, exponent) = split(value.abs());
    let third = exponent.div_euclid(3);
    let fraction = scale(fraction, exponent - third * 3);
    let guess = 0.6 + 0.35 * fraction;
    let root = (0..6).fold(guess, |root, _| {
        root - (root * root * root - fraction) / (3.0 * root * root)
    });
    scale(root, third).copysign(value)
}

#[must_use]
pub fn hypotenuse(one: f64, two: f64) -> f64 {
    let (one, two) = (one.abs(), two.abs());
    let most = one.max(two);
    if one.is_infinite() || two.is_infinite() {
        return f64::INFINITY;
    }
    if most == 0.0 || one.is_nan() || two.is_nan() {
        return one + two;
    }
    let (one, two) = (one / most, two / most);
    most * square_root(one * one + two * two)
}

fn exp_near_zero(value: f64) -> f64 {
    let mut term = 1.0;
    let mut sum = 0.0;
    let mut count = 1.0;
    while count < 19.0 {
        term *= value / count;
        sum += term;
        count += 1.0;
    }
    sum
}

fn exp_of(high: f64, low: f64) -> f64 {
    if high.is_nan() {
        return high;
    }
    if high > LARGEST_POWER {
        return f64::INFINITY;
    }
    if high < SMALLEST_POWER {
        return 0.0;
    }
    let steps = round(high / LN_2);
    let rest = high - steps * LN_2_HIGH - steps * LN_2_LOW + low;
    scale(1.0 + exp_near_zero(rest), to_i32(steps))
}

#[must_use]
pub fn exp(value: f64) -> f64 {
    exp_of(value, 0.0)
}

#[must_use]
pub fn exp_less_one(value: f64) -> f64 {
    if value.abs() < 0.7 {
        return if value == 0.0 {
            value
        } else {
            exp_near_zero(value)
        };
    }
    exp(value) - 1.0
}

fn ln_parts(value: f64) -> (f64, f64) {
    let (fraction, exponent) = split(value);
    let (fraction, exponent) = if fraction < SQRT_2 / 2.0 {
        (fraction * 2.0, exponent - 1)
    } else {
        (fraction, exponent)
    };
    let steps = f64::from(exponent);
    let above = fraction - 1.0;
    let sum = fraction + 1.0;
    let ratio = above / sum;
    let (whole, rest) = product(ratio, sum);
    let dropped = ratio * (fraction - (sum - 1.0));
    let correction = (above - whole - rest - dropped) / sum;
    let square = ratio * ratio;
    let mut tail = 0.0;
    let mut odd = 27.0;
    while odd >= 3.0 {
        tail = tail * square + 1.0 / odd;
        odd -= 2.0;
    }
    let low = 2.0 * (ratio * square * tail + correction) + steps * LN_2_LOW;
    let (first, second) = (steps * LN_2_HIGH, 2.0 * ratio);
    let high = first + second;
    let lost = if first.abs() > second.abs() {
        first - high + second
    } else {
        second - high + first
    };
    let low = low + lost;
    let total = high + low;
    (total, high - total + low)
}

#[must_use]
pub fn ln(value: f64) -> f64 {
    if value.is_nan() || value < 0.0 {
        return f64::NAN;
    }
    if value == 0.0 {
        return f64::NEG_INFINITY;
    }
    if value.is_infinite() {
        return value;
    }
    ln_parts(value).0
}

#[must_use]
pub fn ln_one_more(value: f64) -> f64 {
    let sum = 1.0 + value;
    if value.abs() > 0.5 || sum == 1.0 {
        return if value == 0.0 || sum == 1.0 {
            value
        } else {
            ln(sum)
        };
    }
    ln(sum) + (value - (sum - 1.0)) / sum
}

fn whole_power(base: f64, count: u32) -> f64 {
    let (mut result, mut base, mut count) = (1.0, base, count);
    while count > 0 {
        if count & 1 == 1 {
            result *= base;
        }
        base *= base;
        count >>= 1;
    }
    result
}

#[must_use]
pub fn power(base: f64, exponent: f64) -> f64 {
    if exponent == 0.0 {
        return 1.0;
    }
    if base.is_nan() || exponent.is_nan() {
        return f64::NAN;
    }
    let size = base.abs();
    if exponent.is_infinite() {
        return if size == 1.0 {
            1.0
        } else if (size > 1.0) == (exponent > 0.0) {
            f64::INFINITY
        } else {
            0.0
        };
    }
    let is_whole = truncate(exponent) == exponent;
    let is_odd = is_whole && exponent.abs() < 9_007_199_254_740_992.0 && exponent % 2.0 != 0.0;
    let signed = |result: f64| {
        if is_odd && base.is_sign_negative() {
            -result
        } else {
            result
        }
    };
    if size == 0.0 || size.is_infinite() {
        let is_large = size.is_infinite() == (exponent > 0.0);
        return signed(if is_large { f64::INFINITY } else { 0.0 });
    }
    if base < 0.0 && !is_whole {
        return f64::NAN;
    }
    if is_whole && (0.0..=16.0).contains(&exponent) {
        let count = to_i32(exponent).unsigned_abs();
        return whole_power(base, count);
    }
    if exponent == 0.5 {
        return square_root(base);
    }
    let (high, low) = ln_parts(size);
    let (whole, rest) = product(high, exponent);
    if !whole.is_finite() || whole.abs() > 800.0 {
        return signed(if whole > 0.0 { f64::INFINITY } else { 0.0 });
    }
    signed(exp_of(whole, rest + low * exponent))
}
