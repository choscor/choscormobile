use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use crate::color::{Color, Rgba};
use crate::geometry::{Insets, Point};
use crate::icon::Icon;
use crate::motion::{Curve, Pose, Transition};
use crate::screen::{Event, Press};
use crate::view::{
    Align, Axis, Border, Field, Font, Key, Keyboard, Kind, Layer, Style, TouchUse, View, Weight,
};

const DEEPEST_VIEW: usize = 64;
const MOST_VIEWS: usize = 20_000;
const LARGEST_LENGTH: f32 = 10_000_000.0;
const LARGEST_FONT: f32 = 300.0;
const LARGEST_ZOOM: f32 = 10.0;
pub const FIRST_SYSTEM_KEY: u32 = 1 << 31;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireError {
    CutShort,
    LeftOver,
    TooDeep,
    TooManyViews,
    UnknownKind(u8),
    UnknownIcon(String),
    UnknownProperty(u8),
    UnknownValue { property: u8, value: u8 },
    BadLength { property: u8 },
    BadText,
}

impl fmt::Display for WireError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CutShort | Self::LeftOver | Self::UnknownKind(_) | Self::UnknownProperty(_) => {
                formatter.write_str("the screen's description is damaged")
            }
            Self::UnknownIcon(name) => write!(formatter, "there is no icon '{name}'"),
            Self::TooDeep => write!(formatter, "views are nested more than {DEEPEST_VIEW} deep"),
            Self::TooManyViews => write!(formatter, "a screen holds more than {MOST_VIEWS} views"),
            Self::UnknownValue { property, value } => {
                write!(formatter, "property {property} can't be {value}")
            }
            Self::BadLength { property } => {
                write!(
                    formatter,
                    "property {property} needs a length from 0 to {LARGEST_LENGTH}"
                )
            }
            Self::BadText => formatter.write_str("text must be valid UTF-8"),
        }
    }
}

impl core::error::Error for WireError {}

struct Reader<'a> {
    bytes: &'a [u8],
    views: usize,
}

pub fn decode(bytes: &[u8]) -> Result<View, WireError> {
    let mut reader = Reader { bytes, views: 0 };
    let view = reader.view(0)?;
    if reader.bytes.is_empty() {
        Ok(view)
    } else {
        Err(WireError::LeftOver)
    }
}

const fn phase_byte(phase: Press) -> u8 {
    match phase {
        Press::Began => 0,
        Press::Moved => 1,
        Press::Ended => 2,
        Press::Cancelled => 3,
    }
}

pub fn encode(event: &Event) -> Vec<u8> {
    let (kind, key) = match event {
        Event::Tap(key, _) => (1, key),
        Event::Press(key, _) => (2, key),
        Event::Drag { key, .. } => (3, key),
        Event::Text(key, _) => (4, key),
        Event::Submit(key) => (5, key),
        Event::Focus(key, _) => (6, key),
        Event::Rows { key, .. } => (7, key),
        Event::Hold(key) => (8, key),
        Event::Refresh(key) => (10, key),
        Event::Pinch { key, .. } => (9, key),
    };
    let mut bytes = vec![kind];
    bytes.extend(key.0.to_le_bytes());
    match event {
        Event::Submit(_) | Event::Hold(_) | Event::Refresh(_) => {}
        Event::Tap(_, count) => bytes.push(*count),
        Event::Press(_, on) | Event::Focus(_, on) => bytes.push(u8::from(*on)),
        Event::Drag {
            phase,
            at,
            size,
            speed,
            ..
        } => {
            bytes.push(phase_byte(*phase));
            for length in [at.x, at.y, size.width, size.height, speed.x, speed.y] {
                bytes.extend(length.to_le_bytes());
            }
        }
        Event::Pinch {
            phase, from, to, ..
        } => {
            bytes.push(phase_byte(*phase));
            for point in from.iter().chain(to) {
                bytes.extend(point.x.to_le_bytes());
                bytes.extend(point.y.to_le_bytes());
            }
        }
        Event::Rows {
            offset,
            viewport,
            sizes,
            ..
        } => {
            for length in [offset, viewport].into_iter().chain(sizes) {
                bytes.extend(length.to_le_bytes());
            }
        }
        Event::Text(_, text) => bytes.extend(text.as_bytes()),
    }
    bytes
}

impl Reader<'_> {
    fn take<const LENGTH: usize>(&mut self) -> Result<[u8; LENGTH], WireError> {
        let (taken, rest) = self.bytes.split_first_chunk().ok_or(WireError::CutShort)?;
        self.bytes = rest;
        Ok(*taken)
    }

    fn byte(&mut self) -> Result<u8, WireError> {
        self.take().map(|[byte]| byte)
    }

    fn whole(&mut self) -> Result<u32, WireError> {
        self.take().map(u32::from_le_bytes)
    }

    fn length(&mut self, property: u8) -> Result<f32, WireError> {
        let value = self.take().map(f32::from_le_bytes)?;
        if (0.0..=LARGEST_LENGTH).contains(&value) {
            Ok(value)
        } else {
            Err(WireError::BadLength { property })
        }
    }

    fn signed(&mut self, property: u8) -> Result<f32, WireError> {
        let value = self.take().map(f32::from_le_bytes)?;
        if (-LARGEST_LENGTH..=LARGEST_LENGTH).contains(&value) {
            Ok(value)
        } else {
            Err(WireError::BadLength { property })
        }
    }

    fn curve(&mut self, property: u8) -> Result<Curve, WireError> {
        let curve = if self.choice(property, &[false, true])? {
            Curve::Spring {
                stiffness: self.length(property)?,
                damping: self.length(property)?,
            }
        } else {
            let mut points = [0.0; 4];
            for point in &mut points {
                *point = self.signed(property)?;
            }
            Curve::Bezier {
                points,
                milliseconds: self.whole()?,
            }
        };
        if curve.is_sound() {
            Ok(curve)
        } else {
            Err(WireError::BadLength { property })
        }
    }

    fn text(&mut self) -> Result<String, WireError> {
        let length = usize::try_from(self.whole()?).map_err(|_| WireError::CutShort)?;
        let (text, rest) = self
            .bytes
            .split_at_checked(length)
            .ok_or(WireError::CutShort)?;
        self.bytes = rest;
        str::from_utf8(text)
            .map(String::from)
            .map_err(|_| WireError::BadText)
    }

    fn view(&mut self, depth: usize) -> Result<View, WireError> {
        if depth >= DEEPEST_VIEW {
            return Err(WireError::TooDeep);
        }
        self.views += 1;
        if self.views > MOST_VIEWS {
            return Err(WireError::TooManyViews);
        }
        let kind = match self.byte()? {
            1 => Kind::Column,
            2 => Kind::Row,
            3 => Kind::Stack,
            4 => Kind::Text(self.text()?),
            5 => Kind::Spacer,
            6 => Kind::Scroll(self.choice(0, &[Axis::Down, Axis::Across])?),
            7 => Kind::Field(Field {
                text: self.text()?,
                placeholder: self.text()?,
                secure: self.choice(0, &[false, true])?,
                multiline: self.choice(0, &[false, true])?,
                keyboard: self.choice(0, &[Keyboard::Letters, Keyboard::Number])?,
            }),
            8 => {
                let name = self.text()?;
                Kind::Icon(Icon::named(&name).ok_or(WireError::UnknownIcon(name))?)
            }
            9 => Kind::Offstage,
            kind => return Err(WireError::UnknownKind(kind)),
        };
        let mut style = Style::default();
        for _ in 0..self.byte()? {
            self.property(&mut style)?;
        }
        let children = (0..self.whole()?)
            .map(|_| self.view(depth + 1))
            .collect::<Result<Vec<_>, _>>()?;
        let (children, layers) = children
            .into_iter()
            .partition(|child| child.style.layer == Layer::Inside);
        let mut view = View::styled(kind, style, children);
        view.layers = layers;
        Ok(view)
    }

    fn property(&mut self, style: &mut Style) -> Result<(), WireError> {
        let property = self.byte()?;
        match property {
            1 => {
                style.padding = Insets {
                    top: self.length(property)?,
                    trailing: self.length(property)?,
                    bottom: self.length(property)?,
                    leading: self.length(property)?,
                }
            }
            2 => style.gap = self.length(property)?,
            3 => style.width = Some(self.length(property)?),
            4 => style.height = Some(self.length(property)?),
            5 => style.grow = Some(self.length(property)?),
            6 => style.background = Some(self.color(property)?),
            7 => style.corner = self.length(property)?,
            8 => style.font = Some(self.font(property)?),
            9 => style.color = Some(self.color(property)?),
            10 => style.align = self.choice(property, &ALIGNS)?,
            11 => style.key = Some(self.key(property)?),
            12 => style.disabled = self.choice(property, &[false, true])?,
            13 => style.opacity = Some(self.length(property)?),
            14 => {
                let bits = self.whole()?;
                style.touch = TouchUse::from_bits(bits).ok_or(WireError::BadLength { property })?;
            }
            15 => {
                style.weight = Some(self.choice(property, &[Weight::Regular, Weight::Semibold])?);
            }
            16 => style.line_limit = Some(self.whole()?),
            17 => style.text_align = Some(self.choice(property, &ALIGNS)?),
            18 => {
                let color = self.color(property)?;
                style.border = Some(Border {
                    color,
                    width: self.length(property)?,
                });
            }
            19 => style.across.smallest = self.length(property)?,
            20 => style.across.largest = Some(self.length(property)?),
            21 => style.down.smallest = self.length(property)?,
            23 => style.name = Some(self.whole()?),
            29 => {
                style.layer = self.choice(property, &LAYERS)?;
            }
            28 => style.order = Some(self.whole()?),
            24 => {
                let pose = self.choice(property, &POSES)?;
                style.transition = Some(Transition {
                    pose,
                    curve: self.curve(property)?,
                });
            }
            25 => style.animate = Some(self.curve(property)?),
            26 => {
                style.shift = Point {
                    x: self.signed(property)?,
                    y: self.signed(property)?,
                };
            }
            27 => style.zoom = self.length(property)?.min(LARGEST_ZOOM),
            22 => style.down.largest = Some(self.length(property)?),
            property => return Err(WireError::UnknownProperty(property)),
        }
        Ok(())
    }

    fn choice<T: Copy>(&mut self, property: u8, choices: &[T]) -> Result<T, WireError> {
        let value = self.byte()?;
        choices
            .get(usize::from(value))
            .copied()
            .ok_or(WireError::UnknownValue { property, value })
    }

    fn key(&mut self, property: u8) -> Result<Key, WireError> {
        match self.whole()? {
            key if key < FIRST_SYSTEM_KEY => Ok(Key(key)),
            _ => Err(WireError::BadLength { property }),
        }
    }

    fn font(&mut self, property: u8) -> Result<Font, WireError> {
        if !self.choice(property, &[false, true])? {
            return self.choice(property, &FONTS);
        }
        let points = self.length(property)?;
        if (1.0..=LARGEST_FONT).contains(&points) {
            Ok(Font::Points(points))
        } else {
            Err(WireError::BadLength { property })
        }
    }

    fn color(&mut self, property: u8) -> Result<Color, WireError> {
        if self.choice(property, &[false, true])? {
            self.whole().map(Rgba::from_hex).map(Color::Exact)
        } else {
            self.choice(property, &COLORS)
        }
    }
}

const LAYERS: [Layer; 3] = [Layer::Inside, Layer::Behind, Layer::Over];
const POSES: [Pose; 7] = [
    Pose::Still,
    Pose::Faded,
    Pose::Leading,
    Pose::Trailing,
    Pose::Top,
    Pose::Bottom,
    Pose::Small,
];

const FONTS: [Font; 7] = [
    Font::LargeTitle,
    Font::Title,
    Font::Heading,
    Font::Body,
    Font::Callout,
    Font::Footnote,
    Font::Caption,
];

const ALIGNS: [Align; 9] = [
    Align::Center,
    Align::Top,
    Align::Bottom,
    Align::Leading,
    Align::Trailing,
    Align::TopLeading,
    Align::TopTrailing,
    Align::BottomLeading,
    Align::BottomTrailing,
];

const COLORS: [Color; 14] = [
    Color::Text,
    Color::Secondary,
    Color::Tertiary,
    Color::Accent,
    Color::Danger,
    Color::Warning,
    Color::Success,
    Color::Surface,
    Color::Background,
    Color::Separator,
    Color::Placeholder,
    Color::White,
    Color::Black,
    Color::Clear,
];
