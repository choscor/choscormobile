use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString as _};
use alloc::vec::Vec;

use crate::css::kinds::Counting;
use crate::css::properties::Style;

#[derive(Default)]
pub struct Counters {
    values: Vec<(Rc<str>, i32, usize)>,
    depth: usize,
}

impl Counters {
    pub fn enter(&mut self, style: &Style) -> usize {
        self.depth += 1;
        let shape = &style.shape;
        for (name, value) in shape.counter_reset.iter() {
            self.start(name, *value);
        }
        for (name, by) in shape.counter_increment.iter() {
            let value = self.get(name);
            self.set(name, value.saturating_add(*by));
        }
        for (name, value) in shape.counter_set.iter() {
            self.set(name, *value);
        }
        self.depth
    }

    fn start(&mut self, name: &Rc<str>, value: i32) {
        let depth = self.depth;
        let same = self
            .values
            .iter_mut()
            .find(|(known, _, level)| *known == *name && *level == depth);
        match same {
            Some(found) => found.1 = value,
            None => self.values.push((Rc::clone(name), value, depth)),
        }
    }

    pub fn leave(&mut self, level: usize) {
        self.values.retain(|(_, _, depth)| *depth <= level);
        self.depth = level - 1;
    }

    pub fn get(&self, name: &str) -> i32 {
        let mut values = self.values.iter().rev();
        values
            .find(|(known, ..)| **known == *name)
            .map_or(0, |(_, value, _)| *value)
    }

    pub fn set(&mut self, name: &str, value: i32) {
        let mut values = self.values.iter_mut().rev();
        match values.find(|(known, ..)| **known == *name) {
            Some(found) => found.1 = value,
            None => self.values.push((Rc::from(name), value, self.depth)),
        }
    }

    pub fn all(&self, name: &str) -> Vec<i32> {
        let values = self.values.iter();
        let found: Vec<i32> = values
            .filter(|(known, ..)| **known == *name)
            .map(|(_, value, _)| *value)
            .collect();
        if found.is_empty() {
            return Vec::from([0]);
        }
        found
    }
}

fn letters(value: i32, first: char, count: u32) -> Option<String> {
    let mut rest = u32::try_from(value).ok().filter(|value| *value > 0)?;
    let mut found = Vec::new();
    while rest > 0 {
        rest -= 1;
        found.push(char::from_u32(u32::from(first) + rest % count)?);
        rest /= count;
    }
    Some(found.into_iter().rev().collect())
}

fn greek(value: i32) -> Option<String> {
    let text = letters(value, 'A', 24)?;
    let alphabet: Vec<char> = "αβγδεζηθικλμνξοπρστυφχψω".chars().collect();
    let found = text
        .bytes()
        .map(|letter| alphabet[usize::from(letter - b'A')]);
    Some(found.collect())
}

fn roman(value: i32) -> Option<String> {
    let mut rest = value;
    if !(1..4000).contains(&rest) {
        return None;
    }
    let mut text = String::new();
    for (size, sign) in [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ] {
        while rest >= size {
            text.push_str(sign);
            rest -= size;
        }
    }
    Some(text)
}

pub fn written(style: &Counting, value: i32) -> String {
    let found = match style {
        Counting::None => return String::new(),
        Counting::Disc => return String::from("•"),
        Counting::Circle => return String::from("◦"),
        Counting::Square => return String::from("▪"),
        Counting::Open => return String::from("▾"),
        Counting::Closed => return String::from("▸"),
        Counting::Text(text) => return String::from(&**text),
        Counting::DecimalZero => Some(format!("{value:02}")),
        Counting::Decimal => None,
        Counting::LowerAlpha => letters(value, 'a', 26),
        Counting::UpperAlpha => letters(value, 'A', 26),
        Counting::LowerRoman => roman(value),
        Counting::UpperRoman => roman(value).map(|text| text.to_ascii_uppercase()),
        Counting::LowerGreek => greek(value),
    };
    found.unwrap_or_else(|| value.to_string())
}

pub fn marker(style: &Counting, value: i32) -> String {
    let text = written(style, value);
    match style {
        Counting::None
        | Counting::Disc
        | Counting::Circle
        | Counting::Square
        | Counting::Open
        | Counting::Closed
        | Counting::Text(_) => text,
        _ => format!("{text}."),
    }
}
