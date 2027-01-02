use super::method;
use super::pairs::{MARK_ORDER, PAIRS};
use crate::heap::Value;
use crate::letters::{Builder, Letters};
use crate::names;
use crate::run::{Call, Done, Engine, Mistake, Native};
use crate::shape::Flags;
use crate::speech::Order;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt::Write as _;

const UNRESERVED: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.!~*'()";
const RESERVED: &str = ";/?:@&=+$,#";

static METHODS: &[Native] = &[
    method("eval", 1, |engine, call| {
        let value = engine.argument(call, 0);
        let Value::Text(text) = value else {
            return Ok(value);
        };
        let text = engine.plain_text(text);
        let name = engine.caller_name();
        engine.script(&name, &text)
    }),
    method("isFinite", 1, |engine, call| {
        let value = engine.argument(call, 0);
        Ok(Value::Bool(engine.to_number(value)?.is_finite()))
    }),
    method("isNaN", 1, |engine, call| {
        let value = engine.argument(call, 0);
        Ok(Value::Bool(engine.to_number(value)?.is_nan()))
    }),
    method("decodeURI", 1, |engine, call| {
        engine.decode_address(call, RESERVED)
    }),
    method("decodeURIComponent", 1, |engine, call| {
        engine.decode_address(call, "")
    }),
    method("encodeURI", 1, |engine, call| {
        engine.encode_address(call, RESERVED)
    }),
    method("encodeURIComponent", 1, |engine, call| {
        engine.encode_address(call, "")
    }),
    method("escape", 1, |engine, call| {
        let text = engine.argument(call, 0);
        let text = engine.letters(text)?;
        let mut whole = String::new();
        for unit in text.units() {
            let letter = char::from_u32(unit.into()).unwrap_or('\0');
            if letter.is_ascii_alphanumeric() || "@*_+-./".contains(letter) {
                whole.push(letter);
            } else if unit < 256 {
                write!(whole, "%{unit:02X}").ok();
            } else {
                write!(whole, "%u{unit:04X}").ok();
            }
        }
        Ok(engine.heap.str(&whole))
    }),
    method("unescape", 1, |engine, call| {
        let text = engine.argument(call, 0);
        let text = engine.letters(text)?;
        let mut whole = Builder::default();
        let mut place = 0;
        while let Some(unit) = text.at(place) {
            place += 1;
            if unit == 0x25 {
                let (from, count) = if text.at(place) == Some(0x75) {
                    (place + 1, 4)
                } else {
                    (place, 2)
                };
                if let Some(value) = hex(&text, from, count) {
                    whole.push_letter(value);
                    place = from + count;
                    continue;
                }
            }
            whole.push_unit(unit);
        }
        Ok(engine.heap.text(whole.finish()))
    }),
];

pub fn prepare(engine: &mut Engine) {
    let global = engine.global;
    for (name, value) in [
        (names::UNDEFINED, Value::Undefined),
        (names::NAN, Value::Number(f64::NAN)),
        (names::INFINITY, Value::Number(f64::INFINITY)),
    ] {
        engine.heap.add_slot(global, name, value, Flags::NONE);
    }
    let own = Value::Object(global);
    engine
        .heap
        .add_slot(global, names::GLOBAL_THIS, own, Flags::HIDDEN);
    engine.add_methods(global, METHODS);
}

fn hex(text: &Letters, place: usize, count: usize) -> Option<u32> {
    (0..count).try_fold(0, |value, step| {
        let unit = text.at(place + step)?;
        Some(value * 16 + char::from_u32(unit.into())?.to_digit(16)?)
    })
}

pub fn to_base64(bytes: &[u8], is_url: bool) -> String {
    let digit = |value: u32| match u8::try_from(value & 63).unwrap_or(0) {
        value @ 0..=25 => char::from(b'A' + value),
        value @ 26..=51 => char::from(b'a' + value - 26),
        value @ 52..=61 => char::from(b'0' + value - 52),
        62 if is_url => '-',
        62 => '+',
        _ if is_url => '_',
        _ => '/',
    };
    let mut text = String::new();
    for part in bytes.chunks(3) {
        let byte = |place: usize| u32::from(part.get(place).copied().unwrap_or(0));
        let whole = byte(0) << 16 | byte(1) << 8 | byte(2);
        for step in 0..4 {
            if step <= part.len() {
                text.push(digit(whole >> (18 - 6 * step)));
            } else {
                text.push('=');
            }
        }
    }
    text
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Loose,
    Strict,
    Partial,
}

pub struct Decoded {
    pub bytes: Vec<u8>,
    pub read: usize,
    pub is_right: bool,
}

const fn base64_value(letter: char, is_url: bool) -> Option<u32> {
    Some(match letter {
        'A'..='Z' => letter as u32 - 65,
        'a'..='z' => letter as u32 - 71,
        '0'..='9' => letter as u32 + 4,
        '+' if !is_url => 62,
        '/' if !is_url => 63,
        '-' if is_url => 62,
        '_' if is_url => 63,
        _ => return None,
    })
}

fn last_bytes(whole: u32, count: usize, ending: Ending) -> Option<Vec<u8>> {
    let left = whole << (6 * (4 - count));
    let all = left.to_be_bytes();
    let (kept, lost) = all[1..].split_at(count - 1);
    if ending == Ending::Strict && lost.iter().any(|byte| *byte != 0) {
        return None;
    }
    Some(kept.to_vec())
}

pub fn from_base64(letters: &[char], is_url: bool, ending: Ending, most: usize) -> Decoded {
    let mut bytes = Vec::new();
    let (mut whole, mut count, mut read, mut place) = (0_u32, 0, 0, 0);
    let is_space = |letter: &char| matches!(letter, ' ' | '\t' | '\n' | '\r' | '\u{C}');
    let skip = |place: usize| {
        let spaces = letters[place..]
            .iter()
            .take_while(|letter| is_space(letter));
        place + spaces.count()
    };
    let is_right = loop {
        if bytes.len() >= most {
            return Decoded {
                bytes,
                read,
                is_right: true,
            };
        }
        place = skip(place);
        let Some(letter) = letters.get(place) else {
            if count == 0 {
                break true;
            }
            if ending == Ending::Partial {
                return Decoded {
                    bytes,
                    read,
                    is_right: true,
                };
            }
            if ending == Ending::Strict || count == 1 {
                break false;
            }
            bytes.extend(last_bytes(whole, count, ending).unwrap_or_default());
            break true;
        };
        place += 1;
        if *letter == '=' {
            place = skip(place);
            if count == 2 && place == letters.len() && ending == Ending::Partial {
                return Decoded {
                    bytes,
                    read,
                    is_right: true,
                };
            }
            if count == 2 && letters.get(place) == Some(&'=') {
                place = skip(place + 1);
            } else if count != 3 {
                break false;
            }
            if place < letters.len() {
                break false;
            }
            let last = last_bytes(whole, count, ending);
            let is_right = last.is_some();
            bytes.extend(last.unwrap_or_default());
            break is_right;
        }
        let Some(value) = base64_value(*letter, is_url) else {
            break false;
        };
        if count >= 2 && most - bytes.len() < count {
            return Decoded {
                bytes,
                read,
                is_right: true,
            };
        }
        whole = whole << 6 | value;
        count += 1;
        if count == 4 {
            bytes.extend_from_slice(&whole.to_be_bytes()[1..]);
            (whole, count, read) = (0, 0, place);
        }
    };
    let read = if is_right { letters.len() } else { read };
    Decoded {
        bytes,
        read,
        is_right,
    }
}

fn mark_order(letter: u32) -> u8 {
    let found = MARK_ORDER
        .iter()
        .find(|(first, last, _)| *first <= letter && letter <= *last);
    match found {
        Some((_, _, order)) => *order,
        None if (0x300..0x370).contains(&letter) => 230,
        None if matches!(letter, 0x3099 | 0x309A) => 8,
        None => 0,
    }
}

fn open_letter(letter: u32, all: &mut Vec<u32>) {
    if let Some(place) = letter.checked_sub(0xAC00).filter(|place| *place < 11_172) {
        all.extend([0x1100 + place / 588, 0x1161 + place % 588 / 28]);
        if !place.is_multiple_of(28) {
            all.push(0x11A7 + place % 28);
        }
        return;
    }
    let found = u16::try_from(letter)
        .ok()
        .and_then(|letter| PAIRS.binary_search_by_key(&letter, |pair| pair.0).ok());
    match found {
        Some(place) => {
            open_letter(PAIRS[place].1.into(), all);
            all.push(PAIRS[place].2.into());
        }
        None => all.push(letter),
    }
}

fn close_pair(one: u32, two: u32) -> Option<u32> {
    if (0x1100..0x1113).contains(&one) && (0x1161..0x1176).contains(&two) {
        return Some(0xAC00 + ((one - 0x1100) * 21 + two - 0x1161) * 28);
    }
    if (0xAC00..0xD7A4).contains(&one)
        && (one - 0xAC00).is_multiple_of(28)
        && (0x11A8..0x11C3).contains(&two)
    {
        return Some(one + two - 0x11A7);
    }
    let (one, two) = (u16::try_from(one).ok()?, u16::try_from(two).ok()?);
    let mut pairs = PAIRS.iter();
    let found = pairs.find(|pair| pair.1 == one && pair.2 == two);
    found.map(|pair| pair.0.into())
}

pub fn opened(text: &Letters) -> Vec<u32> {
    let mut all = Vec::new();
    let mut place = 0;
    while let Some((letter, size)) = text.letter_at(place) {
        open_letter(letter, &mut all);
        place += size;
    }
    let mut start = 0;
    while start < all.len() {
        if mark_order(all[start]) == 0 {
            start += 1;
            continue;
        }
        let rest = all[start..].iter();
        let count = rest.take_while(|letter| mark_order(**letter) != 0).count();
        all[start..start + count].sort_by_key(|letter| mark_order(*letter));
        start += count;
    }
    all
}

pub fn normalized(text: &Letters, stays_open: bool) -> Letters {
    let all = opened(text);
    let mut whole = Builder::default();
    if stays_open {
        for letter in all {
            whole.push_letter(letter);
        }
        return whole.finish();
    }
    let mut kept: Vec<u32> = Vec::with_capacity(all.len());
    let mut start = None;
    let mut last = 0;
    for letter in all {
        let order = mark_order(letter);
        if let Some(place) = start
            && (last < order || last == 0 && kept.len() == place + 1)
            && let Some(closed) = close_pair(kept[place], letter)
        {
            kept[place] = closed;
            continue;
        }
        if order == 0 {
            start = Some(kept.len());
        }
        last = order;
        kept.push(letter);
    }
    for letter in kept {
        whole.push_letter(letter);
    }
    whole.finish()
}

pub const PLAIN_ORDER: Order = Order {
    tag: String::new(),
    usage: "sort",
    sensitivity: "variant",
    is_numeric: false,
    upper_first: "false",
    skips_marks: false,
};

fn bases(all: &[u32], order: &Order) -> Vec<(u8, u64, u32)> {
    let mut found: Vec<(u8, u64, u32)> = Vec::new();
    let mut was_digit = false;
    for letter in all.iter().filter(|letter| mark_order(**letter) == 0) {
        let Some(letter) = char::from_u32(*letter) else {
            continue;
        };
        if let (true, Some(digit)) = (order.is_numeric, letter.to_digit(10)) {
            match found.last_mut() {
                Some((_, number, _)) if was_digit => {
                    *number = number.saturating_mul(10).saturating_add(digit.into());
                }
                _ => found.push((2, digit.into(), 0)),
            }
            was_digit = true;
            continue;
        }
        was_digit = false;
        let small = letter.to_lowercase().next().unwrap_or(letter);
        let group = if letter.is_whitespace() {
            0
        } else if letter.is_alphabetic() {
            3
        } else if letter.is_numeric() {
            2
        } else {
            1
        };
        if order.skips_marks && group < 2 {
            continue;
        }
        let (small, extra) = if small == 'đ' { ('d', 1) } else { (small, 0) };
        found.push((group, u64::from(u32::from(small)), extra));
    }
    found
}

pub fn compare_by(one: &Letters, two: &Letters, order: &Order) -> Ordering {
    let (one, two) = (opened(one), opened(two));
    let marks = |all: &[u32]| -> Vec<u32> {
        let letters = all.iter();
        letters
            .map(|letter| if mark_order(*letter) == 0 { 0 } else { *letter })
            .collect()
    };
    let case = |all: &[u32]| -> Vec<bool> {
        let letters = all.iter().filter(|letter| mark_order(**letter) == 0);
        letters
            .map(|letter| {
                let is_upper = char::from_u32(*letter).is_some_and(char::is_uppercase);
                is_upper != (order.upper_first == "upper")
            })
            .collect()
    };
    let mut found = bases(&one, order).cmp(&bases(&two, order));
    if matches!(order.sensitivity, "accent" | "variant") {
        found = found.then_with(|| marks(&one).cmp(&marks(&two)));
    }
    if matches!(order.sensitivity, "case" | "variant") {
        found = found.then_with(|| case(&one).cmp(&case(&two)));
    }
    found
}

impl Engine {
    fn encode_address(&mut self, call: &Call, more: &str) -> Done<Value> {
        let text = self.argument(call, 0);
        let text = self.letters(text)?;
        let mut whole = String::new();
        for letter in char::decode_utf16(text.units()) {
            let Ok(letter) = letter else {
                return Err(self.mistake(Mistake::Address, "URI malformed"));
            };
            if UNRESERVED.contains(letter) || more.contains(letter) {
                whole.push(letter);
            } else {
                for byte in letter.encode_utf8(&mut [0; 4]).bytes() {
                    write!(whole, "%{byte:02X}").ok();
                }
            }
        }
        Ok(self.heap.str(&whole))
    }

    fn decode_address(&mut self, call: &Call, kept: &str) -> Done<Value> {
        let text = self.argument(call, 0);
        let text = self.letters(text)?;
        let mut whole = Builder::default();
        let mut place = 0;
        while let Some(unit) = text.at(place) {
            if unit != 0x25 {
                whole.push_unit(unit);
                place += 1;
                continue;
            }
            let start = place;
            let mut bytes = Vec::new();
            let letter = loop {
                let byte = match text.at(place) {
                    Some(0x25) => hex(&text, place + 1, 2),
                    _ => None,
                };
                let Some(byte) = byte.and_then(|byte| u8::try_from(byte).ok()) else {
                    return Err(self.mistake(Mistake::Address, "URI malformed"));
                };
                place += 3;
                bytes.push(byte);
                match str::from_utf8(&bytes) {
                    Ok(text) => break text.chars().next(),
                    Err(error) if error.error_len().is_some() => break None,
                    Err(_) => {}
                }
            };
            match letter {
                None => return Err(self.mistake(Mistake::Address, "URI malformed")),
                Some(letter) if kept.contains(letter) => {
                    whole.push_part(&text, start..place);
                }
                Some(letter) => whole.push_letter(letter.into()),
            }
        }
        Ok(self.heap.text(whole.finish()))
    }
}
