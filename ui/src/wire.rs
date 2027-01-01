use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::color::{Color, Rgba};
use crate::geometry::Insets;
use crate::view::{Action, Align, ButtonLook, Font, Kind, Style, View};

const DEEPEST_VIEW: usize = 64;
const MOST_VIEWS: usize = 20_000;
const LARGEST_LENGTH: f32 = 100_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    CutShort,
    LeftOver,
    TooDeep,
    TooManyViews,
    UnknownKind(u8),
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
            5 => Kind::Button(self.text()?),
            6 => Kind::Spacer,
            kind => return Err(WireError::UnknownKind(kind)),
        };
        let mut style = Style::default();
        for _ in 0..self.byte()? {
            self.property(&mut style)?;
        }
        let children = (0..self.whole()?)
            .map(|_| self.view(depth + 1))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(View {
            kind,
            style,
            children,
        })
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
            8 => style.font = Some(self.choice(property, &FONTS)?),
            9 => style.color = Some(self.color(property)?),
            10 => style.align = self.choice(property, &ALIGNS)?,
            11 => style.action = Some(Action(self.whole()?)),
            12 => style.disabled = self.choice(property, &[false, true])?,
            13 => style.look = self.choice(property, &LOOKS)?,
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

    fn color(&mut self, property: u8) -> Result<Color, WireError> {
        if self.choice(property, &[false, true])? {
            self.whole().map(Rgba::from_hex).map(Color::Exact)
        } else {
            self.choice(property, &COLORS)
        }
    }
}

const FONTS: [Font; 7] = [
    Font::LargeTitle,
    Font::Title,
    Font::Heading,
    Font::Body,
    Font::Callout,
    Font::Footnote,
    Font::Caption,
];

const LOOKS: [ButtonLook; 3] = [ButtonLook::Plain, ButtonLook::Filled, ButtonLook::Danger];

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
