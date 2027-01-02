use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use crate::{round, square_root, to_i32};

const HALF_PI_PARTS: [f64; 4] = [
    f64::from_bits(0x3FF9_21FB_5400_0000),
    f64::from_bits(0x3E11_0B46_0000_0000),
    f64::from_bits(0x3C91_A626_3300_0000),
    f64::from_bits(0x3AE4_5C06_E0E6_8948),
];
const HALF_PI_LOW: f64 = f64::from_bits(0x3C91_A626_3314_5C07);
const LARGEST_EXACT: f64 = 1e5;

fn reduce(value: f64) -> (i32, f64) {
    let steps = if value.abs() < LARGEST_EXACT {
        round(value / FRAC_PI_2)
    } else {
        let rest = large_remainder(value);
        let steps = round(rest / FRAC_PI_2);
        return (
            to_i32(steps),
            rest - steps * FRAC_PI_2 - steps * HALF_PI_LOW,
        );
    };
    let rest = HALF_PI_PARTS
        .iter()
        .fold(value, |rest, part| rest - steps * part);
    (to_i32(steps % 4.0).rem_euclid(4), rest)
}

fn large_remainder(value: f64) -> f64 {
    let whole = 2.0 * PI;
    value % whole - crate::truncate(value / whole) * 4.0 * HALF_PI_LOW
}

fn sine_of(value: f64) -> f64 {
    let square = value * value;
    let mut sum = 0.0;
    let mut count = 19.0;
    while count > 1.0 {
        sum = (1.0 - sum) * square / (count * (count - 1.0));
        count -= 2.0;
    }
    value - value * sum
}

fn cosine_of(value: f64) -> f64 {
    let square = value * value;
    let mut sum = 0.0;
    let mut count = 18.0;
    while count > 2.0 {
        sum = (1.0 - sum) * square / (count * (count - 1.0));
        count -= 2.0;
    }
    let half = square * 0.5;
    let near = 1.0 - half;
    near + (1.0 - near - half + half * sum)
}

#[must_use]
pub fn sine(value: f64) -> f64 {
    if value == 0.0 {
        return value;
    }
    if !value.is_finite() {
        return f64::NAN;
    }
    let (quarter, rest) = reduce(value);
    match quarter & 3 {
        0 => sine_of(rest),
        1 => cosine_of(rest),
        2 => -sine_of(rest),
        _ => -cosine_of(rest),
    }
}

#[must_use]
pub fn cosine(value: f64) -> f64 {
    if !value.is_finite() {
        return f64::NAN;
    }
    match reduce(value) {
        (0 | 4 | -4, rest) => cosine_of(rest),
        (1 | -3, rest) => -sine_of(rest),
        (2 | -2, rest) => -cosine_of(rest),
        (_, rest) => sine_of(rest),
    }
}

#[must_use]
pub fn tangent(value: f64) -> f64 {
    if value == 0.0 {
        return value;
    }
    sine(value) / cosine(value)
}

#[must_use]
pub fn arc_tangent(value: f64) -> f64 {
    if value == 0.0 || value.is_nan() {
        return value;
    }
    let size = value.abs();
    let angle = if size > 1.0 {
        FRAC_PI_2 - small_arc(1.0 / size)
    } else {
        small_arc(size)
    };
    angle.copysign(value)
}

fn small_arc(value: f64) -> f64 {
    let (turned, base) = if value > 0.414_213_562_373_095 {
        ((value - 1.0) / (value + 1.0), FRAC_PI_4)
    } else {
        (value, 0.0)
    };
    let halved = turned / (1.0 + square_root(1.0 + turned * turned));
    let square = halved * halved;
    let mut sum = 0.0;
    let mut odd = 27.0;
    while odd >= 3.0 {
        sum = (1.0 / odd - sum) * square;
        odd -= 2.0;
    }
    base + 2.0 * (halved - halved * sum)
}

#[must_use]
pub fn arc_tangent_of(y: f64, x: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if y == 0.0 {
        return if x.is_sign_negative() {
            PI.copysign(y)
        } else {
            y
        };
    }
    if x == 0.0 {
        return FRAC_PI_2.copysign(y);
    }
    let angle = match (x.is_infinite(), y.is_infinite()) {
        (true, true) => FRAC_PI_4,
        (true, false) => 0.0,
        (false, true) => FRAC_PI_2,
        (false, false) => arc_tangent((y / x).abs()),
    };
    let angle = if x < 0.0 { PI - angle } else { angle };
    angle.copysign(y)
}

#[must_use]
pub fn arc_sine(value: f64) -> f64 {
    if value.abs() > 1.0 {
        return f64::NAN;
    }
    if value == 0.0 {
        return value;
    }
    arc_tangent_of(value, square_root((1.0 - value) * (1.0 + value)))
}

#[must_use]
pub fn arc_cosine(value: f64) -> f64 {
    if value.abs() > 1.0 {
        return f64::NAN;
    }
    2.0 * arc_tangent_of(square_root(1.0 - value), square_root(1.0 + value))
}
