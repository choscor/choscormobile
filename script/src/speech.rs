pub mod days;
pub mod figures;
pub mod tags;
pub mod tongues;

use alloc::string::String;
use alloc::vec::Vec;

pub type Part = (&'static str, String);

fn add(parts: &mut Vec<Part>, kind: &'static str, text: &str) {
    if text.is_empty() {
        return;
    }
    if kind == "literal"
        && let Some((last, words)) = parts.last_mut()
        && *last == kind
    {
        words.push_str(text);
        return;
    }
    parts.push((kind, text.into()));
}

pub fn joined(parts: &[Part]) -> String {
    parts.iter().map(|(_, text)| text.as_str()).collect()
}

#[derive(Clone, Debug)]
pub enum Speaker {
    Figures(figures::Figures),
    Days(days::Days),
    Plural(figures::Figures, bool),
    Order(Order),
    Distance(figures::Figures, &'static str, bool),
    List(&'static tongues::Tongue, String, &'static str, &'static str),
    Cutter(String, &'static str),
    Names(String, &'static str, [&'static str; 2], bool),
    Tag(tags::Tag),
}

#[derive(Clone, Debug)]
pub struct Order {
    pub tag: String,
    pub usage: &'static str,
    pub sensitivity: &'static str,
    pub is_numeric: bool,
    pub upper_first: &'static str,
    pub skips_marks: bool,
}
