use super::method;
use crate::heap::Value;
use crate::numbers;
use crate::run::{Call, Done, Engine, Native};
use crate::shape::Flags;
use alloc::vec::Vec;
use choscormobile_math as math;

macro_rules! one {
    ($name:literal, $work:expr) => {
        method($name, 1, |engine, call| {
            let work: fn(f64) -> f64 = $work;
            let value = engine.argument(call, 0);
            Ok(Value::Number(work(engine.to_number(value)?)))
        })
    };
}

static METHODS: &[Native] = &[
    one!("abs", f64::abs),
    one!("acos", math::arc_cosine),
    one!("acosh", |value| math::ln(
        value + math::square_root(value - 1.0) * math::square_root(value + 1.0)
    )),
    one!("asin", math::arc_sine),
    one!("asinh", area_sine),
    one!("atan", math::arc_tangent),
    one!("atanh", |value| {
        if value == 0.0 {
            value
        } else {
            0.5 * math::ln_one_more(2.0 * value / (1.0 - value))
        }
    }),
    one!("cbrt", math::cube_root),
    one!("ceil", math::ceil),
    one!("cos", math::cosine),
    one!("cosh", |value| f64::midpoint(
        math::exp(value),
        math::exp(-value)
    )),
    one!("exp", math::exp),
    one!("expm1", math::exp_less_one),
    one!("floor", math::floor),
    one!("fround", |value| f64::from(narrow(value))),
    one!("log", math::ln),
    one!("log1p", math::ln_one_more),
    one!("log10", logarithm_10),
    one!("log2", logarithm_2),
    one!("round", |value| {
        if value.abs() >= 4_503_599_627_370_496.0 || value.is_nan() || value == 0.0 {
            return value;
        }
        let whole = math::floor(value);
        let rounded = if value - whole >= 0.5 {
            whole + 1.0
        } else {
            whole
        };
        rounded.copysign(value)
    }),
    one!("sign", |value| {
        if value.is_nan() || value == 0.0 {
            value
        } else {
            1.0_f64.copysign(value)
        }
    }),
    one!("sin", math::sine),
    one!("sinh", hyperbolic_sine),
    one!("sqrt", math::square_root),
    one!("tan", math::tangent),
    one!("tanh", hyperbolic_tangent),
    one!("trunc", math::truncate),
    one!("clz32", |value| f64::from(
        numbers::to_u32(value).leading_zeros()
    )),
    one!("f16round", |value| super::views::from_half(
        super::views::to_half(value)
    )),
    method("atan2", 2, |engine, call| {
        let (one, two) = two_numbers(engine, call)?;
        Ok(Value::Number(math::arc_tangent_of(one, two)))
    }),
    method("imul", 2, |engine, call| {
        let (one, two) = two_numbers(engine, call)?;
        let product = numbers::to_i32(one).wrapping_mul(numbers::to_i32(two));
        Ok(Value::Number(product.into()))
    }),
    method("pow", 2, |engine, call| {
        let (one, two) = two_numbers(engine, call)?;
        Ok(Value::Number(crate::run::power(one, two)))
    }),
    method("hypot", 2, |engine, call| {
        let all = all_numbers(engine, call)?;
        if all.iter().any(|value| value.is_infinite()) {
            return Ok(Value::Number(f64::INFINITY));
        }
        let most = all.iter().fold(0.0, |most: f64, value| {
            if most.is_nan() || value.is_nan() {
                f64::NAN
            } else {
                most.max(value.abs())
            }
        });
        if most == 0.0 || most.is_nan() {
            return Ok(Value::Number(most));
        }
        let (mut sum, mut error) = (0.0, 0.0);
        for value in all {
            let part = value / most * (value / most) - error;
            let next = sum + part;
            error = next - sum - part;
            sum = next;
        }
        Ok(Value::Number(math::square_root(sum) * most))
    }),
    method("max", 2, |engine, call| {
        let all = all_numbers(engine, call)?;
        let most = all.into_iter().fold(f64::NEG_INFINITY, |most, value| {
            if most.is_nan() || value.is_nan() {
                f64::NAN
            } else if value > most || value == most && most.is_sign_negative() {
                value
            } else {
                most
            }
        });
        Ok(Value::Number(most))
    }),
    method("min", 2, |engine, call| {
        let all = all_numbers(engine, call)?;
        let least = all.into_iter().fold(f64::INFINITY, |least, value| {
            if least.is_nan() || value.is_nan() {
                f64::NAN
            } else if value < least || value == least && value.is_sign_negative() {
                value
            } else {
                least
            }
        });
        Ok(Value::Number(least))
    }),
    method("random", 0, |engine, _| {
        let mut seed = engine.seed;
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        engine.seed = seed;
        let value = seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        Ok(Value::Number(
            numbers::from_u64(value) / 9_007_199_254_740_992.0,
        ))
    }),
    method("sumPrecise", 1, |engine, call| {
        let values = engine.argument(call, 0);
        let mut partials: Vec<f64> = Vec::new();
        let (mut special, mut is_plain, mut is_minus) = (0.0_f64, true, true);
        engine.each(values, |engine, value| {
            let Value::Number(mut value) = value else {
                return Err(engine.wrong("Math.sumPrecise requires numbers"));
            };
            is_minus &= value == 0.0 && value.is_sign_negative();
            if !value.is_finite() {
                special += value;
                is_plain = false;
                return Ok(true);
            }
            let mut kept = 0;
            for place in 0..partials.len() {
                let mut other = partials[place];
                if value.abs() < other.abs() {
                    core::mem::swap(&mut value, &mut other);
                }
                let high = value + other;
                let low = other - (high - value);
                if low != 0.0 {
                    partials[kept] = low;
                    kept += 1;
                }
                value = high;
            }
            partials.truncate(kept);
            partials.push(value);
            Ok(true)
        })?;
        if !is_plain {
            return Ok(Value::Number(special));
        }
        if is_minus {
            return Ok(Value::Number(-0.0));
        }
        Ok(Value::Number(total(&partials)))
    }),
];

#[expect(clippy::cast_possible_truncation)]
pub const fn narrow(value: f64) -> f32 {
    value as f32
}

fn area_sine(value: f64) -> f64 {
    let size = value.abs();
    if size == 0.0 || !size.is_finite() {
        return value;
    }
    let result = if size > 1e150 {
        math::ln(size) + core::f64::consts::LN_2
    } else {
        let square = size * size;
        math::ln_one_more(size + square / (1.0 + math::square_root(square + 1.0)))
    };
    result.copysign(value)
}

fn hyperbolic_sine(value: f64) -> f64 {
    if value == 0.0 {
        return value;
    }
    let size = value.abs();
    if size > 700.0 {
        let half = math::exp(size / 2.0);
        return (half / 2.0 * half).copysign(value);
    }
    let less = math::exp_less_one(size);
    (f64::midpoint(less, less / (less + 1.0))).copysign(value)
}

fn hyperbolic_tangent(value: f64) -> f64 {
    if value == 0.0 || value.is_nan() {
        return value;
    }
    let size = value.abs();
    if size > 22.0 {
        return 1.0_f64.copysign(value);
    }
    let less = math::exp_less_one(2.0 * size);
    (less / (less + 2.0)).copysign(value)
}

fn logarithm_2(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return math::ln(value);
    }
    let (part, power) = math::split(value);
    f64::from(power) + math::ln(part) / core::f64::consts::LN_2
}

fn logarithm_10(value: f64) -> f64 {
    let result = math::ln(value) / core::f64::consts::LN_10;
    let whole = math::round(result);
    if (result - whole).abs() < 1e-9 && math::power(10.0, whole) == value {
        return whole;
    }
    result
}

fn total(partials: &[f64]) -> f64 {
    let Some((last, rest)) = partials.split_last() else {
        return 0.0;
    };
    let mut high = *last;
    for (place, part) in rest.iter().enumerate().rev() {
        let before = high;
        high = before + part;
        let low = part - (high - before);
        if low != 0.0 {
            let is_split = place > 0 && (low < 0.0) == (rest[place - 1] < 0.0);
            let double = low * 2.0;
            let next = high + double;
            if is_split && next - high == double {
                high = next;
            }
            break;
        }
    }
    high + 0.0
}

fn two_numbers(engine: &mut Engine, call: &Call) -> Done<(f64, f64)> {
    let (one, two) = (engine.argument(call, 0), engine.argument(call, 1));
    Ok((engine.to_number(one)?, engine.to_number(two)?))
}

fn all_numbers(engine: &mut Engine, call: &Call) -> Done<Vec<f64>> {
    let values = engine.arguments(call, 0);
    let numbers = values.into_iter().map(|value| engine.to_number(value));
    numbers.collect()
}

pub fn prepare(engine: &mut Engine) {
    let object = engine.new_object();
    for (name, value) in [
        ("E", core::f64::consts::E),
        ("LN10", core::f64::consts::LN_10),
        ("LN2", core::f64::consts::LN_2),
        ("LOG10E", core::f64::consts::LOG10_E),
        ("LOG2E", core::f64::consts::LOG2_E),
        ("PI", core::f64::consts::PI),
        ("SQRT1_2", core::f64::consts::FRAC_1_SQRT_2),
        ("SQRT2", core::f64::consts::SQRT_2),
    ] {
        engine.add_value(object, name, Value::Number(value), Flags::NONE);
    }
    engine.add_methods(object, METHODS);
    engine.add_tag(object, "Math");
    engine.add_global("Math", Value::Object(object));
}
