use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::conditions;
use super::kinds;
use super::selectors::{List, Reader};
use super::shorthands::{Declaration, declare};
use super::tokens::{Cursor, Token};
use super::values;

const DEEPEST: u8 = 32;

#[derive(Clone, Debug)]
pub enum Gate {
    Media(Rc<str>),
    Container(Option<Rc<str>>, Rc<str>),
    Scope(List, Option<List>),
}

#[derive(Debug)]
pub struct Gated {
    pub gate: Gate,
    pub outer: Option<Rc<Self>>,
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub selectors: List,
    pub declarations: Rc<[Declaration]>,
    pub gates: Option<Rc<Gated>>,
    pub layer: Option<Rc<str>>,
}

#[derive(Clone, Debug)]
pub struct Keyframe {
    pub at: f32,
    pub declarations: Rc<[Declaration]>,
}

#[derive(Clone, Debug)]
pub struct Face {
    pub family: Rc<str>,
    pub sources: Vec<(Rc<str>, Option<Rc<str>>)>,
    pub weight: (f32, f32),
    pub is_italic: bool,
    pub ranges: Vec<(u32, u32)>,
}

#[derive(Clone, Debug)]
pub struct Import {
    pub address: Rc<str>,
    pub media: Rc<str>,
    pub layer: Option<Rc<str>>,
}

#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub imports: Vec<Import>,
    pub rules: Vec<Rule>,
    pub layers: Vec<Rc<str>>,
    pub keyframes: BTreeMap<Rc<str>, Rc<[Keyframe]>>,
    pub faces: Vec<Face>,
}

#[derive(Clone, Default)]
struct Place {
    parent: Option<List>,
    gates: Option<Rc<Gated>>,
    layer: Option<Rc<str>>,
    depth: u8,
}

impl Place {
    fn gated(&self, gate: Gate) -> Self {
        Self {
            gates: Some(Rc::new(Gated {
                gate,
                outer: self.gates.clone(),
            })),
            ..self.clone()
        }
    }
}

#[must_use]
pub fn split(text: &str) -> Vec<Rc<str>> {
    let mut rules = Vec::new();
    let mut cursor = Cursor::new(text);
    cursor.skip_spaces();
    while !cursor.is_finished() {
        let start = cursor.rest();
        loop {
            match cursor.token() {
                Some(Token::Open('{')) => {
                    let _ = cursor.inside('{');
                    break;
                }
                Some(Token::Mark(';')) | None => break,
                _ => {}
            }
        }
        let length = start.len() - cursor.rest().len();
        rules.push(Rc::from(start.get(..length).unwrap_or_default().trim()));
        cursor.skip_spaces();
    }
    rules
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub value: String,
    pub is_important: bool,
}

#[must_use]
pub fn words(text: &str) -> Vec<String> {
    let mut cursor = Cursor::new(text);
    let mut found = Vec::new();
    cursor.skip_spaces();
    while !cursor.is_finished() {
        let start = cursor.place();
        loop {
            let before = cursor;
            match cursor.token() {
                Some(Token::Function(_)) => {
                    let _ = cursor.inside('(');
                }
                Some(Token::Space) => {
                    cursor = before;
                    break;
                }
                None => break,
                _ => {}
            }
        }
        found.push(cursor.since(start).into());
        cursor.skip_spaces();
    }
    found
}

#[must_use]
pub fn entries(text: &str) -> Vec<Entry> {
    let mut found = Vec::new();
    let mut cursor = Cursor::new(text);
    while !cursor.is_finished() {
        let part = cursor.until(&[';']);
        cursor.eat(';');
        let mut ahead = part;
        let Some(name) = ahead.word() else {
            continue;
        };
        if !ahead.eat(':') {
            continue;
        }
        let (value, is_important) = without_important(ahead);
        let is_custom = name.starts_with("--");
        let name = if is_custom {
            String::from(name)
        } else {
            name.to_ascii_lowercase()
        };
        if is_custom
            || super::shorthands::is_known(&name) && conditions::supports_declaration(&name, value)
        {
            found.push(Entry {
                name,
                value: value.source().into(),
                is_important,
            });
        }
    }
    found
}

#[must_use]
pub fn declarations(text: &str) -> Vec<Declaration> {
    let mut found = Vec::new();
    let mut cursor = Cursor::new(text);
    while !cursor.is_finished() {
        if !one_declaration(&mut cursor, &mut found) {
            let _ = cursor.until(&[';']);
        }
        cursor.eat(';');
    }
    found
}

fn one_declaration(cursor: &mut Cursor<'_>, found: &mut Vec<Declaration>) -> bool {
    let mut ahead = *cursor;
    let Some(name) = ahead.word() else {
        return false;
    };
    if !ahead.eat(':') {
        return false;
    }
    let value = ahead.until(&[';', '}']);
    let is_custom = name.starts_with("--");
    if !is_custom && has_block(value) {
        return false;
    }
    let (value, is_important) = without_important(value);
    declare(&name, value, is_important, found);
    *cursor = ahead;
    true
}

fn has_block(mut value: Cursor<'_>) -> bool {
    while let Some(token) = value.token() {
        if token == Token::Open('{') {
            return true;
        }
    }
    false
}

fn without_important(value: Cursor<'_>) -> (Cursor<'_>, bool) {
    let source = value.source();
    let split = source.rfind('!').and_then(|at| {
        let word = source.get(at + 1..)?;
        let mut word = Cursor::new(word);
        (word.eat_word("important") && word.is_finished()).then(|| source.get(..at))?
    });
    match split {
        Some(rest) => (Cursor::new(rest), true),
        None => (Cursor::new(source), false),
    }
}

impl Sheet {
    #[must_use]
    pub fn read(text: &str) -> Self {
        let mut sheet = Self::default();
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
        let place = Place {
            depth: DEEPEST,
            ..Place::default()
        };
        sheet.block(&mut Cursor::new(text), &place);
        sheet
    }

    fn block(&mut self, cursor: &mut Cursor<'_>, place: &Place) {
        let mut waiting = Vec::new();
        while !cursor.is_finished() {
            if cursor.eat(';') {
                continue;
            }
            if cursor.eat('}') {
                continue;
            }
            if let Some(Token::At(name)) = cursor.peek() {
                cursor.solid();
                let name = name.to_ascii_lowercase();
                self.flush(&mut waiting, place);
                self.at_rule(&name, cursor, place);
                continue;
            }
            if place.parent.is_some() && one_declaration(cursor, &mut waiting) {
                continue;
            }
            self.flush(&mut waiting, place);
            let stops: &[char] = if place.parent.is_some() {
                &['{', ';']
            } else {
                &['{']
            };
            let prelude = cursor.until(stops);
            if !cursor.eat('{') {
                continue;
            }
            let mut inside = cursor.inside('{');
            self.style(prelude, &mut inside, place);
        }
        self.flush(&mut waiting, place);
    }

    fn flush(&mut self, waiting: &mut Vec<Declaration>, place: &Place) {
        if waiting.is_empty() {
            return;
        }
        let Some(selectors) = place.parent.clone() else {
            waiting.clear();
            return;
        };
        self.rules.push(Rule {
            selectors,
            declarations: core::mem::take(waiting).into(),
            gates: place.gates.clone(),
            layer: place.layer.clone(),
        });
    }

    fn style(&mut self, prelude: Cursor<'_>, inside: &mut Cursor<'_>, place: &Place) {
        let Some(depth) = place.depth.checked_sub(1) else {
            return;
        };
        let Some(selectors) = Reader::new(place.parent.as_ref()).list(prelude) else {
            return;
        };
        let inner = Place {
            parent: Some(selectors),
            depth,
            ..place.clone()
        };
        self.block(inside, &inner);
    }

    fn at_rule(&mut self, name: &str, cursor: &mut Cursor<'_>, place: &Place) {
        let prelude = cursor.until(&['{', ';', '}']);
        if !cursor.eat('{') {
            match name {
                "import" => self.import(prelude),
                "layer" => {
                    for name in prelude.by_commas() {
                        self.enter_layer(name.source(), place);
                    }
                }
                _ => {}
            }
            return;
        }
        let mut inside = cursor.inside('{');
        let Some(depth) = place.depth.checked_sub(1) else {
            return;
        };
        let inner = match name {
            "media" => place.gated(Gate::Media(Rc::from(prelude.source()))),
            "supports" if conditions::supports(prelude) => place.clone(),
            "container" => {
                let mut ahead = prelude;
                let name = ahead
                    .word()
                    .filter(|word| !word.eq_ignore_ascii_case("not"))
                    .map(|word| Rc::from(&*word));
                let rest = if name.is_some() { ahead } else { prelude };
                place.gated(Gate::Container(name, Rc::from(rest.source())))
            }
            "layer" => Place {
                layer: Some(self.enter_layer(prelude.source(), place)),
                ..place.clone()
            },
            "scope" => match scope(prelude) {
                Some(gate) => place.gated(gate),
                None => return,
            },
            "keyframes" | "-webkit-keyframes" => {
                let mut prelude = prelude;
                let name = values::text(&mut prelude)
                    .or_else(|| prelude.word().map(|word| String::from(&*word)));
                if let Some(name) = name {
                    self.keyframes.insert(Rc::from(name), keyframes(inside));
                }
                return;
            }
            "font-face" => {
                self.faces.extend(face(inside));
                return;
            }
            _ => return,
        };
        self.block(&mut inside, &Place { depth, ..inner });
    }

    fn enter_layer(&mut self, name: &str, place: &Place) -> Rc<str> {
        let mut full = match &place.layer {
            Some(outer) => [outer, "."].concat(),
            None => String::new(),
        };
        if name.is_empty() {
            full = alloc::format!("{full}({})", self.layers.len());
        } else {
            full.push_str(name);
        }
        let full: Rc<str> = Rc::from(full);
        if !self.layers.contains(&full) {
            self.layers.push(Rc::clone(&full));
        }
        full
    }

    fn import(&mut self, mut prelude: Cursor<'_>) {
        if !self.rules.is_empty() {
            return;
        }
        let address =
            values::address(&mut prelude).or_else(|| values::text(&mut prelude).map(Rc::from));
        let Some(address) = address else {
            return;
        };
        let mut layer = None;
        if prelude.eat_word("layer") {
            layer = Some(self.enter_layer("", &Place::default()));
        }
        loop {
            let mut ahead = prelude;
            let Some(Token::Function(name)) = ahead.solid() else {
                break;
            };
            let inside = ahead.inside('(');
            if name.eq_ignore_ascii_case("layer") {
                layer = Some(self.enter_layer(inside.source(), &Place::default()));
            } else if name.eq_ignore_ascii_case("supports") {
                let mut declaration = inside;
                let plain = declaration.word().is_some_and(|name| {
                    declaration.eat(':') && conditions::supports_declaration(&name, declaration)
                });
                if !plain && !conditions::supports(inside) {
                    return;
                }
            } else {
                break;
            }
            prelude = ahead;
        }
        self.imports.push(Import {
            address,
            media: Rc::from(prelude.source()),
            layer,
        });
    }
}

fn scope(mut prelude: Cursor<'_>) -> Option<Gate> {
    let reader = Reader::new(None);
    prelude.eat('(').then_some(())?;
    let start = reader.list(prelude.inside('('))?;
    let end = if prelude.eat_word("to") {
        prelude.eat('(').then_some(())?;
        Some(reader.list(prelude.inside('('))?)
    } else {
        None
    };
    Some(Gate::Scope(start, end))
}

fn keyframes(mut cursor: Cursor<'_>) -> Rc<[Keyframe]> {
    let mut frames: Vec<Keyframe> = Vec::new();
    while !cursor.is_finished() {
        let prelude = cursor.until(&['{']);
        if !cursor.eat('{') {
            break;
        }
        let declarations: Rc<[Declaration]> = declarations(cursor.inside('{').source()).into();
        for mut part in prelude.by_commas() {
            let at = if part.eat_word("from") {
                0.0
            } else if part.eat_word("to") {
                1.0
            } else if let Some(Token::Percent(share)) = part.solid() {
                share / 100.0
            } else {
                continue;
            };
            if (0.0..=1.0).contains(&at) {
                frames.push(Keyframe {
                    at,
                    declarations: Rc::clone(&declarations),
                });
            }
        }
    }
    frames.sort_by(|one, two| one.at.total_cmp(&two.at));
    frames.into()
}

fn face(mut cursor: Cursor<'_>) -> Option<Face> {
    let mut face = Face {
        family: Rc::from(""),
        sources: Vec::new(),
        weight: (400.0, 400.0),
        is_italic: false,
        ranges: Vec::new(),
    };
    while !cursor.is_finished() {
        let name = cursor.word();
        let mut value = cursor.until(&[';']);
        cursor.eat(';');
        let Some(name) = name.filter(|_| value.eat(':')) else {
            continue;
        };
        match &*name.to_ascii_lowercase() {
            "font-family" => {
                if let Some([family, ..]) = kinds::families(&mut value).as_deref() {
                    face.family = family.clone();
                }
            }
            "src" => face.sources = sources(value),
            "font-weight" => {
                let mut read = || {
                    if value.eat_word("normal") {
                        return Some(400.0);
                    }
                    if value.eat_word("bold") {
                        return Some(700.0);
                    }
                    values::number(&mut value)
                };
                if let Some(least) = read() {
                    face.weight = (least, read().unwrap_or(least));
                }
            }
            "font-style" => face.is_italic = !value.eat_word("normal"),
            "unicode-range" => {
                face.ranges = value.source().split(',').filter_map(range).collect();
            }
            _ => {}
        }
    }
    (!face.family.is_empty() && !face.sources.is_empty()).then_some(face)
}

fn sources(value: Cursor<'_>) -> Vec<(Rc<str>, Option<Rc<str>>)> {
    let mut sources = Vec::new();
    for mut part in value.by_commas() {
        let Some(address) = values::address(&mut part) else {
            continue;
        };
        let format = match part.solid() {
            Some(Token::Function(name)) if name.eq_ignore_ascii_case("format") => {
                let mut inside = part.inside('(');
                values::text(&mut inside)
                    .or_else(|| inside.word().map(|word| String::from(&*word)))
                    .map(Rc::from)
            }
            _ => None,
        };
        sources.push((address, format));
    }
    sources
}

fn range(text: &str) -> Option<(u32, u32)> {
    let text = text.trim();
    let digits = text
        .strip_prefix("U+")
        .or_else(|| text.strip_prefix("u+"))?;
    let parse = |digits: &str| u32::from_str_radix(digits, 16).ok();
    if let Some((first, last)) = digits.split_once('-') {
        return Some((parse(first)?, parse(last)?));
    }
    Some((
        parse(&digits.replace('?', "0"))?,
        parse(&digits.replace('?', "F"))?,
    ))
}
