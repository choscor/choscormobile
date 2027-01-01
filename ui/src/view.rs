use alloc::string::String;
use alloc::vec::Vec;

use crate::color::Color;
use crate::geometry::Insets;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action(pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Font {
    LargeTitle,
    Title,
    Heading,
    #[default]
    Body,
    Callout,
    Footnote,
    Caption,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Center,
    Top,
    Bottom,
    Leading,
    Trailing,
    TopLeading,
    TopTrailing,
    BottomLeading,
    BottomTrailing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonLook {
    #[default]
    Plain,
    Filled,
    Danger,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Column,
    Row,
    Stack,
    Text(String),
    Button(String),
    Spacer,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Style {
    pub padding: Insets,
    pub gap: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub grow: Option<f32>,
    pub background: Option<Color>,
    pub corner: f32,
    pub font: Option<Font>,
    pub color: Option<Color>,
    pub align: Align,
    pub action: Option<Action>,
    pub disabled: bool,
    pub look: ButtonLook,
}

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub kind: Kind,
    pub style: Style,
    pub children: Vec<Self>,
}

impl View {
    #[must_use]
    pub fn new(kind: Kind, children: Vec<Self>) -> Self {
        Self {
            kind,
            style: Style::default(),
            children,
        }
    }
}

impl Align {
    #[must_use]
    pub const fn across(self) -> f32 {
        match self {
            Self::Leading | Self::TopLeading | Self::BottomLeading => 0.0,
            Self::Center | Self::Top | Self::Bottom => 0.5,
            Self::Trailing | Self::TopTrailing | Self::BottomTrailing => 1.0,
        }
    }

    #[must_use]
    pub const fn down(self) -> f32 {
        match self {
            Self::Top | Self::TopLeading | Self::TopTrailing => 0.0,
            Self::Center | Self::Leading | Self::Trailing => 0.5,
            Self::Bottom | Self::BottomLeading | Self::BottomTrailing => 1.0,
        }
    }
}
