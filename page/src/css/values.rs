use alloc::rc::Rc;
use alloc::string::String;

use super::calc::{self, Math};
use super::tokens::{Cursor, Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Number,
    Percent,
    Px,
    Em,
    Rem,
    Ex,
    Ch,
    Cap,
    Ic,
    Lh,
    Rlh,
    Vw,
    Vh,
    Vmin,
    Vmax,
    Cqw,
    Cqh,
    Cqmin,
    Cqmax,
    Degree,
    Second,
    Dot,
    Part,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Number,
    Share,
    Length,
    Angle,
    Time,
    Density,
    Part,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub font: f32,
    pub root_font: f32,
    pub x_height: f32,
    pub digit: f32,
    pub capital: f32,
    pub line: f32,
    pub root_line: f32,
    pub view: (f32, f32),
    pub container: (f32, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Amount {
    Plain(f32, Unit),
    Math(Rc<Math>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Length {
    Line(f32, f32),
    Math(Rc<Math>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Extent<L> {
    Auto,
    None,
    Length(L),
    MinContent,
    MaxContent,
    FitContent(Option<L>),
    Stretch,
}

impl Scale {
    pub const PLAIN: Self = Self {
        font: 16.0,
        root_font: 16.0,
        x_height: 0.5,
        digit: 0.5,
        capital: 0.7,
        line: 1.2,
        root_line: 19.2,
        view: (360.0, 640.0),
        container: (360.0, 640.0),
    };

    #[must_use]
    pub const fn of(&self, unit: Unit) -> f32 {
        let (width, height) = self.view;
        let (across, down) = self.container;
        match unit {
            Unit::Number
            | Unit::Percent
            | Unit::Px
            | Unit::Degree
            | Unit::Second
            | Unit::Dot
            | Unit::Part => 1.0,
            Unit::Em | Unit::Ic => self.font,
            Unit::Rem => self.root_font,
            Unit::Ex => self.font * self.x_height,
            Unit::Ch => self.font * self.digit,
            Unit::Cap => self.font * self.capital,
            Unit::Lh => self.line,
            Unit::Rlh => self.root_line,
            Unit::Vw => width / 100.0,
            Unit::Vh => height / 100.0,
            Unit::Vmin => width.min(height) / 100.0,
            Unit::Vmax => width.max(height) / 100.0,
            Unit::Cqw => across / 100.0,
            Unit::Cqh => down / 100.0,
            Unit::Cqmin => across.min(down) / 100.0,
            Unit::Cqmax => across.max(down) / 100.0,
        }
    }
}

impl Unit {
    #[must_use]
    pub fn read(name: &str) -> Option<(f32, Self)> {
        let name = name.to_ascii_lowercase();
        Some(match name.as_str() {
            "px" => (1.0, Self::Px),
            "cm" => (96.0 / 2.54, Self::Px),
            "mm" => (96.0 / 25.4, Self::Px),
            "q" => (96.0 / 101.6, Self::Px),
            "in" => (96.0, Self::Px),
            "pt" => (96.0 / 72.0, Self::Px),
            "pc" => (16.0, Self::Px),
            "em" => (1.0, Self::Em),
            "rem" => (1.0, Self::Rem),
            "ex" | "rex" => (1.0, Self::Ex),
            "ch" | "rch" => (1.0, Self::Ch),
            "cap" | "rcap" => (1.0, Self::Cap),
            "ic" | "ric" => (1.0, Self::Ic),
            "lh" => (1.0, Self::Lh),
            "rlh" => (1.0, Self::Rlh),
            "vw" | "svw" | "lvw" | "dvw" | "vi" | "svi" | "lvi" | "dvi" => (1.0, Self::Vw),
            "vh" | "svh" | "lvh" | "dvh" | "vb" | "svb" | "lvb" | "dvb" => (1.0, Self::Vh),
            "vmin" | "svmin" | "lvmin" | "dvmin" => (1.0, Self::Vmin),
            "vmax" | "svmax" | "lvmax" | "dvmax" => (1.0, Self::Vmax),
            "cqw" | "cqi" => (1.0, Self::Cqw),
            "cqh" | "cqb" => (1.0, Self::Cqh),
            "cqmin" => (1.0, Self::Cqmin),
            "cqmax" => (1.0, Self::Cqmax),
            "deg" => (1.0, Self::Degree),
            "grad" => (0.9, Self::Degree),
            "rad" => (1.0_f32.to_degrees(), Self::Degree),
            "turn" => (360.0, Self::Degree),
            "s" => (1.0, Self::Second),
            "ms" => (0.001, Self::Second),
            "dppx" | "x" => (1.0, Self::Dot),
            "dpi" => (1.0 / 96.0, Self::Dot),
            "dpcm" => (2.54 / 96.0, Self::Dot),
            "fr" => (1.0, Self::Part),
            _ => return None,
        })
    }

    #[must_use]
    pub const fn kind(self) -> Kind {
        match self {
            Self::Number => Kind::Number,
            Self::Percent => Kind::Share,
            Self::Degree => Kind::Angle,
            Self::Second => Kind::Time,
            Self::Dot => Kind::Density,
            Self::Part => Kind::Part,
            _ => Kind::Length,
        }
    }
}

impl Amount {
    pub const ZERO: Self = Self::Plain(0.0, Unit::Px);

    pub fn read(cursor: &mut Cursor<'_>) -> Option<(Self, Kind)> {
        cursor.attempt(|cursor| match cursor.solid()? {
            Token::Number(value, _) => Some((Self::Plain(value, Unit::Number), Kind::Number)),
            Token::Percent(value) => Some((Self::Plain(value, Unit::Percent), Kind::Share)),
            Token::Measure(value, unit) => {
                let (factor, unit) = Unit::read(&unit)?;
                Some((Self::Plain(value * factor, unit), unit.kind()))
            }
            Token::Function(name) if calc::is_math(&name) => {
                let (math, kind) = calc::read(&name, cursor.inside('('))?;
                Some((Self::Math(math), kind))
            }
            _ => None,
        })
    }

    pub fn of_kind(cursor: &mut Cursor<'_>, wanted: &[Kind]) -> Option<Self> {
        cursor.attempt(|cursor| {
            let (amount, kind) = Self::read(cursor)?;
            if wanted.contains(&kind) {
                return Some(amount);
            }
            let is_zero = matches!(amount, Self::Plain(0.0, Unit::Number));
            (is_zero && wanted.contains(&Kind::Length)).then_some(Self::ZERO)
        })
    }

    pub fn length(cursor: &mut Cursor<'_>) -> Option<Self> {
        Self::of_kind(cursor, &[Kind::Length])
    }

    pub fn length_or_share(cursor: &mut Cursor<'_>) -> Option<Self> {
        Self::of_kind(cursor, &[Kind::Length, Kind::Share])
    }

    #[must_use]
    pub fn from_end(self) -> Self {
        let part = match self {
            Self::Plain(value, Unit::Percent) => {
                return Self::Plain(100.0 - value, Unit::Percent);
            }
            Self::Plain(value, unit) => Math::Leaf(value, unit),
            Self::Math(math) => Math::clone(&math),
        };
        Self::Math(Rc::new(Math::less_than_whole(part)))
    }

    pub fn not_negative(self) -> Option<Self> {
        (!matches!(self, Self::Plain(value, _) if value < 0.0)).then_some(self)
    }

    #[must_use]
    pub fn px(&self, scale: &Scale) -> f32 {
        self.at(scale, 0.0)
    }

    #[must_use]
    pub fn at(&self, scale: &Scale, basis: f32) -> f32 {
        let value = match self {
            Self::Plain(value, Unit::Percent) => value * basis / 100.0,
            Self::Plain(value, unit) => value * scale.of(*unit),
            Self::Math(math) => math.value(scale, basis),
        };
        if value.is_nan() {
            return 0.0;
        }
        value.clamp(-1e7, 1e7)
    }

    #[must_use]
    pub fn resolve(&self, scale: &Scale) -> Length {
        match self {
            Self::Plain(value, Unit::Percent) => Length::Line(0.0, *value),
            Self::Plain(..) => Length::Line(self.px(scale), 0.0),
            Self::Math(math) => match math.line(scale) {
                Some((px, share)) => Length::Line(
                    if px.is_nan() {
                        0.0
                    } else {
                        px.clamp(-1e7, 1e7)
                    },
                    share,
                ),
                None => Length::Math(Rc::new(math.fixed(scale))),
            },
        }
    }
}

impl Length {
    pub const ZERO: Self = Self::Line(0.0, 0.0);

    #[must_use]
    pub fn at(&self, basis: f32) -> f32 {
        match self {
            Self::Line(px, 0.0) => *px,
            Self::Line(px, share) => px + share * basis / 100.0,
            Self::Math(math) => {
                let value = math.value(&Scale::PLAIN, basis);
                if value.is_nan() { 0.0 } else { value }
            }
        }
    }

    #[must_use]
    pub fn has_share(&self) -> bool {
        match self {
            Self::Line(_, share) => *share != 0.0,
            Self::Math(_) => true,
        }
    }

    #[must_use]
    pub fn at_known(&self, basis: Option<f32>) -> Option<f32> {
        match basis {
            Some(basis) => Some(self.at(basis)),
            None => (!self.has_share()).then(|| self.at(0.0)),
        }
    }
}

impl<L> Extent<L> {
    pub fn map<M>(&self, change: impl Fn(&L) -> M) -> Extent<M> {
        match self {
            Self::Auto => Extent::Auto,
            Self::None => Extent::None,
            Self::Length(length) => Extent::Length(change(length)),
            Self::MinContent => Extent::MinContent,
            Self::MaxContent => Extent::MaxContent,
            Self::FitContent(length) => Extent::FitContent(length.as_ref().map(change)),
            Self::Stretch => Extent::Stretch,
        }
    }
}

impl Extent<Length> {
    #[must_use]
    pub const fn is_auto(&self) -> bool {
        matches!(self, Self::Auto)
    }

    #[must_use]
    pub fn at_known(&self, basis: Option<f32>) -> Option<f32> {
        match self {
            Self::Length(length) => length.at_known(basis),
            _ => None,
        }
    }
}

pub fn extent(cursor: &mut Cursor<'_>) -> Option<Extent<Amount>> {
    let extent = cursor.attempt(|cursor| {
        let Token::Word(word) = cursor.solid()? else {
            return None;
        };
        Some(match &*word.to_ascii_lowercase() {
            "auto" => Extent::Auto,
            "none" => Extent::None,
            "min-content" | "-webkit-min-content" => Extent::MinContent,
            "max-content" | "-webkit-max-content" => Extent::MaxContent,
            "fit-content" | "-webkit-fit-content" | "-moz-fit-content" => Extent::FitContent(None),
            "stretch" | "-webkit-fill-available" | "-moz-available" => Extent::Stretch,
            _ => return None,
        })
    });
    extent
        .or_else(|| {
            cursor.attempt(|cursor| match cursor.solid()? {
                Token::Function(name) if name.eq_ignore_ascii_case("fit-content") => {
                    let mut inside = cursor.inside('(');
                    let length = Amount::length_or_share(&mut inside)?;
                    Some(Extent::FitContent(Some(length)))
                }
                _ => None,
            })
        })
        .or_else(|| {
            Amount::length_or_share(cursor)?
                .not_negative()
                .map(Extent::Length)
        })
}

#[must_use]
pub fn number(cursor: &mut Cursor<'_>) -> Option<f32> {
    Amount::of_kind(cursor, &[Kind::Number]).map(|amount| amount.px(&Scale::PLAIN))
}

pub fn number_or_share(cursor: &mut Cursor<'_>) -> Option<f32> {
    Amount::of_kind(cursor, &[Kind::Number, Kind::Share]).map(|amount| match amount {
        Amount::Plain(value, Unit::Percent) => value / 100.0,
        amount => amount.at(&Scale::PLAIN, 1.0),
    })
}

pub fn whole(cursor: &mut Cursor<'_>) -> Option<i32> {
    cursor.attempt(|cursor| match cursor.solid()? {
        Token::Number(value, true) => Some(to_whole(value)),
        Token::Function(name) if calc::is_math(&name) => {
            let (math, kind) = calc::read(&name, cursor.inside('('))?;
            (kind == Kind::Number).then(|| to_whole(math.value(&Scale::PLAIN, 0.0) + 0.5))
        }
        _ => None,
    })
}

#[expect(clippy::cast_possible_truncation)]
fn to_whole(value: f32) -> i32 {
    choscormobile_math::floor(f64::from(value)) as i32
}

pub fn angle(cursor: &mut Cursor<'_>) -> Option<f32> {
    cursor.attempt(|cursor| {
        let (amount, kind) = Amount::read(cursor)?;
        let is_zero = matches!(amount, Amount::Plain(0.0, Unit::Number));
        (kind == Kind::Angle || is_zero).then(|| amount.px(&Scale::PLAIN))
    })
}

pub fn time(cursor: &mut Cursor<'_>) -> Option<f32> {
    Amount::of_kind(cursor, &[Kind::Time]).map(|amount| amount.px(&Scale::PLAIN))
}

pub fn address(cursor: &mut Cursor<'_>) -> Option<Rc<str>> {
    cursor.attempt(|cursor| match cursor.solid()? {
        Token::Address(address) => Some(Rc::from(&*address)),
        Token::Function(name)
            if name.eq_ignore_ascii_case("url") || name.eq_ignore_ascii_case("src") =>
        {
            match cursor.inside('(').solid()? {
                Token::Text(text) => Some(Rc::from(&*text)),
                _ => None,
            }
        }
        _ => None,
    })
}

pub fn text(cursor: &mut Cursor<'_>) -> Option<String> {
    cursor.attempt(|cursor| match cursor.solid()? {
        Token::Text(text) => Some(text.into_owned()),
        _ => None,
    })
}
