use super::{class, method};
use crate::heap::Value;
use crate::names;
use crate::numbers;
use crate::object::Kind;
use crate::run::{Call, Done, Engine, Known, Native};
use crate::shape::Flags;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use choscormobile_math as math;

static NUMBER: Native = class("Number", 1, |engine, call| {
    let value = engine.argument(call, 0);
    let number = if call.count == 0 {
        0.0
    } else {
        match engine.to_numeric(value)? {
            Value::Number(number) => number,
            Value::Big(big) => engine.heap.in_big(big).to_f64(),
            _ => f64::NAN,
        }
    };
    let Some(new_target) = call.new_target else {
        return Ok(Value::Number(number));
    };
    let prototype = engine.prototype_of(new_target, Known::Number)?;
    let object = engine.heap.plain(Some(prototype), Kind::Number(number));
    Ok(Value::Object(object))
});

static BOOLEAN: Native = class("Boolean", 1, |engine, call| {
    let value = engine.argument(call, 0);
    let value = engine.is_true(value);
    let Some(new_target) = call.new_target else {
        return Ok(Value::Bool(value));
    };
    let prototype = engine.prototype_of(new_target, Known::Bool)?;
    let object = engine.heap.plain(Some(prototype), Kind::Bool(value));
    Ok(Value::Object(object))
});

static BOOLEAN_METHODS: &[Native] = &[
    method("toString", 0, |engine, call| {
        let name = if engine.this_bool(call.this)? {
            names::TRUE
        } else {
            names::FALSE
        };
        Ok(engine.heap.atom_text(name))
    }),
    method("valueOf", 0, |engine, call| {
        engine.this_bool(call.this).map(Value::Bool)
    }),
];

fn is_whole(number: f64) -> bool {
    number.is_finite() && math::truncate(number).to_bits() == number.to_bits() || number == 0.0
}

const SAFE: f64 = 9_007_199_254_740_991.0;

fn check(engine: &Engine, call: &Call, test: fn(f64) -> bool) -> Value {
    match engine.argument(call, 0) {
        Value::Number(number) => Value::Bool(test(number)),
        _ => Value::Bool(false),
    }
}

static STATICS: &[Native] = &[
    method("isFinite", 1, |e, c| Ok(check(e, c, f64::is_finite))),
    method("isInteger", 1, |e, c| Ok(check(e, c, is_whole))),
    method("isNaN", 1, |e, c| Ok(check(e, c, f64::is_nan))),
    method("isSafeInteger", 1, |e, c| {
        Ok(check(e, c, |number| {
            is_whole(number) && number.abs() <= SAFE
        }))
    }),
];

static GLOBALS: &[Native] = &[
    method("parseFloat", 1, |engine, call| {
        let value = engine.argument(call, 0);
        let letters = engine.letters(value)?;
        Ok(Value::Number(numbers::leading_float(&letters)))
    }),
    method("parseInt", 2, |engine, call| {
        let (value, radix) = (engine.argument(call, 0), engine.argument(call, 1));
        let letters = engine.letters(value)?;
        let radix = numbers::to_i32(engine.to_number(radix)?);
        Ok(Value::Number(leading_whole(&letters.text(), radix)))
    }),
];

static METHODS: &[Native] = &[
    method("toExponential", 1, |engine, call| {
        let number = engine.this_number(call.this)?;
        let count = engine.argument(call, 0);
        let wanted = engine.to_whole(count)?;
        if !number.is_finite() {
            return Ok(engine.heap.str(&numbers::text_of(number)));
        }
        if !(0.0..=100.0).contains(&wanted) {
            return Err(engine.out_of_range("toExponential() argument must be between 0 and 100"));
        }
        let text = if count == Value::Undefined {
            exponential(&format!("{number:e}"))
        } else {
            let wanted = numbers::to_usize(wanted);
            exponential(&rounded_exponent(number, wanted))
        };
        Ok(engine.heap.str(&text))
    }),
    method("toFixed", 1, |engine, call| {
        let number = engine.this_number(call.this)?;
        let count = engine.argument(call, 0);
        let count = engine.to_whole(count)?;
        if !(0.0..=100.0).contains(&count) {
            return Err(engine.out_of_range("toFixed() digits argument must be between 0 and 100"));
        }
        if !number.is_finite() || number.abs() >= 1e21 {
            return Ok(engine.heap.str(&numbers::text_of(number)));
        }
        let text = fixed(number, numbers::to_usize(count));
        Ok(engine.heap.str(&text))
    }),
    method("toLocaleString", 0, |engine, call| {
        let number = engine.this_number(call.this)?;
        let options = engine.argument(call, 1);
        let text = engine.number_in_words(number, options)?;
        Ok(engine.heap.str(&text))
    }),
    method("toPrecision", 1, |engine, call| {
        let number = engine.this_number(call.this)?;
        let count = engine.argument(call, 0);
        let whole = engine.to_whole(count)?;
        if count == Value::Undefined || !number.is_finite() {
            return Ok(engine.heap.str(&numbers::text_of(number)));
        }
        if !(1.0..=100.0).contains(&whole) {
            return Err(engine.out_of_range("toPrecision() argument must be between 1 and 100"));
        }
        let text = precise(number, numbers::to_usize(whole));
        Ok(engine.heap.str(&text))
    }),
    method("toString", 1, |engine, call| {
        let number = engine.this_number(call.this)?;
        let radix = match engine.argument(call, 0) {
            Value::Undefined => 10.0,
            radix => engine.to_whole(radix)?,
        };
        if !(2.0..=36.0).contains(&radix) {
            return Err(engine.out_of_range("toString() radix must be between 2 and 36"));
        }
        let text = in_radix(number, numbers::to_u32(radix));
        Ok(engine.heap.str(&text))
    }),
    method("valueOf", 0, |engine, call| {
        engine.this_number(call.this).map(Value::Number)
    }),
];

pub fn prepare(engine: &mut Engine) {
    let parent = engine.known(Known::Object);
    let prototype = engine.heap.plain(Some(parent), Kind::Number(0.0));
    engine.set_known(Known::Number, prototype);
    let class = engine.add_class(&NUMBER, prototype, STATICS, METHODS);
    engine.add_global("Number", Value::Object(class));
    for (name, value) in [
        ("EPSILON", f64::EPSILON),
        ("MAX_SAFE_INTEGER", SAFE),
        ("MAX_VALUE", f64::MAX),
        ("MIN_SAFE_INTEGER", -SAFE),
        ("MIN_VALUE", f64::from_bits(1)),
        ("NaN", f64::NAN),
        ("NEGATIVE_INFINITY", f64::NEG_INFINITY),
        ("POSITIVE_INFINITY", f64::INFINITY),
    ] {
        engine.add_value(class, name, Value::Number(value), Flags::NONE);
    }
    engine.add_methods(engine.global, GLOBALS);
    for name in ["parseFloat", "parseInt"] {
        let atom = engine.heap.atoms.intern(name);
        let value = engine.own_data(engine.global, atom).unwrap_or_default();
        engine.add_value(class, name, value, Flags::HIDDEN);
    }
    let prototype = engine.heap.plain(Some(parent), Kind::Bool(false));
    engine.set_known(Known::Bool, prototype);
    let class = engine.add_class(&BOOLEAN, prototype, &[], BOOLEAN_METHODS);
    engine.add_global("Boolean", Value::Object(class));
}

fn leading_whole(text: &str, radix: i32) -> f64 {
    let is_space = |letter| crate::lexer::is_space(letter) || crate::lexer::is_line_end(letter);
    let text = text.trim_start_matches(is_space);
    let (is_negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let hex = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"));
    let (text, radix) = match (hex, radix) {
        (Some(rest), 0 | 16) => (rest, 16),
        (_, 0) => (text, 10),
        (_, 2..=36) => (text, radix.unsigned_abs()),
        _ => return f64::NAN,
    };
    let digits: Vec<u8> = text
        .bytes()
        .take_while(|byte| char::from(*byte).is_digit(radix))
        .collect();
    if digits.is_empty() {
        return f64::NAN;
    }
    let value = numbers::in_radix(&digits, radix);
    if is_negative { -value } else { value }
}

fn round_half_up(digits: &mut Vec<u8>, count: usize) -> bool {
    if digits.len() <= count {
        digits.resize(count, b'0');
        return false;
    }
    let is_up = digits[count] >= b'5';
    digits.truncate(count);
    if !is_up {
        return false;
    }
    for digit in digits.iter_mut().rev() {
        if *digit < b'9' {
            *digit += 1;
            return false;
        }
        *digit = b'0';
    }
    digits.insert(0, b'1');
    true
}

fn exact_digits(number: f64) -> (Vec<u8>, i32) {
    let text = format!("{:.1100}", number.abs());
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    let mut point = i32::try_from(whole.len()).unwrap_or(0);
    let digits: Vec<u8> = whole.bytes().chain(part.bytes()).collect();
    let zeros = digits.iter().take_while(|digit| **digit == b'0').count();
    if zeros == digits.len() {
        return (Vec::from(*b"0"), 1);
    }
    point -= i32::try_from(zeros).unwrap_or(0);
    (digits[zeros..].to_vec(), point)
}

fn text_from(digits: &[u8]) -> &str {
    str::from_utf8(digits).unwrap_or_default()
}

fn fixed(number: f64, count: usize) -> String {
    let (mut digits, mut point) = exact_digits(number);
    let kept = point + i32::try_from(count).unwrap_or(0);
    if kept < 0 {
        digits.clear();
        digits.resize(count + 1, b'0');
        point = 1;
    } else {
        let kept = usize::try_from(kept).unwrap_or(0);
        if round_half_up(&mut digits, kept) {
            point += 1;
        }
        if point <= 0 {
            let zeros = usize::try_from(1 - point).unwrap_or(0);
            digits.splice(0..0, core::iter::repeat_n(b'0', zeros));
            point = 1;
        }
    }
    let is_zero = digits.iter().all(|digit| *digit == b'0');
    let sign = if number < 0.0 && (!is_zero || number != 0.0) {
        "-"
    } else {
        ""
    };
    let (whole, part) = digits.split_at(usize::try_from(point).unwrap_or(0).min(digits.len()));
    let (whole, part) = (text_from(whole), text_from(part));
    if count == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{part}")
    }
}

fn rounded_exponent(number: f64, count: usize) -> String {
    let (mut digits, mut point) = exact_digits(number);
    if round_half_up(&mut digits, count + 1) {
        point += 1;
        digits.truncate(count + 1);
    }
    let sign = if number < 0.0 { "-" } else { "" };
    let (first, rest) = digits.split_at(1);
    let dot = if count == 0 { "" } else { "." };
    let (first, rest) = (text_from(first), text_from(rest));
    format!("{sign}{first}{dot}{rest}e{}", point - 1)
}

fn exponential(text: &str) -> String {
    let (digits, power) = text.split_once('e').unwrap_or((text, "0"));
    let sign = if power.starts_with('-') { "" } else { "+" };
    let digits = if digits == "-0" { "0" } else { digits };
    format!("{digits}e{sign}{power}")
}

fn precise(number: f64, count: usize) -> String {
    let text = rounded_exponent(number, count - 1);
    let power = text
        .split_once('e')
        .and_then(|(_, power)| power.parse().ok());
    let power: i32 = power.unwrap_or(0);
    if power < -6 || power >= i32::try_from(count).unwrap_or(i32::MAX) {
        return exponential(&text);
    }
    let places = i32::try_from(count).unwrap_or(0) - 1 - power;
    fixed(number, usize::try_from(places).unwrap_or(0))
}

fn in_radix(number: f64, radix: u32) -> String {
    if radix == 10 || !number.is_finite() {
        return numbers::text_of(number);
    }
    let digit = |value: f64| char::from_digit(numbers::to_u32(value), radix).unwrap_or('0');
    let base = f64::from(radix);
    let (mut whole, mut part) = (math::floor(number.abs()), 0.0);
    part += number.abs() - whole;
    let mut step =
        (0.5 * (f64::from_bits(number.abs().to_bits() + 1) - number.abs())).max(f64::from_bits(1));
    let mut after: Vec<char> = Vec::new();
    if part >= step {
        loop {
            part *= base;
            step *= base;
            let value = math::floor(part);
            after.push(digit(value));
            part -= value;
            if (part > 0.5 || part >= 0.5 && value % 2.0 == 1.0) && part + step > 1.0 {
                loop {
                    let Some(last) = after.pop() else {
                        whole += 1.0;
                        break;
                    };
                    let value = last.to_digit(radix).unwrap_or(0) + 1;
                    if value < radix {
                        after.push(char::from_digit(value, radix).unwrap_or('0'));
                        break;
                    }
                }
                break;
            }
            if part < step {
                break;
            }
        }
    }
    let mut before: Vec<char> = Vec::new();
    while whole >= SAFE {
        whole /= base;
        before.push('0');
    }
    whole = math::floor(whole);
    loop {
        let rest = whole % base;
        before.push(digit(rest));
        whole = (whole - rest) / base;
        if whole <= 0.0 {
            break;
        }
    }
    if number < 0.0 {
        before.push('-');
    }
    let mut text: String = before.iter().rev().collect();
    if !after.is_empty() {
        text.push('.');
        text.extend(after);
    }
    text
}

fn grouped(text: &str) -> String {
    let (sign, text) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text),
    };
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    let mut all = String::from(sign);
    for (place, digit) in whole.chars().enumerate() {
        if place > 0 && (whole.len() - place).is_multiple_of(3) {
            all.push(',');
        }
        all.push(digit);
    }
    if !part.is_empty() {
        all.push('.');
        all += part;
    }
    all
}

impl Engine {
    fn this_bool(&mut self, value: Value) -> Done<bool> {
        match value {
            Value::Bool(value) => return Ok(value),
            Value::Object(object) => {
                if let Kind::Bool(value) = self.heap.object(object).kind {
                    return Ok(value);
                }
            }
            _ => {}
        }
        Err(self.wrong("This is not a boolean"))
    }

    fn this_number(&mut self, value: Value) -> Done<f64> {
        match value {
            Value::Number(number) => return Ok(number),
            Value::Object(object) => {
                if let Kind::Number(number) = self.heap.object(object).kind {
                    return Ok(number);
                }
            }
            _ => {}
        }
        Err(self.wrong("This is not a number"))
    }

    fn whole_option(&mut self, options: Value, name: &str) -> Done<Option<usize>> {
        let name = self.heap.atoms.intern(name);
        let value = self.get(options, name)?;
        if value == Value::Undefined {
            return Ok(None);
        }
        let number = self.to_number(value)?;
        if !(0.0..=100.0).contains(&number) {
            return Err(self.out_of_range("Digits value is out of range"));
        }
        Ok(Some(numbers::to_usize(number)))
    }

    pub fn text_option(&mut self, options: Value, name: &str) -> Done<Option<String>> {
        if options == Value::Undefined {
            return Ok(None);
        }
        let name = self.heap.atoms.intern(name);
        let value = self.get(options, name)?;
        if value == Value::Undefined {
            return Ok(None);
        }
        self.letters(value).map(|letters| Some(letters.text()))
    }

    pub fn number_in_words(&mut self, number: f64, options: Value) -> Done<String> {
        let style = self.text_option(options, "style")?.unwrap_or_default();
        let (mut least, mut most) = (0, 3);
        let currency = self.text_option(options, "currency")?;
        let mut before = String::new();
        let mut after = String::new();
        let mut value = number;
        if style == "currency" {
            let Some(currency) = currency else {
                return Err(self.wrong("Currency code is required with currency style"));
            };
            let currency = currency.to_ascii_uppercase();
            if !matches!(&*currency, "VND" | "JPY" | "KRW") {
                least = 2;
            }
            most = least;
            before = match &*currency {
                "USD" => "$".into(),
                "EUR" => "€".into(),
                "GBP" => "£".into(),
                "JPY" => "¥".into(),
                "VND" => "₫".into(),
                other => format!("{other}\u{A0}"),
            };
        } else if style == "percent" {
            value *= 100.0;
            most = 0;
            after = "%".into();
        }
        let mut has_groups = true;
        if options != Value::Undefined {
            let low = self.whole_option(options, "minimumFractionDigits")?;
            let high = self.whole_option(options, "maximumFractionDigits")?;
            least = low.or(high.map(|high| high.min(least))).unwrap_or(least);
            most = high.unwrap_or(most).max(least);
            let name = self.heap.atoms.intern("useGrouping");
            let groups = self.get(options, name)?;
            has_groups = groups == Value::Undefined || self.is_true(groups);
        }
        let sign = if value < 0.0 { "-" } else { "" };
        if value.is_nan() {
            return Ok("NaN".into());
        }
        let mut text = if value.is_infinite() {
            "∞".into()
        } else {
            fixed(value.abs(), most)
        };
        if let Some(dot) = text.find('.') {
            while text.len() - dot - 1 > least && text.ends_with('0') {
                text.pop();
            }
            if text.ends_with('.') {
                text.pop();
            }
        }
        if has_groups {
            text = grouped(&text);
        }
        Ok(format!("{sign}{before}{text}{after}"))
    }
}
