use alloc::string::String;

use super::selectors::Reader;
use super::shorthands;
use super::tokens::{Cursor, Token};
use super::values::{Amount, Kind, Scale};

const DEEPEST: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(clippy::struct_excessive_bools)]
pub struct Surroundings {
    pub view: (f32, f32),
    pub density: f32,
    pub is_dark: bool,
    pub reduces_motion: bool,
    pub raises_contrast: bool,
    pub runs_scripts: bool,
}

impl Default for Surroundings {
    fn default() -> Self {
        Self {
            view: (360.0, 640.0),
            density: 2.0,
            is_dark: false,
            reduces_motion: false,
            raises_contrast: false,
            runs_scripts: true,
        }
    }
}

type Leaf<'l> = &'l dyn Fn(Option<&str>, Cursor<'_>) -> Option<bool>;

fn condition(cursor: &mut Cursor<'_>, leaf: Leaf<'_>, depth: u8) -> Option<bool> {
    let depth = depth.checked_sub(1)?;
    if cursor.eat_word("not") {
        return term(cursor, leaf, depth).map(|found| !found);
    }
    let mut result = term(cursor, leaf, depth);
    loop {
        if cursor.eat_word("and") {
            let next = term(cursor, leaf, depth);
            result = match (result, next) {
                (Some(false), _) | (_, Some(false)) => Some(false),
                (Some(true), Some(true)) => Some(true),
                _ => None,
            };
        } else if cursor.eat_word("or") {
            let next = term(cursor, leaf, depth);
            result = match (result, next) {
                (Some(true), _) | (_, Some(true)) => Some(true),
                (Some(false), Some(false)) => Some(false),
                _ => None,
            };
        } else {
            return result;
        }
    }
}

fn term(cursor: &mut Cursor<'_>, leaf: Leaf<'_>, depth: u8) -> Option<bool> {
    if cursor.eat_word("not") {
        return term(cursor, leaf, depth.checked_sub(1)?).map(|found| !found);
    }
    let mut ahead = *cursor;
    match ahead.solid()? {
        Token::Open('(') => {
            let inside = ahead.inside('(');
            *cursor = ahead;
            let is_nested = matches!(inside.peek(), Some(Token::Open('(') | Token::Function(_)))
                || inside.clone().eat_word("not");
            if is_nested {
                let mut nested = inside;
                let found = condition(&mut nested, leaf, depth);
                if nested.is_finished() {
                    return found;
                }
            }
            leaf(None, inside)
        }
        Token::Function(name) => {
            let inside = ahead.inside('(');
            *cursor = ahead;
            leaf(Some(&name.to_ascii_lowercase()), inside)
        }
        _ => None,
    }
}

#[must_use]
pub fn media(source: Cursor<'_>, around: &Surroundings) -> bool {
    source.is_finished()
        || source
            .by_commas()
            .any(|mut query| one_query(&mut query, around).unwrap_or(false))
}

fn one_query(cursor: &mut Cursor<'_>, around: &Surroundings) -> Option<bool> {
    let leaf = |name: Option<&str>, inside: Cursor<'_>| {
        if name.is_some() {
            return None;
        }
        feature(
            inside,
            &|name| media_feature(name, around),
            &scale_of(around.view),
        )
    };
    let mut ahead = *cursor;
    let is_not = ahead.eat_word("not");
    if !is_not {
        ahead.eat_word("only");
    }
    let Some(kind) = ahead.word() else {
        let found = condition(cursor, &leaf, DEEPEST)?;
        return cursor.is_finished().then_some(found);
    };
    let mut found = kind.eq_ignore_ascii_case("all") || kind.eq_ignore_ascii_case("screen");
    if ahead.eat_word("and") {
        found &= condition(&mut ahead, &leaf, DEEPEST)?;
    }
    ahead.is_finished().then_some(found != is_not)
}

const fn scale_of(view: (f32, f32)) -> Scale {
    Scale {
        view,
        container: view,
        ..Scale::PLAIN
    }
}

enum Fact {
    Number(f32, Kind),
    Ratio(f32),
    Word(&'static str),
}

fn media_feature(name: &str, around: &Surroundings) -> Option<Fact> {
    let (width, height) = around.view;
    let pick = |is_first: bool, first, second| Fact::Word(if is_first { first } else { second });
    Some(match name {
        "width" | "device-width" => Fact::Number(width, Kind::Length),
        "height" | "device-height" => Fact::Number(height, Kind::Length),
        "aspect-ratio" | "device-aspect-ratio" => Fact::Ratio(width / height.max(1.0)),
        "orientation" => pick(width > height, "landscape", "portrait"),
        "resolution" => Fact::Number(around.density, Kind::Density),
        "-webkit-device-pixel-ratio" | "-moz-device-pixel-ratio" => {
            Fact::Number(around.density, Kind::Number)
        }
        "color" => Fact::Number(8.0, Kind::Number),
        "color-index" | "monochrome" | "grid" => Fact::Number(0.0, Kind::Number),
        "-webkit-transform-3d" => Fact::Number(1.0, Kind::Number),
        "prefers-color-scheme" => pick(around.is_dark, "dark", "light"),
        "prefers-reduced-motion" => pick(around.reduces_motion, "reduce", "no-preference"),
        "prefers-contrast" => pick(around.raises_contrast, "more", "no-preference"),
        "prefers-reduced-transparency" | "prefers-reduced-data" => Fact::Word("no-preference"),
        "hover" | "any-hover" | "forced-colors" | "inverted-colors" => Fact::Word("none"),
        "pointer" | "any-pointer" => Fact::Word("coarse"),
        "scripting" => pick(around.runs_scripts, "enabled", "none"),
        "display-mode" => Fact::Word("browser"),
        "update" => Fact::Word("fast"),
        "overflow-block" | "overflow-inline" => Fact::Word("scroll"),
        "scan" => Fact::Word("progressive"),
        "color-gamut" => Fact::Word("srgb"),
        "dynamic-range" | "video-dynamic-range" => Fact::Word("standard"),
        _ => return None,
    })
}

enum Found {
    Number(f32, Kind),
    Ratio(f32),
    Word(String),
}

fn value(cursor: &mut Cursor<'_>, scale: &Scale) -> Option<Found> {
    if let Some((amount, kind)) = Amount::read(cursor) {
        let number = amount.px(scale);
        if kind == Kind::Number && cursor.eat('/') {
            let (below, _) = Amount::read(cursor)?;
            let below = below.px(scale);
            return Some(Found::Ratio(if below == 0.0 {
                f32::INFINITY
            } else {
                number / below
            }));
        }
        return Some(Found::Number(number, kind));
    }
    cursor
        .word()
        .map(|word| Found::Word(word.to_ascii_lowercase()))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sign {
    Less,
    LessOrEqual,
    Equal,
    MoreOrEqual,
    More,
}

impl Sign {
    fn read(cursor: &mut Cursor<'_>) -> Option<Self> {
        if cursor.eat('<') {
            return Some(if cursor.eat('=') {
                Self::LessOrEqual
            } else {
                Self::Less
            });
        }
        if cursor.eat('>') {
            return Some(if cursor.eat('=') {
                Self::MoreOrEqual
            } else {
                Self::More
            });
        }
        cursor.eat('=').then_some(Self::Equal)
    }

    const fn flipped(self) -> Self {
        match self {
            Self::Less => Self::More,
            Self::LessOrEqual => Self::MoreOrEqual,
            Self::Equal => Self::Equal,
            Self::MoreOrEqual => Self::LessOrEqual,
            Self::More => Self::Less,
        }
    }
}

fn holds(fact: &Fact, sign: Sign, wanted: &Found) -> Option<bool> {
    let (fact, wanted) = match (fact, wanted) {
        (Fact::Word(fact), Found::Word(wanted)) if sign == Sign::Equal => {
            return Some(fact == wanted);
        }
        (Fact::Ratio(fact), Found::Ratio(wanted) | Found::Number(wanted, Kind::Number)) => {
            (*fact, *wanted)
        }
        (Fact::Number(fact, kind), Found::Number(wanted, other)) => {
            let is_zero = *wanted == 0.0 && *other == Kind::Number && *kind == Kind::Length;
            (kind == other || is_zero).then_some((*fact, *wanted))?
        }
        _ => return None,
    };
    let is_same = (fact - wanted).abs() < 0.001;
    Some(match sign {
        Sign::Less => fact < wanted && !is_same,
        Sign::LessOrEqual => fact < wanted || is_same,
        Sign::Equal => is_same,
        Sign::MoreOrEqual => fact > wanted || is_same,
        Sign::More => fact > wanted && !is_same,
    })
}

fn feature(
    mut inside: Cursor<'_>,
    facts: &dyn Fn(&str) -> Option<Fact>,
    scale: &Scale,
) -> Option<bool> {
    let mut ahead = inside;
    if let Some(name) = ahead.word() {
        let name = name.to_ascii_lowercase();
        if ahead.is_finished() {
            return Some(match facts(&name)? {
                Fact::Number(value, _) | Fact::Ratio(value) => value != 0.0,
                Fact::Word(word) => !matches!(word, "none" | "no-preference"),
            });
        }
        if ahead.eat(':') {
            let (name, sign) = limits(&name);
            let wanted = value(&mut ahead, scale)?;
            ahead.is_finished().then_some(())?;
            return holds(&facts(&name)?, sign, &wanted);
        }
        if let Some(sign) = Sign::read(&mut ahead) {
            let fact = facts(&name)?;
            let wanted = value(&mut ahead, scale)?;
            ahead.is_finished().then_some(())?;
            return holds(&fact, sign, &wanted);
        }
        return None;
    }
    let first = value(&mut inside, scale)?;
    let sign = Sign::read(&mut inside)?;
    let fact = facts(&inside.word()?.to_ascii_lowercase())?;
    let mut found = holds(&fact, sign.flipped(), &first)?;
    if let Some(sign) = Sign::read(&mut inside) {
        found &= holds(&fact, sign, &value(&mut inside, scale)?)?;
    }
    inside.is_finished().then_some(found)
}

fn limits(name: &str) -> (String, Sign) {
    for (prefix, sign) in [("min-", Sign::MoreOrEqual), ("max-", Sign::LessOrEqual)] {
        if let Some(rest) = name.strip_prefix(prefix) {
            return (String::from(rest), sign);
        }
        let inner = ["-webkit-", "-moz-"]
            .into_iter()
            .find_map(|vendor| Some((vendor, name.strip_prefix(vendor)?.strip_prefix(prefix)?)));
        if let Some((vendor, rest)) = inner {
            return ([vendor, rest].concat(), sign);
        }
    }
    (String::from(name), Sign::Equal)
}

#[must_use]
pub fn container(
    mut cursor: Cursor<'_>,
    size: (Option<f32>, Option<f32>),
    scale: &Scale,
    custom: &dyn Fn(&str) -> Option<String>,
) -> bool {
    let facts = |name: &str| {
        let (width, height) = size;
        Some(match name {
            "width" | "inline-size" => Fact::Number(width?, Kind::Length),
            "height" | "block-size" => Fact::Number(height?, Kind::Length),
            "aspect-ratio" => Fact::Ratio(width? / height?.max(0.001)),
            "orientation" => Fact::Word(if width? > height? {
                "landscape"
            } else {
                "portrait"
            }),
            _ => return None,
        })
    };
    let leaf = |name: Option<&str>, inside: Cursor<'_>| match name {
        None => feature(inside, &facts, scale),
        Some("style") => {
            let mut inside = inside;
            let name = String::from(&*inside.word()?);
            let found = custom(&name);
            if inside.eat(':') {
                return Some(found.as_deref() == Some(inside.source()));
            }
            Some(found.is_some())
        }
        Some(_) => None,
    };
    condition(&mut cursor, &leaf, DEEPEST).unwrap_or(false) && cursor.is_finished()
}

#[must_use]
pub fn supports(mut cursor: Cursor<'_>) -> bool {
    let leaf = |name: Option<&str>, mut inside: Cursor<'_>| match name {
        None => {
            let name = inside.word()?;
            inside.eat(':').then_some(())?;
            Some(supports_declaration(&name, inside))
        }
        Some("selector") => Some(Reader::new(None).list(inside).is_some()),
        Some("font-tech") => Some(false),
        Some("font-format") => {
            let format = inside.word()?;
            Some(
                ["opentype", "truetype", "woff", "woff2"]
                    .into_iter()
                    .any(|known| format.eq_ignore_ascii_case(known)),
            )
        }
        Some(_) => None,
    };
    condition(&mut cursor, &leaf, DEEPEST).unwrap_or(false) && cursor.is_finished()
}

#[must_use]
pub fn supports_declaration(name: &str, value: Cursor<'_>) -> bool {
    let mut declarations = alloc::vec::Vec::new();
    shorthands::declare(name, value, false, &mut declarations).is_some()
}
