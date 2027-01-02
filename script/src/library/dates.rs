use super::{class, method};
use crate::heap::{ObjectRef, Value};
use crate::names;
use crate::numbers;
use crate::object::Kind;
use crate::run::{Call, Done, Engine, Hint, Known, Native};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use choscormobile_math as math;
use core::fmt::Write as _;

const DAY: f64 = 86_400_000.0;
const LATEST: f64 = 8.64e15;
const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

type Fields = [f64; 7];

fn modulo(value: f64, by: f64) -> f64 {
    value - math::floor(value / by) * by
}

pub fn day_of(year: f64, month: f64) -> f64 {
    let year = year + math::floor(month / 12.0);
    let month = modulo(month, 12.0);
    let (year, month) = if month < 2.0 {
        (year - 1.0, month + 10.0)
    } else {
        (year, month - 2.0)
    };
    let era = math::floor(year / 400.0);
    let in_era = year - era * 400.0;
    let in_year = math::floor((153.0 * month + 2.0) / 5.0);
    let day = in_era * 365.0 + math::floor(in_era / 4.0) - math::floor(in_era / 100.0) + in_year;
    era * 146_097.0 + day - 719_468.0
}

pub fn fields(time: f64) -> Fields {
    let day = math::floor(time / DAY);
    let rest = time - day * DAY;
    let shifted = day + 719_468.0;
    let era = math::floor(shifted / 146_097.0);
    let in_era = shifted - era * 146_097.0;
    let year = math::floor(
        (in_era - math::floor(in_era / 1460.0) + math::floor(in_era / 36_524.0)
            - math::floor(in_era / 146_096.0))
            / 365.0,
    );
    let in_year = in_era - (365.0 * year + math::floor(year / 4.0) - math::floor(year / 100.0));
    let month = math::floor((5.0 * in_year + 2.0) / 153.0);
    let date = in_year - math::floor((153.0 * month + 2.0) / 5.0) + 1.0;
    let month = if month < 10.0 {
        month + 2.0
    } else {
        month - 10.0
    };
    let year = year + era * 400.0 + if month < 2.0 { 1.0 } else { 0.0 };
    [
        year,
        month,
        date,
        math::floor(rest / 3_600_000.0),
        modulo(math::floor(rest / 60_000.0), 60.0),
        modulo(math::floor(rest / 1000.0), 60.0),
        modulo(rest, 1000.0),
    ]
}

fn time_of(fields: Fields) -> f64 {
    if fields.iter().any(|field| !field.is_finite()) {
        return f64::NAN;
    }
    let [year, month, date, hour, minute, second, part] = fields.map(numbers::to_whole);
    if year.abs() > 400_000.0 || month.abs() > 5_000_000.0 {
        return f64::NAN;
    }
    let day = day_of(year, month) + date - 1.0;
    day * DAY + (hour * 3_600_000.0 + minute * 60_000.0 + second * 1000.0 + part)
}

fn clip(time: f64) -> f64 {
    if time.abs() <= LATEST {
        numbers::to_whole(time) + 0.0
    } else {
        f64::NAN
    }
}

static DATE: Native = class("Date", 7, |engine, call| {
    let now = (engine.clock)(engine);
    let Some(new_target) = call.new_target else {
        let text = engine.date_text(now, true, true);
        return Ok(engine.heap.str(&text));
    };
    let time = match call.count {
        0 => now,
        1 => match engine.argument(call, 0) {
            Value::Object(object) if matches!(engine.heap.object(object).kind, Kind::Date(_)) => {
                engine.this_date(Value::Object(object))?.1
            }
            value => match engine.to_primitive(value, Hint::Any)? {
                Value::Text(text) => {
                    let text = engine.plain_text(text);
                    engine.parse_date(&text)
                }
                value => clip(engine.to_number(value)?),
            },
        },
        _ => {
            let fields = engine.date_fields(call)?;
            clip(engine.to_utc(time_of(fields)))
        }
    };
    let prototype = engine.prototype_of(new_target, Known::Date)?;
    let object = engine.heap.plain(Some(prototype), Kind::Date(time));
    Ok(Value::Object(object))
});

static STATICS: &[Native] = &[
    method("now", 0, |engine, _| {
        Ok(Value::Number((engine.clock)(engine)))
    }),
    method("parse", 1, |engine, call| {
        let text = engine.argument(call, 0);
        let text = engine.letters(text)?.text();
        Ok(Value::Number(engine.parse_date(&text)))
    }),
    method("UTC", 7, |engine, call| {
        let fields = engine.date_fields(call)?;
        Ok(Value::Number(clip(time_of(fields))))
    }),
];

macro_rules! getter {
    ($name:literal, $is_local:literal, $field:literal) => {
        method($name, 0, |engine, call| {
            engine.date_field(call, $is_local, |_, fields| fields[$field])
        })
    };
}

macro_rules! setter {
    ($name:literal, $count:literal, $is_local:literal, $field:literal) => {
        method($name, $count, |engine, call| {
            engine.set_date_fields(call, $is_local, $field, $count)
        })
    };
}

static METHODS: &[Native] = &[
    getter!("getFullYear", true, 0),
    getter!("getMonth", true, 1),
    getter!("getDate", true, 2),
    getter!("getHours", true, 3),
    getter!("getMinutes", true, 4),
    getter!("getSeconds", true, 5),
    getter!("getMilliseconds", true, 6),
    getter!("getUTCFullYear", false, 0),
    getter!("getUTCMonth", false, 1),
    getter!("getUTCDate", false, 2),
    getter!("getUTCHours", false, 3),
    getter!("getUTCMinutes", false, 4),
    getter!("getUTCSeconds", false, 5),
    getter!("getUTCMilliseconds", false, 6),
    method("getDay", 0, |engine, call| {
        engine.date_field(call, true, |time, _| week_day(time))
    }),
    method("getUTCDay", 0, |engine, call| {
        engine.date_field(call, false, |time, _| week_day(time))
    }),
    method("getYear", 0, |engine, call| {
        engine.date_field(call, true, |_, fields| fields[0] - 1900.0)
    }),
    method("getTime", 0, |engine, call| {
        Ok(Value::Number(engine.this_date(call.this)?.1))
    }),
    method("valueOf", 0, |engine, call| {
        Ok(Value::Number(engine.this_date(call.this)?.1))
    }),
    method("getTimezoneOffset", 0, |engine, call| {
        let (_, time) = engine.this_date(call.this)?;
        Ok(Value::Number((time - engine.to_local(time)) / 60_000.0))
    }),
    setter!("setFullYear", 3, true, 0),
    setter!("setMonth", 2, true, 1),
    setter!("setDate", 1, true, 2),
    setter!("setHours", 4, true, 3),
    setter!("setMinutes", 3, true, 4),
    setter!("setSeconds", 2, true, 5),
    setter!("setMilliseconds", 1, true, 6),
    setter!("setUTCFullYear", 3, false, 0),
    setter!("setUTCMonth", 2, false, 1),
    setter!("setUTCDate", 1, false, 2),
    setter!("setUTCHours", 4, false, 3),
    setter!("setUTCMinutes", 3, false, 4),
    setter!("setUTCSeconds", 2, false, 5),
    setter!("setUTCMilliseconds", 1, false, 6),
    method("setYear", 1, |engine, call| {
        let (object, time) = engine.this_date(call.this)?;
        let year = engine.argument(call, 0);
        let year = engine.to_number(year)?;
        let time = if time.is_nan() {
            0.0
        } else {
            engine.to_local(time)
        };
        let mut all = fields(time);
        all[0] = full_year(year);
        let time = clip(engine.to_utc(time_of(all)));
        engine.heap.object_mut(object).kind = Kind::Date(time);
        Ok(Value::Number(time))
    }),
    method("setTime", 1, |engine, call| {
        let (object, _) = engine.this_date(call.this)?;
        let time = engine.argument(call, 0);
        let time = clip(engine.to_number(time)?);
        engine.heap.object_mut(object).kind = Kind::Date(time);
        Ok(Value::Number(time))
    }),
    method("toDateString", 0, |engine, call| {
        let (_, time) = engine.this_date(call.this)?;
        let text = engine.date_text(time, true, false);
        Ok(engine.heap.str(&text))
    }),
    method("toTimeString", 0, |engine, call| {
        let (_, time) = engine.this_date(call.this)?;
        let text = engine.date_text(time, false, true);
        Ok(engine.heap.str(&text))
    }),
    method("toString", 0, |engine, call| {
        let (_, time) = engine.this_date(call.this)?;
        let text = engine.date_text(time, true, true);
        Ok(engine.heap.str(&text))
    }),
    method("toISOString", 0, |engine, call| {
        let (_, time) = engine.this_date(call.this)?;
        if time.is_nan() {
            return Err(engine.out_of_range("Invalid time value"));
        }
        Ok(engine.heap.str(&standard_text(time)))
    }),
    method("toUTCString", 0, |engine, call| {
        let (_, time) = engine.this_date(call.this)?;
        if time.is_nan() {
            return Ok(engine.heap.str("Invalid Date"));
        }
        let [year, _, date, hour, minute, second, _] = fields(time);
        let text = format!(
            "{}, {date:02} {} {} {hour:02}:{minute:02}:{second:02} GMT",
            name_in(&DAYS, week_day(time)),
            name_in(&MONTHS, fields(time)[1]),
            year_text(year),
        );
        Ok(engine.heap.str(&text))
    }),
    method("toJSON", 1, |engine, call| {
        let own = Value::Object(engine.to_object(call.this)?);
        let value = engine.to_primitive(own, Hint::Number)?;
        if let Value::Number(number) = value
            && !number.is_finite()
        {
            return Ok(Value::Null);
        }
        engine.invoke(own, "toISOString", &[])
    }),
    method("toLocaleDateString", 0, |engine, call| {
        engine.local_text(call, true, false)
    }),
    method("toLocaleTimeString", 0, |engine, call| {
        engine.local_text(call, false, true)
    }),
    method("toLocaleString", 0, |engine, call| {
        engine.local_text(call, true, true)
    }),
    method("[Symbol.toPrimitive]", 1, |engine, call| {
        let own = engine.object_argument(call.this)?;
        let hint = engine.argument(call, 0);
        let hint = match hint {
            Value::Text(text) => engine.plain_text(text),
            _ => String::new(),
        };
        let order = match &*hint {
            "string" | "default" => [names::TO_STRING, names::VALUE_OF],
            "number" => [names::VALUE_OF, names::TO_STRING],
            _ => return Err(engine.wrong("Invalid hint")),
        };
        engine.plain_from(own, order)
    }),
];

pub fn prepare(engine: &mut Engine) {
    engine.add_global_class(&DATE, Known::Date, STATICS, METHODS);
    let prototype = engine.known(Known::Date);
    let atom = engine.heap.atoms.intern("toUTCString");
    let value = engine.own_data(prototype, atom).unwrap_or_default();
    engine.add_value(prototype, "toGMTString", value, crate::shape::Flags::HIDDEN);
}

fn week_day(time: f64) -> f64 {
    modulo(math::floor(time / DAY) + 4.0, 7.0)
}

fn name_in(names: &[&'static str], place: f64) -> &'static str {
    names.get(numbers::to_usize(place)).copied().unwrap_or("")
}

fn full_year(year: f64) -> f64 {
    let whole = numbers::to_whole(year);
    if !year.is_nan() && (0.0..=99.0).contains(&whole) {
        1900.0 + whole
    } else {
        year
    }
}

fn year_text(year: f64) -> String {
    if year < 0.0 {
        format!("-{:04}", -year)
    } else {
        format!("{year:04}")
    }
}

pub fn standard_text(time: f64) -> String {
    let [year, month, date, hour, minute, second, part] = fields(time);
    let year = if (0.0..=9999.0).contains(&year) {
        format!("{year:04}")
    } else if year < 0.0 {
        format!("-{:06}", -year)
    } else {
        format!("+{year:06}")
    };
    let month = month + 1.0;
    format!("{year}-{month:02}-{date:02}T{hour:02}:{minute:02}:{second:02}.{part:03}Z")
}

struct Scanner<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Scanner<'_> {
    fn digits(&mut self, count: usize) -> Option<f64> {
        let part = self.bytes.get(self.at..self.at + count)?;
        if !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        self.at += count;
        Some(numbers::in_radix(part, 10))
    }

    fn eat(&mut self, byte: u8) -> bool {
        let is_here = self.bytes.get(self.at) == Some(&byte);
        self.at += usize::from(is_here);
        is_here
    }

    const fn is_over(&self) -> bool {
        self.at >= self.bytes.len()
    }
}

fn standard(text: &str) -> Option<(Fields, Option<f64>)> {
    let mut scanner = Scanner {
        bytes: text.as_bytes(),
        at: 0,
    };
    let year = if scanner.eat(b'+') {
        scanner.digits(6)?
    } else if scanner.eat(b'-') {
        let year = scanner.digits(6)?;
        if year == 0.0 {
            return None;
        }
        -year
    } else {
        scanner.digits(4)?
    };
    let (mut month, mut date) = (1.0, 1.0);
    if scanner.eat(b'-') {
        month = scanner.digits(2)?;
        if scanner.eat(b'-') {
            date = scanner.digits(2)?;
        }
    }
    let mut all = [year, month - 1.0, date, 0.0, 0.0, 0.0, 0.0];
    let mut zone = Some(0.0);
    if scanner.eat(b'T') || scanner.eat(b't') || scanner.eat(b' ') {
        all[3] = scanner.digits(2)?;
        if !scanner.eat(b':') {
            return None;
        }
        all[4] = scanner.digits(2)?;
        if scanner.eat(b':') {
            all[5] = scanner.digits(2)?;
            if scanner.eat(b'.') || scanner.eat(b',') {
                let mut scale = 100.0;
                let mut count = 0;
                while let Some(digit) = scanner.digits(1) {
                    if count < 3 {
                        all[6] += digit * scale;
                    }
                    scale /= 10.0;
                    count += 1;
                }
                if count == 0 {
                    return None;
                }
            }
        }
        zone = if scanner.eat(b'Z') || scanner.eat(b'z') {
            Some(0.0)
        } else if scanner.is_over() {
            None
        } else {
            let sign = if scanner.eat(b'+') {
                1.0
            } else if scanner.eat(b'-') {
                -1.0
            } else {
                return None;
            };
            let hours = scanner.digits(2)?;
            scanner.eat(b':');
            Some(sign * (hours * 60.0 + scanner.digits(2)?))
        };
    }
    let is_end_of_day = all[3] == 24.0 && all[4] == 0.0 && all[5] == 0.0 && all[6] == 0.0;
    let is_right = scanner.is_over()
        && (1.0..=12.0).contains(&month)
        && (1.0..=day_of(year, month) - day_of(year, month - 1.0)).contains(&date)
        && (all[3] <= 23.0 || is_end_of_day)
        && all[4] <= 59.0
        && all[5] <= 59.0;
    is_right.then_some((all, zone))
}

#[expect(clippy::too_many_lines)]
fn loose(text: &str) -> Option<(Fields, Option<f64>)> {
    let mut numbers_seen: Vec<f64> = Vec::new();
    let (mut month, mut zone) = (None, None);
    let mut clock: Option<[f64; 4]> = None;
    let mut hours_after = None;
    let mut is_year_first = false;
    let bytes = text.as_bytes();
    let mut at = 0;
    while let Some(byte) = bytes.get(at) {
        let start = at;
        if byte.is_ascii_digit() {
            while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            let value = numbers::in_radix(&bytes[start..at], 10);
            if bytes.get(at) == Some(&b':') && clock.is_none() {
                let mut parts = [value, 0.0, 0.0, 0.0];
                for part in &mut parts[1..3] {
                    if bytes.get(at) != Some(&b':') {
                        break;
                    }
                    let from = at + 1;
                    at = from;
                    while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                        at += 1;
                    }
                    *part = numbers::in_radix(&bytes[from..at], 10);
                }
                if bytes.get(at) == Some(&b'.') {
                    at += 1;
                    while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                        at += 1;
                    }
                }
                clock = Some(parts);
                continue;
            }
            if numbers_seen.is_empty() && month.is_none() && at - start >= 3 {
                is_year_first = true;
            }
            numbers_seen.push(value);
        } else if byte.is_ascii_alphabetic() {
            while bytes.get(at).is_some_and(u8::is_ascii_alphabetic) {
                at += 1;
            }
            let word = text.get(start..at).unwrap_or_default().to_ascii_lowercase();
            let short = word.get(..3).unwrap_or(&word);
            let is_month = MONTHS
                .iter()
                .position(|name| name.eq_ignore_ascii_case(short));
            if let Some(found) = is_month {
                month = Some(numbers::from_usize(found));
            } else if matches!(&*word, "am" | "pm") {
                hours_after = Some(word == "pm");
            } else if matches!(&*word, "gmt" | "utc" | "ut" | "z") {
                zone = Some(0.0);
            } else if let Some(hours) = match &*word {
                "est" | "cdt" => Some(-5.0),
                "edt" => Some(-4.0),
                "cst" | "mdt" => Some(-6.0),
                "mst" | "pdt" => Some(-7.0),
                "pst" => Some(-8.0),
                _ => None,
            } {
                zone = Some(hours * 60.0);
            } else if !DAYS.iter().any(|name| name.eq_ignore_ascii_case(short)) && word != "t" {
                return None;
            }
        } else if matches!(byte, b'+' | b'-') && (clock.is_some() || zone.is_some()) {
            at += 1;
            let from = at;
            while bytes
                .get(at)
                .is_some_and(|byte| byte.is_ascii_digit() || *byte == b':')
            {
                at += 1;
            }
            let digits = text.get(from..at).unwrap_or_default().replace(':', "");
            let value = numbers::in_radix(digits.as_bytes(), 10);
            let minutes = if digits.len() <= 2 {
                value * 60.0
            } else {
                math::floor(value / 100.0) * 60.0 + value % 100.0
            };
            zone = Some(if *byte == b'-' { -minutes } else { minutes });
        } else if *byte == b'(' {
            while bytes.get(at).is_some_and(|byte| *byte != b')') {
                at += 1;
            }
            at += 1;
        } else {
            at += text
                .get(at..)
                .unwrap_or_default()
                .chars()
                .next()
                .map_or(1, char::len_utf8);
        }
    }
    let (year, month, date) = match (month, &numbers_seen[..]) {
        (Some(month), [date, year, ..]) if *date <= 31.0 => (*year, month, *date),
        (Some(month), [year, date, ..]) => (*year, month, *date),
        (Some(month), [year]) if *year > 31.0 => (*year, month, 1.0),
        (Some(month), [date]) => (2001.0, month, *date),
        (None, [year, month, date, ..]) if is_year_first => (*year, month - 1.0, *date),
        (None, [year, month]) if is_year_first => (*year, month - 1.0, 1.0),
        (None, [month, date, year, ..]) => (*year, month - 1.0, *date),
        _ => return None,
    };
    let year = if year < 50.0 {
        year + 2000.0
    } else if year < 100.0 {
        year + 1900.0
    } else {
        year
    };
    let [mut hour, minute, second, part] = clock.unwrap_or_default();
    if let Some(is_after) = hours_after {
        if hour > 12.0 {
            return None;
        }
        hour = hour % 12.0 + if is_after { 12.0 } else { 0.0 };
    }
    let is_right = (0.0..12.0).contains(&month)
        && (1.0..=31.0).contains(&date)
        && hour <= 24.0
        && minute < 60.0
        && second < 60.0;
    is_right.then_some(([year, month, date, hour, minute, second, part], zone))
}

impl Engine {
    fn this_date(&mut self, value: Value) -> Done<(ObjectRef, f64)> {
        if let Value::Object(object) = value
            && let Kind::Date(time) = self.heap.object(object).kind
        {
            return Ok((object, time));
        }
        Err(self.wrong("This is not a Date object"))
    }

    pub fn to_local(&self, time: f64) -> f64 {
        if time.is_finite() {
            time + (self.offset)(self, time)
        } else {
            time
        }
    }

    fn to_utc(&self, time: f64) -> f64 {
        if !time.is_finite() {
            return time;
        }
        let guess = time - (self.offset)(self, time);
        time - (self.offset)(self, guess)
    }

    fn date_fields(&mut self, call: &Call) -> Done<Fields> {
        let mut all = [f64::NAN, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
        for (place, value) in self.arguments(call, 0).into_iter().take(7).enumerate() {
            all[place] = self.to_number(value)?;
        }
        all[0] = full_year(all[0]);
        Ok(all)
    }

    fn date_field(
        &mut self,
        call: &Call,
        is_local: bool,
        pick: fn(f64, Fields) -> f64,
    ) -> Done<Value> {
        let (_, mut time) = self.this_date(call.this)?;
        if time.is_nan() {
            return Ok(Value::Number(time));
        }
        if is_local {
            time = self.to_local(time);
        }
        Ok(Value::Number(pick(time, fields(time))))
    }

    fn set_date_fields(
        &mut self,
        call: &Call,
        is_local: bool,
        first: usize,
        most: usize,
    ) -> Done<Value> {
        let (object, mut time) = self.this_date(call.this)?;
        let mut values = Vec::new();
        for value in self.arguments(call, 0).into_iter().take(most) {
            values.push(self.to_number(value)?);
        }
        if values.is_empty() {
            values.push(f64::NAN);
        }
        if time.is_nan() {
            if first > 0 {
                return Ok(Value::Number(time));
            }
            time = 0.0;
        } else if is_local {
            time = self.to_local(time);
        }
        let mut all = fields(time);
        for (step, value) in values.into_iter().enumerate() {
            if let Some(field) = all.get_mut(first + step) {
                *field = value;
            }
        }
        let time = time_of(all);
        let time = clip(if is_local { self.to_utc(time) } else { time });
        self.heap.object_mut(object).kind = Kind::Date(time);
        Ok(Value::Number(time))
    }

    fn parse_date(&self, text: &str) -> f64 {
        let text = text.trim();
        let Some((fields, zone)) = standard(text).or_else(|| loose(text)) else {
            return f64::NAN;
        };
        let time = time_of(fields);
        clip(match zone {
            Some(minutes) => time - minutes * 60_000.0,
            None => self.to_utc(time),
        })
    }

    fn date_text(&self, time: f64, has_day: bool, has_time: bool) -> String {
        if time.is_nan() {
            return "Invalid Date".into();
        }
        let local = self.to_local(time);
        let [year, month, date, hour, minute, second, _] = fields(local);
        let mut text = String::new();
        if has_day {
            let (day, month) = (name_in(&DAYS, week_day(local)), name_in(&MONTHS, month));
            write!(text, "{day} {month} {date:02} {}", year_text(year)).ok();
        }
        if has_time {
            if has_day {
                text.push(' ');
            }
            let minutes = (local - time) / 60_000.0;
            let sign = if minutes < 0.0 { '-' } else { '+' };
            let (hours, rest) = (
                math::floor(minutes.abs() / 60.0),
                modulo(minutes.abs(), 60.0),
            );
            write!(
                text,
                "{hour:02}:{minute:02}:{second:02} GMT{sign}{hours:02}{rest:02}"
            )
            .ok();
            if minutes == 0.0 {
                text += " (Coordinated Universal Time)";
            } else {
                write!(text, " (GMT{sign}{hours:02}:{rest:02})").ok();
            }
        }
        text
    }

    fn local_text(&mut self, call: &Call, has_day: bool, has_time: bool) -> Done<Value> {
        let (_, time) = self.this_date(call.this)?;
        if time.is_nan() {
            return Ok(self.heap.str("Invalid Date"));
        }
        let language = match self.argument(call, 0) {
            Value::Undefined => String::new(),
            language => self.letters(language)?.text(),
        };
        let text = date_in_words(self.to_local(time), &language, has_day, has_time);
        Ok(self.heap.str(&text))
    }

    fn plain_from(&mut self, own: ObjectRef, order: [crate::atoms::Atom; 2]) -> Done<Value> {
        for name in order {
            let method = self.get(Value::Object(own), name)?;
            if self.is_callable(method) {
                let result = self.call(method, Value::Object(own), &[])?;
                if !matches!(result, Value::Object(_)) {
                    return Ok(result);
                }
            }
        }
        Err(self.wrong("Cannot convert object to primitive value"))
    }
}

pub fn date_in_words(local: f64, language: &str, has_day: bool, has_time: bool) -> String {
    let [year, month, date, hour, minute, second, _] = fields(local);
    let month = month + 1.0;
    let is_day_first = ["vi", "en-GB", "fr", "es", "it", "pt"]
        .iter()
        .any(|known| language.starts_with(known));
    let day = if is_day_first {
        if language.starts_with("vi") {
            format!("{date}/{month}/{year}")
        } else {
            format!("{date:02}/{month:02}/{year}")
        }
    } else {
        format!("{month}/{date}/{year}")
    };
    let clock = if is_day_first {
        format!("{hour:02}:{minute:02}:{second:02}")
    } else {
        let half = if hour < 12.0 { "AM" } else { "PM" };
        let hour = modulo(hour + 11.0, 12.0) + 1.0;
        format!("{hour}:{minute:02}:{second:02} {half}")
    };
    match (has_day, has_time) {
        (true, true) if language.starts_with("vi") => format!("{clock} {day}"),
        (true, true) => format!("{day}, {clock}"),
        (true, false) => day,
        _ => clock,
    }
}
