use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;

use crate::bend::Bend;
use crate::color::{Color, Theme};
use crate::drawing::Drawing;
use crate::effect::{Blending, Effects};
use crate::geometry::{Insets, Point, Size};
use crate::icon::Icon;
use crate::motion::{Pose, Timing, Transition};
use crate::paint::Gradient;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Across,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    Regular,
    Semibold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hand {
    pub weight: Weight,
    pub is_slanted: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Font {
    LargeTitle,
    Title,
    Heading,
    #[default]
    Body,
    Callout,
    Footnote,
    Caption,
    Points(f32),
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
pub struct TouchUse(u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keyboard {
    #[default]
    Letters,
    Number,
    Digits,
    Phone,
    Email,
    Address,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Submit {
    #[default]
    Return,
    Done,
    Go,
    Next,
    Search,
    Send,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Capitals {
    #[default]
    Never,
    Words,
    Sentences,
    Always,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Snap {
    #[default]
    Free,
    Pages,
    Views,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stick {
    #[default]
    Moves,
    Stays,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub text: String,
    pub placeholder: String,
    pub secure: bool,
    pub multiline: bool,
    pub keyboard: Keyboard,
    pub submit: Submit,
    pub capitals: Capitals,
    pub plain: bool,
}

impl Field {
    pub const fn takes_words(&self) -> bool {
        matches!(self.keyboard, Keyboard::Letters) && !self.secure && !self.plain
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Column,
    Row,
    Stack,
    Text(String),
    Spacer,
    Scroll(Axis),
    Field(Field),
    Icon(Icon),
    Shape(Drawing),
    Grid(Columns),
    Picture(Shown),
    First(Option<Axis>),
    Frame(String),
    Offstage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limits {
    pub smallest: f32,
    pub largest: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub color: Color,
    pub width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    Stays,
    Flips,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub padding: Insets,
    pub margins: Insets,
    pub spills: Spills,
    pub span: u32,
    pub spot: Option<Point>,
    pub text_sizes: Option<(f32, f32)>,
    pub hit: Hit,
    pub gap: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub across: Limits,
    pub down: Limits,
    pub grow: Option<f32>,
    pub background: Option<Color>,
    pub border: Option<Border>,
    pub corner: f32,
    pub corners: Option<Box<[f32; 4]>>,
    pub follows: Option<f32>,
    pub opacity: Option<f32>,
    pub font: Option<Font>,
    pub weight: Option<Weight>,
    pub color: Option<Color>,
    pub align: Align,
    pub text_align: Option<Align>,
    pub line_limit: Option<u32>,
    pub key: Option<Key>,
    pub name: Option<u32>,
    pub shared: Option<u32>,
    pub swap: Option<Box<[Pose; 2]>>,
    pub near: Option<Box<[Pose; 2]>>,
    pub order: Option<u32>,
    pub layer: Layer,
    pub gradient: Option<Gradient>,
    pub shadow: Option<Shadow>,
    pub clip: bool,
    pub effects: Option<Box<Look>>,
    pub material: Option<Material>,
    pub hidden: bool,
    pub aspect: Option<Aspect>,
    pub fixed: (bool, bool),
    pub priority: f32,
    pub depth: f32,
    pub jump: Option<Jump>,
    pub focus: Option<bool>,
    pub meaning: Option<Box<Meaning>>,
    pub writing: Writing,
    pub snap: Snap,
    pub stick: Stick,
    pub turn: f32,
    pub is_mirrored: Option<bool>,
    pub facing: Facing,
    pub theme: Option<Theme>,
    pub tint: Option<Color>,
    pub shift: Point,
    pub zoom: f32,
    pub transition: Option<Transition>,
    pub animate: Option<Timing>,
    pub touch: TouchUse,
    pub disabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Columns {
    Count(u32),
    AtLeast(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Natural,
    Inside,
    Cover,
    Stretch,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub name: String,
    pub fit: Fit,
    pub density: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aspect {
    pub ratio: f32,
    pub covers: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jump {
    pub number: u32,
    pub to: JumpTo,
    pub glides: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JumpTo {
    Offset(f32),
    Child { name: u32, share: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub color: Color,
    pub blur: f32,
    pub shift: Point,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cut {
    #[default]
    End,
    Start,
    Middle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Letters {
    #[default]
    AsWritten,
    Upper,
    Lower,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Writing {
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub line_gap: Option<f32>,
    pub letter_gap: Option<f32>,
    pub cut: Option<Cut>,
    pub least_size: Option<f32>,
    pub letters: Option<Letters>,
    pub even_digits: Option<bool>,
    pub redacted: Option<bool>,
    pub selectable: Option<bool>,
    pub slanted: Option<bool>,
}

impl Writing {
    pub const PLAIN: Self = Self {
        underline: None,
        strike: None,
        line_gap: None,
        letter_gap: None,
        cut: None,
        least_size: None,
        letters: None,
        even_digits: None,
        redacted: None,
        selectable: None,
        slanted: None,
    };

    #[must_use]
    pub fn inside(self, outer: Self) -> Self {
        Self {
            underline: self.underline.or(outer.underline),
            strike: self.strike.or(outer.strike),
            line_gap: self.line_gap.or(outer.line_gap),
            letter_gap: self.letter_gap.or(outer.letter_gap),
            cut: self.cut.or(outer.cut),
            least_size: self.least_size.or(outer.least_size),
            letters: self.letters.or(outer.letters),
            even_digits: self.even_digits.or(outer.even_digits),
            redacted: self.redacted.or(outer.redacted),
            selectable: self.selectable.or(outer.selectable),
            slanted: self.slanted.or(outer.slanted),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Plain,
    Button,
    Toggle,
    Slider,
    Heading,
    Picture,
    Field,
    Link,
    Tab,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meaning {
    pub label: String,
    pub value: String,
    pub hint: String,
    pub language: String,
    pub group: String,
    pub role: Role,
    pub chosen: bool,
    pub hidden: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub effects: Effects,
    pub multiply: Option<Color>,
    pub blending: Blending,
    pub bend: Bend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Thin,
    Regular,
    Thick,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    #[default]
    Inside,
    Behind,
    Over,
    Mask,
    TopBar,
    BottomBar,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub reach: f32,
    pub is_round: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spills(pub u8);

impl Spills {
    pub fn only(self, extra: Insets) -> Insets {
        let pick = |bit: u8, amount: f32| if self.0 & bit == 0 { 0.0 } else { amount };
        Insets {
            top: pick(1, extra.top),
            bottom: pick(2, extra.bottom),
            leading: pick(4, extra.leading),
            trailing: pick(8, extra.trailing),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    pub offer: Size,
    pub size: Size,
}

#[derive(Clone, Debug)]
pub struct View {
    pub kind: Kind,
    pub style: Style,
    pub children: Vec<Self>,
    pub layers: Vec<Self>,
    measured: Cell<[Option<Measured>; 2]>,
}

impl View {
    pub const fn new(kind: Kind, children: Vec<Self>) -> Self {
        Self::styled(kind, Style::DEFAULT, children)
    }

    pub const fn styled(kind: Kind, style: Style, children: Vec<Self>) -> Self {
        Self {
            kind,
            style,
            children,
            layers: Vec::new(),
            measured: Cell::new([None; 2]),
        }
    }

    pub fn known_size(&self, offer: Size) -> Option<Size> {
        self.measured
            .get()
            .into_iter()
            .flatten()
            .find(|known| known.offer == offer)
            .map(|known| known.size)
    }

    pub fn remember_size(&self, offer: Size, size: Size) {
        let [latest, _] = self.measured.get();
        self.measured.set([Some(Measured { offer, size }), latest]);
    }

    pub fn parts(&self) -> impl Iterator<Item = &Self> {
        self.children.iter().chain(&self.layers)
    }

    pub fn parts_mut(&mut self) -> impl Iterator<Item = &mut Self> {
        self.children.iter_mut().chain(&mut self.layers)
    }

    pub fn can_move(&self) -> bool {
        self.style.animate.is_some()
            || self.style.transition.is_some()
            || self.parts().any(Self::can_move)
    }

    pub fn forget_sizes(&self) {
        self.measured.set([None; 2]);
        self.parts().for_each(Self::forget_sizes);
    }
}

impl Default for Style {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl Style {
    pub const DEFAULT: Self = Self {
        padding: Insets::all(0.0),
        margins: Insets::all(0.0),
        spills: Spills(0),
        span: 1,
        spot: None,
        text_sizes: None,
        hit: Hit {
            reach: 0.0,
            is_round: false,
        },
        gap: 0.0,
        width: None,
        height: None,
        across: Limits {
            smallest: 0.0,
            largest: None,
        },
        down: Limits {
            smallest: 0.0,
            largest: None,
        },
        grow: None,
        background: None,
        border: None,
        corner: 0.0,
        corners: None,
        follows: None,
        opacity: None,
        font: None,
        weight: None,
        color: None,
        align: Align::Center,
        text_align: None,
        line_limit: None,
        key: None,
        name: None,
        shared: None,
        swap: None,
        near: None,
        order: None,
        layer: Layer::Inside,
        gradient: None,
        shadow: None,
        clip: false,
        effects: None,
        material: None,
        hidden: false,
        aspect: None,
        fixed: (false, false),
        priority: 0.0,
        depth: 0.0,
        jump: None,
        focus: None,
        meaning: None,
        writing: Writing::PLAIN,
        snap: Snap::Free,
        stick: Stick::Moves,
        turn: 0.0,
        is_mirrored: None,
        facing: Facing::Stays,
        theme: None,
        tint: None,
        shift: Point { x: 0.0, y: 0.0 },
        zoom: 1.0,
        transition: None,
        animate: None,
        touch: TouchUse::NONE,
        disabled: false,
    };
}

impl TouchUse {
    pub const NONE: Self = Self(0);
    pub const TAPS: Self = Self(1);
    pub const PRESSES: Self = Self(2);
    pub const DRAGS: Self = Self(4);
    pub const BLOCKS: Self = Self(8);
    pub const REPORTS: Self = Self(16);

    pub const DIRECT: Self = Self(1 | 2 | 4 | 8);
    pub const HOLDS: Self = Self(32);
    pub const SLIDES_ACROSS: Self = Self(64);
    pub const SLIDES_DOWN: Self = Self(128);
    pub const PINCHES: Self = Self(256);
    pub const REFRESHES: Self = Self(512);
    pub const MEASURES: Self = Self(1024);
    pub const TRACKS: Self = Self(2048);
    pub const UNTOUCHED: Self = Self(4096);
    pub const ADJUSTS: Self = Self(8192);
    pub const STARTS_LAST: Self = Self(1 << 14);
    pub const STILL: Self = Self(1 << 15);
    pub const CLOSES_BOARD: Self = Self(1 << 16);
    pub const BARLESS: Self = Self(1 << 17);
    pub const LIFTS: Self = Self(1 << 18);
    pub const FIRST: Self = Self(1 << 19);
    pub const ALONG: Self = Self(1 << 20);
    pub const WATCHES: Self = Self(1 << 21);
    pub const LISTENS: Self = Self(1 << 22);
    pub const TAKES_RING: Self = Self(1 << 23);
    pub const SKIPS_RING: Self = Self(1 << 24);

    #[must_use]
    pub const fn only(self, wanted: Self) -> Self {
        Self(self.0 & wanted.0)
    }

    pub fn from_bits(bits: u32) -> Option<Self> {
        (bits < 1 << 25).then_some(Self(bits))
    }

    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn includes(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

impl Font {
    pub const fn points(self) -> f32 {
        match self {
            Self::LargeTitle => 34.0,
            Self::Title => 28.0,
            Self::Heading => 20.0,
            Self::Body => 17.0,
            Self::Callout => 16.0,
            Self::Footnote => 13.0,
            Self::Caption => 12.0,
            Self::Points(points) => points,
        }
    }

    pub const fn weight(self) -> Weight {
        match self {
            Self::LargeTitle | Self::Title | Self::Heading => Weight::Semibold,
            Self::Body | Self::Callout | Self::Footnote | Self::Caption | Self::Points(_) => {
                Weight::Regular
            }
        }
    }
}

impl Align {
    pub const fn across(self) -> f32 {
        match self {
            Self::Leading | Self::TopLeading | Self::BottomLeading => 0.0,
            Self::Center | Self::Top | Self::Bottom => 0.5,
            Self::Trailing | Self::TopTrailing | Self::BottomTrailing => 1.0,
        }
    }

    pub const fn down(self) -> f32 {
        match self {
            Self::Top | Self::TopLeading | Self::TopTrailing => 0.0,
            Self::Center | Self::Leading | Self::Trailing => 0.5,
            Self::Bottom | Self::BottomLeading | Self::BottomTrailing => 1.0,
        }
    }
}
