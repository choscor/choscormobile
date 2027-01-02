use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use choscormobile_math as math;
use choscormobile_ui::Rgba;

use super::color::{Color, Palette};
use super::properties::Style;
use super::tokens::{Cursor, Token};
use super::values::{self, Amount, Extent, Kind, Length, Scale, Unit, angle, number};

pub struct Context<'s> {
    pub scale: Scale,
    pub palette: Palette,
    pub parent: &'s Style,
    pub initial: &'s Style,
}

pub trait Resolve {
    type Out: Clone + PartialEq;

    fn resolve(&self, context: &Context<'_>) -> Self::Out;

    fn said(_: &Self::Out) -> String {
        String::new()
    }
}

macro_rules! plain {
    ($($name:ty)*) => {
        $(impl Resolve for $name {
            type Out = Self;

            fn resolve(&self, _: &Context<'_>) -> Self {
                self.clone()
            }
        })*
    };
}

macro_rules! spoken {
    ($($name:ty)*) => {
        $(impl Resolve for $name {
            type Out = Self;

            fn resolve(&self, _: &Context<'_>) -> Self {
                self.clone()
            }

            fn said(out: &Self) -> String {
                format!("{out}")
            }
        })*
    };
}

macro_rules! keywords {
    ($($name:ident { $($variant:ident $text:literal $(| $other:literal)*),* $(,)? })*) => {
        $(
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub enum $name { $($variant),* }

            impl $name {
                pub fn read(cursor: &mut Cursor<'_>) -> Option<Self> {
                    cursor.attempt(|cursor| {
                        let word = cursor.word()?.to_ascii_lowercase();
                        Some(match word.as_str() {
                            $($text $(| $other)* => Self::$variant,)*
                            _ => return None,
                        })
                    })
                }

                #[must_use]
                pub const fn name(self) -> &'static str {
                    match self {
                        $(Self::$variant => $text,)*
                    }
                }
            }

            impl Resolve for $name {
                type Out = Self;

                fn resolve(&self, _: &Context<'_>) -> Self {
                    *self
                }

                fn said(out: &Self) -> String {
                    out.name().into()
                }
            }
        )*
    };
}

keywords! {
    Position { Static "static", Relative "relative", Absolute "absolute", Fixed "fixed", Sticky "sticky" | "-webkit-sticky" }
    Float { None "none", Left "left" | "inline-start", Right "right" | "inline-end" }
    Clear { None "none", Left "left" | "inline-start", Right "right" | "inline-end", Both "both" }
    BoxSizing { Content "content-box", Border "border-box" }
    LineStyle {
        None "none", Hidden "hidden", Solid "solid", Dashed "dashed", Dotted "dotted", Double "double",
        Groove "groove", Ridge "ridge", Inset "inset", Outset "outset",
    }
    Overflow { Visible "visible", Hidden "hidden", Clip "clip", Scroll "scroll", Auto "auto" | "overlay" }
    FlexDirection { Row "row", RowReverse "row-reverse", Column "column", ColumnReverse "column-reverse" }
    FlexWrap { None "nowrap", Wrap "wrap", Reverse "wrap-reverse" }
    ObjectFit { Fill "fill", Contain "contain", Cover "cover", None "none", ScaleDown "scale-down" }
    TableLayout { Auto "auto", Fixed "fixed" }
    Bidi {
        Normal "normal", Embed "embed", Isolate "isolate" | "-webkit-isolate", Override "bidi-override",
        IsolateOverride "isolate-override", Plain "plaintext" | "-webkit-plaintext",
    }
    Direction { LeftToRight "ltr", RightToLeft "rtl" }
    Visibility { Visible "visible", Hidden "hidden", Collapse "collapse" }
    TextAlign {
        Start "start", End "end", Left "left" | "-webkit-left", Right "right" | "-webkit-right",
        Center "center", WebkitCenter "-webkit-center", Justify "justify", Parent "match-parent",
    }
    TextCase { None "none", Upper "uppercase", Lower "lowercase", Capital "capitalize", Full "full-width" }
    SpaceCollapse {
        Collapse "collapse", Preserve "preserve", PreserveBreaks "preserve-breaks",
        PreserveSpaces "preserve-spaces", BreakSpaces "break-spaces",
    }
    WrapMode { Wrap "wrap", None "nowrap" }
    WrapStyle { Auto "auto", Balance "balance", Stable "stable", Pretty "pretty" }
    WordBreak { Normal "normal" | "auto-phrase", All "break-all", Keep "keep-all", Word "break-word" }
    OverflowWrap { Normal "normal", Word "break-word", Anywhere "anywhere" }
    Hyphens { Manual "manual", None "none", Auto "auto" }
    FontStyle { Normal "normal", Italic "italic", Oblique "oblique" }
    Capitals { Normal "normal", Small "small-caps", AllSmall "all-small-caps" }
    ListPlace { Outside "outside", Inside "inside" }
    PointerEvents {
        Auto "auto", None "none", All "all", Painted "painted", VisiblePainted "visiblepainted",
        VisibleFill "visiblefill", VisibleStroke "visiblestroke", Visible "visible", Fill "fill",
        Stroke "stroke", BoundingBox "bounding-box",
    }
    UserSelect { Auto "auto", Text "text", None "none", Contain "contain", All "all" }
    BorderCollapse { Separate "separate", Collapse "collapse" }
    CaptionSide { Top "top", Bottom "bottom" }
    EmptyCells { Show "show", Hide "hide" }
    ImageRendering {
        Auto "auto", Smooth "smooth" | "optimizequality", Pixelated "pixelated",
        Crisp "crisp-edges" | "-webkit-optimize-contrast" | "optimizespeed",
    }
    BoxPart {
        Border "border-box", Padding "padding-box", Content "content-box", Text "text",
        BorderArea "border-area",
    }
    Repeating { Repeat "repeat", None "no-repeat", Space "space", Round "round" }
    Attachment { Scroll "scroll", Fixed "fixed", Local "local" }
    Blend {
        Normal "normal", Multiply "multiply", Screen "screen", Overlay "overlay", Darken "darken",
        Lighten "lighten", ColorDodge "color-dodge", ColorBurn "color-burn", HardLight "hard-light",
        SoftLight "soft-light", Difference "difference", Exclusion "exclusion", Hue "hue",
        Saturation "saturation", Color "color", Luminosity "luminosity",
        PlusLighter "plus-lighter", PlusDarker "plus-darker",
    }
    Isolation { Auto "auto", Isolate "isolate" }
    TextOverflow { Clip "clip", Ellipsis "ellipsis" }
    DecorationStyle { Solid "solid", Double "double", Dotted "dotted", Dashed "dashed", Wavy "wavy" }
    BoxOrient { Across "horizontal" | "inline-axis", Down "vertical" | "block-axis" }
    Appearance {
        Auto "auto" | "button" | "textfield" | "checkbox" | "radio" | "menulist" | "listbox"
            | "searchfield" | "textarea" | "menulist-button" | "meter" | "progress-bar",
        None "none",
    }
    Overscroll { Auto "auto", Contain "contain", None "none" }
    ScrollBehavior { Auto "auto", Smooth "smooth" }
    ScrollbarWidth { Auto "auto", Thin "thin", None "none" }
    FillRule { NonZero "nonzero", EvenOdd "evenodd" }
    LineCap { Butt "butt", Round "round", Square "square" }
    LineJoin { Miter "miter" | "miter-clip" | "arcs", Round "round", Bevel "bevel" }
    TextAnchor { Start "start", Middle "middle", End "end" }
    PlayState { Running "running", Paused "paused" }
    FillMode { None "none", Forwards "forwards", Backwards "backwards", Both "both" }
    PlayDirection {
        Normal "normal", Reverse "reverse", Alternate "alternate",
        AlternateReverse "alternate-reverse",
    }
    ContainerKind { Normal "normal", Size "size", Inline "inline-size" }
    ContentVisibility { Visible "visible", Auto "auto", Hidden "hidden" }
    Resizing { None "none", Both "both", Across "horizontal" | "inline", Down "vertical" | "block" }
    Backface { Visible "visible", Hidden "hidden" }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Display {
    None,
    Contents,
    Block,
    Inline,
    InlineBlock,
    FlowRoot,
    ListItem,
    Flex,
    InlineFlex,
    OldFlex,
    InlineOldFlex,
    Grid,
    InlineGrid,
    Table,
    InlineTable,
    RowGroup,
    HeaderGroup,
    FooterGroup,
    Row,
    Cell,
    Column,
    ColumnGroup,
    Caption,
}

impl Display {
    pub fn read(cursor: &mut Cursor<'_>) -> Option<Self> {
        let mut words: Vec<String> = Vec::new();
        while let Some(word) = cursor.word() {
            words.push(word.to_ascii_lowercase());
        }
        let is_inline = words.iter().any(|word| word == "inline");
        if words.len() > 1 {
            let count = words.len();
            words.retain(|word| !matches!(word.as_str(), "block" | "inline" | "flow"));
            if words.len() > 1 || count > 3 {
                let is_list = words.iter().any(|word| word == "list-item");
                return is_list.then_some(Self::ListItem);
            }
        }
        let name = words.pop();
        let (block, inline) = match name.as_deref() {
            None if is_inline => return Some(Self::Inline),
            None => return Some(Self::Block),
            Some("none") => (Self::None, Self::None),
            Some("contents") => (Self::Contents, Self::Contents),
            Some("block" | "flow") => (Self::Block, Self::Inline),
            Some("inline" | "ruby" | "ruby-base" | "ruby-text" | "math") => {
                (Self::Inline, Self::Inline)
            }
            Some("inline-block") => (Self::InlineBlock, Self::InlineBlock),
            Some("flow-root") => (Self::FlowRoot, Self::InlineBlock),
            Some("list-item") => (Self::ListItem, Self::ListItem),
            Some("flex" | "-webkit-flex" | "-ms-flexbox") => (Self::Flex, Self::InlineFlex),
            Some("inline-flex" | "-webkit-inline-flex" | "-ms-inline-flexbox") => {
                (Self::InlineFlex, Self::InlineFlex)
            }
            Some("-webkit-box") => (Self::OldFlex, Self::OldFlex),
            Some("-webkit-inline-box") => (Self::InlineOldFlex, Self::InlineOldFlex),
            Some("grid") => (Self::Grid, Self::InlineGrid),
            Some("inline-grid") => (Self::InlineGrid, Self::InlineGrid),
            Some("table") => (Self::Table, Self::InlineTable),
            Some("inline-table") => (Self::InlineTable, Self::InlineTable),
            Some("table-row-group") => (Self::RowGroup, Self::RowGroup),
            Some("table-header-group") => (Self::HeaderGroup, Self::HeaderGroup),
            Some("table-footer-group") => (Self::FooterGroup, Self::FooterGroup),
            Some("table-row") => (Self::Row, Self::Row),
            Some("table-cell") => (Self::Cell, Self::Cell),
            Some("table-column") => (Self::Column, Self::Column),
            Some("table-column-group") => (Self::ColumnGroup, Self::ColumnGroup),
            Some("table-caption") => (Self::Caption, Self::Caption),
            _ => return None,
        };
        Some(if is_inline { inline } else { block })
    }

    #[must_use]
    pub const fn blockified(self) -> Self {
        match self {
            Self::Inline
            | Self::InlineBlock
            | Self::RowGroup
            | Self::HeaderGroup
            | Self::FooterGroup
            | Self::Row
            | Self::Cell
            | Self::Column
            | Self::ColumnGroup
            | Self::Caption => Self::Block,
            Self::InlineFlex => Self::Flex,
            Self::InlineOldFlex => Self::OldFlex,
            Self::InlineGrid => Self::Grid,
            Self::InlineTable => Self::Table,
            other => other,
        }
    }

    #[must_use]
    pub const fn is_inline_level(self) -> bool {
        matches!(
            self,
            Self::Inline
                | Self::InlineBlock
                | Self::InlineFlex
                | Self::InlineOldFlex
                | Self::InlineGrid
                | Self::InlineTable
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Normal,
    Auto,
    Start,
    End,
    Center,
    Stretch,
    Baseline,
    LastBaseline,
    Left,
    Right,
    FlexStart,
    FlexEnd,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

impl Align {
    pub fn read(cursor: &mut Cursor<'_>) -> Option<Self> {
        cursor.attempt(|cursor| {
            for ignored in ["safe", "unsafe", "first"] {
                cursor.eat_word(ignored);
            }
            if cursor.eat_word("legacy") {
                return Some(Self::read(cursor).unwrap_or(Self::Normal));
            }
            let is_last = cursor.eat_word("last");
            let word = cursor.word()?.to_ascii_lowercase();
            Some(match word.as_str() {
                "normal" => Self::Normal,
                "auto" => Self::Auto,
                "start" | "self-start" => Self::Start,
                "end" | "self-end" => Self::End,
                "center" | "anchor-center" | "middle" => Self::Center,
                "stretch" => Self::Stretch,
                "baseline" if is_last => Self::LastBaseline,
                "baseline" => Self::Baseline,
                "left" => Self::Left,
                "right" => Self::Right,
                "flex-start" => Self::FlexStart,
                "flex-end" => Self::FlexEnd,
                "space-between" | "justify" => Self::SpaceBetween,
                "space-around" | "distribute" => Self::SpaceAround,
                "space-evenly" => Self::SpaceEvenly,
                _ => return None,
            })
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum VerticalAlign<L> {
    Baseline,
    Top,
    Middle,
    Bottom,
    TextTop,
    TextBottom,
    Sub,
    Super,
    Raise(L),
}

#[derive(Clone, Debug, PartialEq)]
pub enum FontSize {
    Amount(Amount),
    Larger,
    Smaller,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FontWeight {
    Number(f32),
    Bolder,
    Lighter,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LineHeight<L> {
    Normal,
    Times(f32),
    Length(L),
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineWidth(pub Amount);

#[derive(Clone, Debug, PartialEq)]
pub struct Distance(pub Amount);

#[derive(Clone, Debug, PartialEq)]
pub struct Stop<C, L> {
    pub color: Option<C>,
    pub place: Option<L>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    ClosestSide,
    FarthestSide,
    ClosestCorner,
    FarthestCorner,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GradientShape<L> {
    Line(f32),
    ToCorner(i8, i8),
    Circle(Option<L>, Reach, (L, L)),
    Ellipse(Option<(L, L)>, Reach, (L, L)),
    Cone(f32, (L, L)),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gradient<C, L> {
    pub shape: GradientShape<L>,
    pub stops: Box<[Stop<C, L>]>,
    pub repeats: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Image<C, L> {
    None,
    Address(Rc<str>),
    Gradient(Rc<Gradient<C, L>>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ImageSize<L> {
    Cover,
    Contain,
    Fixed(Option<L>, Option<L>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shadow<C, L> {
    pub color: C,
    pub offset: (L, L),
    pub blur: L,
    pub spread: L,
    pub is_inset: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Transform<L> {
    Move(L, L),
    Scale(f32, f32),
    Turn(f32),
    Skew(f32, f32),
    Matrix([f32; 6]),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Filter<C, L> {
    Blur(L),
    Brightness(f32),
    Contrast(f32),
    Grayscale(f32),
    Saturate(f32),
    Invert(f32),
    Sepia(f32),
    Opacity(f32),
    HueRotate(f32),
    DropShadow(Shadow<C, L>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClipPath<L> {
    None,
    Inset([L; 4], [L; 4]),
    Circle(Option<L>, Reach, (L, L)),
    Ellipse(Option<(L, L)>, (L, L)),
    Polygon(FillRule, Rc<[(L, L)]>),
    Path(FillRule, Rc<str>),
    Address(Rc<str>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Breadth<L> {
    Auto,
    MinContent,
    MaxContent,
    Length(L),
    Part(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track<L> {
    pub least: Breadth<L>,
    pub most: Breadth<L>,
    pub fit: Option<L>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Times(u16),
    Fill,
    Fit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TrackEntry<L> {
    Names(Rc<[Rc<str>]>),
    Track(Track<L>),
    Repeat(Repeat, Rc<[Self]>),
    Subgrid,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct GridLine {
    pub is_span: bool,
    pub number: i32,
    pub name: Option<Rc<str>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridFlow {
    pub by_column: bool,
    pub is_dense: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Counting {
    None,
    Disc,
    Circle,
    Square,
    Open,
    Closed,
    Decimal,
    DecimalZero,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
    LowerGreek,
    Text(Rc<str>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ContentPart {
    Text(Rc<str>),
    Attribute(Rc<str>, Rc<str>),
    Counter(Rc<str>, Option<Rc<str>>, Counting),
    Image(Rc<str>),
    OpenQuote,
    CloseQuote,
    NoQuote(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Contents {
    Normal,
    None,
    Parts(Rc<[ContentPart]>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Decoration {
    pub under: bool,
    pub over: bool,
    pub through: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Easing {
    Curve([f32; 4]),
    Steps(u16, bool, bool),
    Points(Rc<[(f32, f32)]>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Schemes {
    pub light: bool,
    pub dark: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[expect(clippy::struct_excessive_bools)]
pub struct Contain {
    pub layout: bool,
    pub paint: bool,
    pub size: bool,
    pub inline_size: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ratio {
    pub is_auto: bool,
    pub value: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paint<C> {
    None,
    Color(C),
    Address(Rc<str>, Option<C>),
    Context,
}

pub type Names = Rc<[Rc<str>]>;
pub type Counters = Rc<[(Rc<str>, i32)]>;
pub type Areas = Rc<[Names]>;

plain! {
    u16 bool Counting Contents Easing Schemes Contain Ratio
    GridLine GridFlow String
}

spoken! { f32 i32 Display Align Decoration Rc<str> }

impl Resolve for (Rc<str>, i32) {
    type Out = Self;

    fn resolve(&self, _: &Context<'_>) -> Self {
        self.clone()
    }
}

impl<T: Resolve> Resolve for Option<T> {
    type Out = Option<T::Out>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        self.as_ref().map(|value| value.resolve(context))
    }

    fn said(out: &Self::Out) -> String {
        out.as_ref().map_or_else(String::new, T::said)
    }
}

impl<T: Resolve> Resolve for (T, T) {
    type Out = (T::Out, T::Out);

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        (self.0.resolve(context), self.1.resolve(context))
    }

    fn said((one, two): &Self::Out) -> String {
        let (one, two) = (T::said(one), T::said(two));
        if one == two {
            return one;
        }
        format!("{one} {two}")
    }
}

impl<T: Resolve> Resolve for Rc<[T]> {
    type Out = Rc<[T::Out]>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        self.iter().map(|value| value.resolve(context)).collect()
    }

    fn said(out: &Self::Out) -> String {
        let all: Vec<String> = out.iter().map(T::said).collect();
        all.join(", ")
    }
}

impl Resolve for Color {
    type Out = Rgba;

    fn resolve(&self, context: &Context<'_>) -> Rgba {
        self.resolve(&context.palette)
    }

    fn said(out: &Rgba) -> String {
        let Rgba {
            red,
            green,
            blue,
            alpha,
        } = *out;
        if alpha == u8::MAX {
            return format!("rgb({red}, {green}, {blue})");
        }
        let percent = (u32::from(alpha) * 100 + 127) / 255;
        let share = if (percent * 255 + 50) / 100 == u32::from(alpha) {
            f64::from(percent) / 100.0
        } else {
            f64::from((u32::from(alpha) * 1000 + 127) / 255) / 1000.0
        };
        format!("rgba({red}, {green}, {blue}, {share})")
    }
}

impl Resolve for Amount {
    type Out = Length;

    fn resolve(&self, context: &Context<'_>) -> Length {
        self.resolve(&context.scale)
    }

    fn said(out: &Length) -> String {
        match out {
            Length::Line(px, 0.0) => format!("{px}px"),
            Length::Line(0.0, percent) => format!("{percent}%"),
            Length::Line(px, percent) if *px < 0.0 => format!("calc({percent}% - {}px)", -px),
            Length::Line(px, percent) => format!("calc({percent}% + {px}px)"),
            Length::Math(_) => format!("{}px", out.at(0.0)),
        }
    }
}

impl Resolve for Extent<Amount> {
    type Out = Extent<Length>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        self.map(|length| length.resolve(&context.scale))
    }

    fn said(out: &Self::Out) -> String {
        match out {
            Extent::Auto => "auto".into(),
            Extent::None => "none".into(),
            Extent::Length(length) => Amount::said(length),
            Extent::MinContent => "min-content".into(),
            Extent::MaxContent => "max-content".into(),
            Extent::FitContent(_) => "fit-content".into(),
            Extent::Stretch => "stretch".into(),
        }
    }
}

impl Resolve for Distance {
    type Out = f32;

    fn resolve(&self, context: &Context<'_>) -> f32 {
        self.0.at(&context.scale, context.scale.font)
    }

    fn said(out: &f32) -> String {
        format!("{out}px")
    }
}

impl Resolve for LineWidth {
    type Out = f32;

    fn resolve(&self, context: &Context<'_>) -> f32 {
        let width = self.0.px(&context.scale).max(0.0);
        if width > 0.0 && width < 1.0 {
            1.0
        } else {
            width
        }
    }

    fn said(out: &f32) -> String {
        format!("{out}px")
    }
}

impl Resolve for FontSize {
    type Out = f32;

    fn resolve(&self, context: &Context<'_>) -> f32 {
        let parent = context.parent.text.font_size;
        let scale = Scale {
            font: parent,
            ..context.scale
        };
        match self {
            Self::Amount(amount) => amount.at(&scale, parent).max(0.0),
            Self::Larger => parent * 1.2,
            Self::Smaller => parent / 1.2,
        }
    }

    fn said(out: &f32) -> String {
        format!("{out}px")
    }
}

impl Resolve for FontWeight {
    type Out = f32;

    fn resolve(&self, context: &Context<'_>) -> f32 {
        let parent = context.parent.text.font_weight;
        match self {
            Self::Number(weight) => *weight,
            Self::Bolder if parent < 350.0 => 400.0,
            Self::Bolder if parent < 550.0 => 700.0,
            Self::Bolder => parent.max(900.0),
            Self::Lighter if parent < 550.0 => parent.min(100.0),
            Self::Lighter if parent < 750.0 => 400.0,
            Self::Lighter => 700.0,
        }
    }

    fn said(out: &f32) -> String {
        format!("{out}")
    }
}

impl Resolve for LineHeight<Amount> {
    type Out = LineHeight<f32>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        match self {
            Self::Normal => LineHeight::Normal,
            Self::Times(times) => LineHeight::Times(*times),
            Self::Length(amount) => {
                LineHeight::Length(amount.at(&context.scale, context.scale.font).max(0.0))
            }
        }
    }

    fn said(out: &Self::Out) -> String {
        match out {
            LineHeight::Normal => "normal".into(),
            LineHeight::Times(times) => format!("{times}"),
            LineHeight::Length(length) => format!("{length}px"),
        }
    }
}

impl Resolve for VerticalAlign<Amount> {
    type Out = VerticalAlign<Length>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        match self {
            Self::Baseline => VerticalAlign::Baseline,
            Self::Top => VerticalAlign::Top,
            Self::Middle => VerticalAlign::Middle,
            Self::Bottom => VerticalAlign::Bottom,
            Self::TextTop => VerticalAlign::TextTop,
            Self::TextBottom => VerticalAlign::TextBottom,
            Self::Sub => VerticalAlign::Sub,
            Self::Super => VerticalAlign::Super,
            Self::Raise(amount) => VerticalAlign::Raise(amount.resolve(&context.scale)),
        }
    }

    fn said(out: &Self::Out) -> String {
        match out {
            VerticalAlign::Baseline => "baseline".into(),
            VerticalAlign::Top => "top".into(),
            VerticalAlign::Middle => "middle".into(),
            VerticalAlign::Bottom => "bottom".into(),
            VerticalAlign::TextTop => "text-top".into(),
            VerticalAlign::TextBottom => "text-bottom".into(),
            VerticalAlign::Sub => "sub".into(),
            VerticalAlign::Super => "super".into(),
            VerticalAlign::Raise(length) => Amount::said(length),
        }
    }
}

impl<L: Resolve> Resolve for GradientShape<L> {
    type Out = GradientShape<L::Out>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        match self {
            Self::Line(angle) => GradientShape::Line(*angle),
            Self::ToCorner(across, down) => GradientShape::ToCorner(*across, *down),
            Self::Circle(radius, reach, place) => {
                GradientShape::Circle(radius.resolve(context), *reach, place.resolve(context))
            }
            Self::Ellipse(radii, reach, place) => {
                GradientShape::Ellipse(radii.resolve(context), *reach, place.resolve(context))
            }
            Self::Cone(angle, place) => GradientShape::Cone(*angle, place.resolve(context)),
        }
    }
}

impl<C: Resolve, L: Resolve> Resolve for Image<C, L> {
    type Out = Image<C::Out, L::Out>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        match self {
            Self::None => Image::None,
            Self::Address(address) => Image::Address(Rc::clone(address)),
            Self::Gradient(gradient) => Image::Gradient(Rc::new(Gradient {
                shape: gradient.shape.resolve(context),
                stops: gradient
                    .stops
                    .iter()
                    .map(|stop| Stop {
                        color: stop.color.resolve(context),
                        place: stop.place.resolve(context),
                    })
                    .collect(),
                repeats: gradient.repeats,
            })),
        }
    }

    fn said(out: &Self::Out) -> String {
        match out {
            Image::None => "none".into(),
            Image::Address(address) => format!("url(\"{address}\")"),
            Image::Gradient(_) => "linear-gradient()".into(),
        }
    }
}

impl<L: Resolve> Resolve for ImageSize<L> {
    type Out = ImageSize<L::Out>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        match self {
            Self::Cover => ImageSize::Cover,
            Self::Contain => ImageSize::Contain,
            Self::Fixed(width, height) => {
                ImageSize::Fixed(width.resolve(context), height.resolve(context))
            }
        }
    }
}

impl Resolve for Shadow<Color, Amount> {
    type Out = Shadow<Rgba, f32>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        let px = |amount: &Amount| amount.px(&context.scale);
        Shadow {
            color: self.color.resolve(&context.palette),
            offset: (px(&self.offset.0), px(&self.offset.1)),
            blur: px(&self.blur).max(0.0),
            spread: px(&self.spread),
            is_inset: self.is_inset,
        }
    }

    fn said(out: &Self::Out) -> String {
        let Shadow {
            color,
            offset: (x, y),
            blur,
            spread,
            is_inset,
        } = out;
        let inset = if *is_inset { " inset" } else { "" };
        format!(
            "{} {x}px {y}px {blur}px {spread}px{inset}",
            Color::said(color)
        )
    }
}

impl<L: Resolve> Resolve for Transform<L> {
    type Out = Transform<L::Out>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        match self {
            Self::Move(x, y) => Transform::Move(x.resolve(context), y.resolve(context)),
            Self::Scale(x, y) => Transform::Scale(*x, *y),
            Self::Turn(angle) => Transform::Turn(*angle),
            Self::Skew(x, y) => Transform::Skew(*x, *y),
            Self::Matrix(matrix) => Transform::Matrix(*matrix),
        }
    }
}

impl Resolve for Filter<Color, Amount> {
    type Out = Filter<Rgba, f32>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        match self {
            Self::Blur(amount) => Filter::Blur(amount.px(&context.scale)),
            Self::Brightness(value) => Filter::Brightness(*value),
            Self::Contrast(value) => Filter::Contrast(*value),
            Self::Grayscale(value) => Filter::Grayscale(*value),
            Self::Saturate(value) => Filter::Saturate(*value),
            Self::Invert(value) => Filter::Invert(*value),
            Self::Sepia(value) => Filter::Sepia(*value),
            Self::Opacity(value) => Filter::Opacity(*value),
            Self::HueRotate(value) => Filter::HueRotate(*value),
            Self::DropShadow(shadow) => Filter::DropShadow(shadow.resolve(context)),
        }
    }
}

impl<L: Resolve> Resolve for ClipPath<L> {
    type Out = ClipPath<L::Out>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        match self {
            Self::None => ClipPath::None,
            Self::Inset(sides, corners) => ClipPath::Inset(
                sides.each_ref().map(|side| side.resolve(context)),
                corners.each_ref().map(|corner| corner.resolve(context)),
            ),
            Self::Circle(radius, reach, place) => {
                ClipPath::Circle(radius.resolve(context), *reach, place.resolve(context))
            }
            Self::Ellipse(radii, place) => {
                ClipPath::Ellipse(radii.resolve(context), place.resolve(context))
            }
            Self::Polygon(rule, points) => ClipPath::Polygon(*rule, points.resolve(context)),
            Self::Path(rule, path) => ClipPath::Path(*rule, Rc::clone(path)),
            Self::Address(address) => ClipPath::Address(Rc::clone(address)),
        }
    }
}

impl<L: Resolve> Resolve for Breadth<L> {
    type Out = Breadth<L::Out>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        match self {
            Self::Auto => Breadth::Auto,
            Self::MinContent => Breadth::MinContent,
            Self::MaxContent => Breadth::MaxContent,
            Self::Length(length) => Breadth::Length(length.resolve(context)),
            Self::Part(part) => Breadth::Part(*part),
        }
    }
}

impl<L: Resolve> Resolve for Track<L> {
    type Out = Track<L::Out>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        Track {
            least: self.least.resolve(context),
            most: self.most.resolve(context),
            fit: self.fit.resolve(context),
        }
    }
}

impl<L: Resolve> Resolve for TrackEntry<L> {
    type Out = TrackEntry<L::Out>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        match self {
            Self::Names(names) => TrackEntry::Names(Rc::clone(names)),
            Self::Track(track) => TrackEntry::Track(track.resolve(context)),
            Self::Repeat(repeat, entries) => TrackEntry::Repeat(*repeat, entries.resolve(context)),
            Self::Subgrid => TrackEntry::Subgrid,
        }
    }
}

impl<C: Resolve> Resolve for Paint<C> {
    type Out = Paint<C::Out>;

    fn resolve(&self, context: &Context<'_>) -> Self::Out {
        match self {
            Self::None => Paint::None,
            Self::Color(color) => Paint::Color(color.resolve(context)),
            Self::Address(address, other) => {
                let other = other.as_ref().map(|color| color.resolve(context));
                Paint::Address(Rc::clone(address), other)
            }
            Self::Context => Paint::Context,
        }
    }
}

pub fn list<T>(
    read: fn(&mut Cursor<'_>) -> Option<T>,
) -> impl Fn(&mut Cursor<'_>) -> Option<Rc<[T]>> {
    move |cursor| {
        let mut items = Vec::new();
        loop {
            items.push(read(cursor)?);
            if !cursor.eat(',') {
                return Some(items.into());
            }
        }
    }
}

pub fn several<T>(
    read: fn(&mut Cursor<'_>) -> Option<T>,
) -> impl Fn(&mut Cursor<'_>) -> Option<Rc<[T]>> {
    move |cursor| {
        if cursor.eat_word("none") {
            return Some(Rc::from([]));
        }
        let mut items = Vec::new();
        while !cursor.is_finished() {
            items.push(read(cursor)?);
        }
        (!items.is_empty()).then(|| items.into())
    }
}

pub fn several_or_none<T>(
    read: fn(&mut Cursor<'_>) -> Option<T>,
) -> impl Fn(&mut Cursor<'_>) -> Option<Rc<[T]>> {
    move |cursor| {
        if cursor.eat_word("none") {
            return Some(Rc::from([]));
        }
        list(read)(cursor)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word(pub &'static str);

impl Resolve for Word {
    type Out = Self;

    fn resolve(&self, _: &Context<'_>) -> Self {
        *self
    }

    fn said(out: &Self) -> String {
        out.0.into()
    }
}

pub fn word_of(words: &'static [&'static str]) -> impl Fn(&mut Cursor<'_>) -> Option<Word> {
    move |cursor| {
        let found = words.iter().find(|word| cursor.eat_word(word));
        found.map(|word| Word(word))
    }
}

const POINTERS: &[&str] = &[
    "auto",
    "default",
    "none",
    "context-menu",
    "help",
    "pointer",
    "progress",
    "wait",
    "cell",
    "crosshair",
    "text",
    "vertical-text",
    "alias",
    "copy",
    "move",
    "no-drop",
    "not-allowed",
    "grab",
    "grabbing",
    "e-resize",
    "n-resize",
    "ne-resize",
    "nw-resize",
    "s-resize",
    "se-resize",
    "sw-resize",
    "w-resize",
    "ew-resize",
    "ns-resize",
    "nesw-resize",
    "nwse-resize",
    "col-resize",
    "row-resize",
    "all-scroll",
    "zoom-in",
    "zoom-out",
    "-webkit-grab",
    "-webkit-grabbing",
    "-webkit-zoom-in",
    "-webkit-zoom-out",
];

pub fn pointer(cursor: &mut Cursor<'_>) -> Option<Word> {
    while image(cursor).is_some() {
        while number(cursor).is_some() {}
        cursor.eat(',').then_some(())?;
    }
    word_of(POINTERS)(cursor)
}

pub fn size_adjust(cursor: &mut Cursor<'_>) -> Option<Word> {
    let word = word_of(&["auto", "none"])(cursor);
    word.or_else(|| {
        let share = cursor.attempt(|cursor| match cursor.solid() {
            Some(Token::Percent(share)) => Some(share),
            _ => None,
        })?;
        (share >= 0.0).then_some(Word("100%"))
    })
}

pub fn scrollbar_gutter(cursor: &mut Cursor<'_>) -> Option<Word> {
    if cursor.eat_word("auto") {
        return Some(Word("auto"));
    }
    let is_both = cursor.eat_word("both-edges");
    cursor.eat_word("stable").then_some(())?;
    Some(Word(if is_both || cursor.eat_word("both-edges") {
        "stable both-edges"
    } else {
        "stable"
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panning {
    pub across: bool,
    pub down: bool,
}

impl Panning {
    pub const ALL: Self = Self {
        across: true,
        down: true,
    };

    pub fn read(cursor: &mut Cursor<'_>) -> Option<Self> {
        if cursor.eat_word("auto") || cursor.eat_word("manipulation") {
            return Some(Self::ALL);
        }
        let mut found = Self {
            across: false,
            down: false,
        };
        if cursor.eat_word("none") {
            return Some(found);
        }
        let mut count = 0;
        loop {
            let has = |cursor: &mut Cursor<'_>, words: [&str; 3]| {
                words.iter().any(|word| cursor.eat_word(word))
            };
            if !found.across && has(cursor, ["pan-x", "pan-left", "pan-right"]) {
                found.across = true;
            } else if !found.down && has(cursor, ["pan-y", "pan-up", "pan-down"]) {
                found.down = true;
            } else if !cursor.eat_word("pinch-zoom") {
                break;
            }
            count += 1;
        }
        (1..=3).contains(&count).then_some(found)
    }

    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self {
            across: self.across && other.across,
            down: self.down && other.down,
        }
    }
}

impl Resolve for Panning {
    type Out = Self;

    fn resolve(&self, _: &Context<'_>) -> Self {
        *self
    }

    fn said(out: &Self) -> String {
        let word = match (out.across, out.down) {
            (true, true) => "auto",
            (true, false) => "pan-x",
            (false, true) => "pan-y",
            (false, false) => "none",
        };
        word.into()
    }
}

pub fn or_word<T>(
    word: &'static str,
    read: fn(&mut Cursor<'_>) -> Option<T>,
) -> impl Fn(&mut Cursor<'_>) -> Option<Option<T>> {
    move |cursor| {
        if cursor.eat_word(word) {
            return Some(None);
        }
        read(cursor).map(Some)
    }
}

pub fn not_negative(cursor: &mut Cursor<'_>) -> Option<Amount> {
    Amount::length_or_share(cursor)?.not_negative()
}

pub fn distance(cursor: &mut Cursor<'_>) -> Option<Distance> {
    if cursor.eat_word("normal") {
        return Some(Distance(Amount::ZERO));
    }
    Amount::length_or_share(cursor).map(Distance)
}

pub fn gap(cursor: &mut Cursor<'_>) -> Option<Amount> {
    if cursor.eat_word("normal") {
        return Some(Amount::ZERO);
    }
    not_negative(cursor)
}

pub fn line_width(cursor: &mut Cursor<'_>) -> Option<LineWidth> {
    for (word, width) in [("thin", 1.0), ("medium", 3.0), ("thick", 5.0)] {
        if cursor.eat_word(word) {
            return Some(LineWidth(Amount::Plain(width, Unit::Px)));
        }
    }
    Amount::length(cursor)?.not_negative().map(LineWidth)
}

pub fn radius(cursor: &mut Cursor<'_>) -> Option<(Amount, Amount)> {
    let first = not_negative(cursor)?;
    let second = not_negative(cursor).unwrap_or_else(|| first.clone());
    Some((first, second))
}

pub fn pair_of_lengths(cursor: &mut Cursor<'_>) -> Option<(Distance, Distance)> {
    let first = Amount::length(cursor)?.not_negative()?;
    let second = Amount::length(cursor).unwrap_or_else(|| first.clone());
    Some((Distance(first), Distance(second)))
}

pub fn font_size(cursor: &mut Cursor<'_>) -> Option<FontSize> {
    let named = [
        ("xx-small", 9.0),
        ("x-small", 10.0),
        ("small", 13.0),
        ("medium", 16.0),
        ("large", 18.0),
        ("x-large", 24.0),
        ("xx-large", 32.0),
        ("xxx-large", 48.0),
        ("-webkit-xxx-large", 48.0),
    ];
    for (word, size) in named {
        if cursor.eat_word(word) {
            return Some(FontSize::Amount(Amount::Plain(size, Unit::Px)));
        }
    }
    if cursor.eat_word("larger") {
        return Some(FontSize::Larger);
    }
    if cursor.eat_word("smaller") {
        return Some(FontSize::Smaller);
    }
    not_negative(cursor).map(FontSize::Amount)
}

pub fn font_weight(cursor: &mut Cursor<'_>) -> Option<FontWeight> {
    let words = [
        ("normal", FontWeight::Number(400.0)),
        ("bold", FontWeight::Number(700.0)),
        ("bolder", FontWeight::Bolder),
        ("lighter", FontWeight::Lighter),
    ];
    for (word, weight) in words {
        if cursor.eat_word(word) {
            return Some(weight);
        }
    }
    number(cursor)
        .filter(|weight| (1.0..=1000.0).contains(weight))
        .map(FontWeight::Number)
}

pub fn font_style(cursor: &mut Cursor<'_>) -> Option<FontStyle> {
    let style = FontStyle::read(cursor)?;
    if style == FontStyle::Oblique {
        angle(cursor);
    }
    Some(style)
}

pub fn families(cursor: &mut Cursor<'_>) -> Option<Names> {
    let mut families = Vec::new();
    loop {
        if let Some(text) = values::text(cursor) {
            families.push(Rc::from(text));
        } else {
            let mut name = String::from(&*cursor.word()?);
            while let Some(word) = cursor.word() {
                name.push(' ');
                name.push_str(&word);
            }
            families.push(Rc::from(name));
        }
        if !cursor.eat(',') {
            return Some(families.into());
        }
    }
}

pub fn line_height(cursor: &mut Cursor<'_>) -> Option<LineHeight<Amount>> {
    if cursor.eat_word("normal") {
        return Some(LineHeight::Normal);
    }
    if let Some(times) = number(cursor) {
        return (times >= 0.0).then_some(LineHeight::Times(times));
    }
    not_negative(cursor).map(LineHeight::Length)
}

pub fn vertical_align(cursor: &mut Cursor<'_>) -> Option<VerticalAlign<Amount>> {
    let words = [
        ("baseline", VerticalAlign::Baseline),
        ("top", VerticalAlign::Top),
        ("middle", VerticalAlign::Middle),
        ("-webkit-baseline-middle", VerticalAlign::Middle),
        ("bottom", VerticalAlign::Bottom),
        ("text-top", VerticalAlign::TextTop),
        ("text-bottom", VerticalAlign::TextBottom),
        ("sub", VerticalAlign::Sub),
        ("super", VerticalAlign::Super),
    ];
    for (word, align) in words {
        if cursor.eat_word(word) {
            return Some(align);
        }
    }
    Amount::length_or_share(cursor).map(VerticalAlign::Raise)
}

pub fn z_index(cursor: &mut Cursor<'_>) -> Option<Option<i32>> {
    or_word("auto", values::whole)(cursor)
}

pub fn share(cursor: &mut Cursor<'_>) -> Option<f32> {
    values::number_or_share(cursor).map(|value| value.clamp(0.0, 1.0))
}

pub fn positive(cursor: &mut Cursor<'_>) -> Option<f32> {
    number(cursor).filter(|value| *value >= 0.0)
}

pub fn clamp_lines(cursor: &mut Cursor<'_>) -> Option<Option<i32>> {
    let count = or_word("none", values::whole)(cursor)?;
    (count.is_none_or(|count| count > 0)).then_some(count)
}

pub fn ratio(cursor: &mut Cursor<'_>) -> Option<Ratio> {
    let mut is_auto = cursor.eat_word("auto");
    let value = match positive(cursor) {
        Some(width) => {
            let height = if cursor.eat('/') {
                positive(cursor)?
            } else {
                1.0
            };
            (width > 0.0 && height > 0.0).then_some(width / height)
        }
        None if is_auto => None,
        None => return None,
    };
    is_auto |= cursor.eat_word("auto");
    Some(Ratio { is_auto, value })
}

fn side(cursor: &mut Cursor<'_>) -> Option<(char, f32)> {
    let words = [
        ("left", 'x', 0.0),
        ("right", 'x', 100.0),
        ("top", 'y', 0.0),
        ("bottom", 'y', 100.0),
        ("center", 'c', 50.0),
    ];
    words
        .into_iter()
        .find(|(word, ..)| cursor.eat_word(word))
        .map(|(_, axis, share)| (axis, share))
}

pub fn place(cursor: &mut Cursor<'_>) -> Option<(Amount, Amount)> {
    enum Item {
        Side(char, f32),
        Amount(Amount),
    }
    let mut items = Vec::new();
    while items.len() < 4 {
        if let Some((axis, share)) = side(cursor) {
            items.push(Item::Side(axis, share));
        } else if let Some(amount) = Amount::length_or_share(cursor) {
            items.push(Item::Amount(amount));
        } else {
            break;
        }
    }
    let center = || Amount::Plain(50.0, Unit::Percent);
    let plain = |share| Amount::Plain(share, Unit::Percent);
    match items.as_slice() {
        [Item::Side('y', share)] => Some((center(), plain(*share))),
        [Item::Side(_, share)] => Some((plain(*share), center())),
        [Item::Amount(amount)] => Some((amount.clone(), center())),
        [Item::Side('y', down), Item::Side('x' | 'c', across)]
        | [Item::Side('x' | 'c', across), Item::Side('y' | 'c', down)]
        | [Item::Side('c', down), Item::Side('x', across)] => Some((plain(*across), plain(*down))),
        [Item::Side('x' | 'c', across), Item::Amount(down)] => Some((plain(*across), down.clone())),
        [Item::Amount(across), Item::Side('y' | 'c', down)] => Some((across.clone(), plain(*down))),
        [Item::Amount(across), Item::Amount(down)] => Some((across.clone(), down.clone())),
        [_, _, _, ..] => {
            let (mut across, mut down, mut middle) = (None, None, None);
            let mut items = items.into_iter().peekable();
            while let Some(item) = items.next() {
                let Item::Side(axis, share) = item else {
                    return None;
                };
                let amount = match items.next_if(|next| matches!(next, Item::Amount(_))) {
                    Some(Item::Amount(amount)) if share > 50.0 => amount.from_end(),
                    Some(Item::Amount(amount)) if axis != 'c' => amount,
                    Some(_) => return None,
                    None => plain(share),
                };
                let slot = match axis {
                    'x' => &mut across,
                    'y' => &mut down,
                    _ => &mut middle,
                };
                if slot.replace(amount).is_some() {
                    return None;
                }
            }
            if across.is_none() {
                across = middle;
            } else if down.is_none() {
                down = middle;
            }
            Some((across?, down?))
        }
        _ => None,
    }
}

fn place_on(cursor: &mut Cursor<'_>, wanted: char) -> Option<Amount> {
    if let Some((axis, share)) = side(cursor) {
        if axis != wanted && axis != 'c' {
            return None;
        }
        return Some(match Amount::length_or_share(cursor) {
            Some(amount) if share > 50.0 => amount.from_end(),
            Some(amount) => amount,
            None => Amount::Plain(share, Unit::Percent),
        });
    }
    Amount::length_or_share(cursor)
}

pub fn place_across(cursor: &mut Cursor<'_>) -> Option<Amount> {
    place_on(cursor, 'x')
}

pub fn place_down(cursor: &mut Cursor<'_>) -> Option<Amount> {
    place_on(cursor, 'y')
}

pub fn origin(cursor: &mut Cursor<'_>) -> Option<(Amount, Amount)> {
    let place = place(cursor)?;
    Amount::length(cursor);
    Some(place)
}

pub fn image_size(cursor: &mut Cursor<'_>) -> Option<ImageSize<Amount>> {
    if cursor.eat_word("cover") {
        return Some(ImageSize::Cover);
    }
    if cursor.eat_word("contain") {
        return Some(ImageSize::Contain);
    }
    let read = or_word("auto", not_negative);
    let width = read(cursor)?;
    Some(ImageSize::Fixed(width, read(cursor).unwrap_or(None)))
}

pub fn repeating(cursor: &mut Cursor<'_>) -> Option<(Repeating, Repeating)> {
    if cursor.eat_word("repeat-x") {
        return Some((Repeating::Repeat, Repeating::None));
    }
    if cursor.eat_word("repeat-y") {
        return Some((Repeating::None, Repeating::Repeat));
    }
    let across = Repeating::read(cursor)?;
    Some((across, Repeating::read(cursor).unwrap_or(across)))
}

pub fn image(cursor: &mut Cursor<'_>) -> Option<Image<Color, Amount>> {
    if cursor.eat_word("none") {
        return Some(Image::None);
    }
    if let Some(address) = values::address(cursor) {
        return Some(Image::Address(address));
    }
    cursor.attempt(|cursor| {
        let Token::Function(name) = cursor.solid()? else {
            return None;
        };
        let name = name.to_ascii_lowercase();
        let inside = cursor.inside('(');
        let name = name.strip_prefix("-webkit-").unwrap_or(&name);
        if name == "image-set" {
            return best_image(inside);
        }
        let (repeats, name) = match name.strip_prefix("repeating-") {
            Some(name) => (true, name),
            None => (false, name),
        };
        gradient(name, inside, repeats).map(|gradient| Image::Gradient(Rc::new(gradient)))
    })
}

fn best_image(inside: Cursor<'_>) -> Option<Image<Color, Amount>> {
    let mut best = None;
    for mut part in inside.by_commas() {
        let found = match values::text(&mut part) {
            Some(text) => Image::Address(Rc::from(text)),
            None => image(&mut part)?,
        };
        let density = Amount::of_kind(&mut part, &[Kind::Density])
            .map_or(1.0, |density| density.px(&Scale::PLAIN));
        if best.as_ref().is_none_or(|(known, _)| density > *known) && density <= 3.0 {
            best = Some((density, found));
        }
    }
    best.map(|(_, image)| image)
}

fn gradient(name: &str, mut inside: Cursor<'_>, repeats: bool) -> Option<Gradient<Color, Amount>> {
    let shape = match name {
        "linear-gradient" => {
            let shape = line_shape(&mut inside);
            (shape, GradientShape::Line(180.0))
        }
        "radial-gradient" => {
            let center = || Amount::Plain(50.0, Unit::Percent);
            let plain = GradientShape::Ellipse(None, Reach::FarthestCorner, (center(), center()));
            (round_shape(&mut inside), plain)
        }
        "conic-gradient" => {
            let from = if inside.eat_word("from") {
                Some(angle(&mut inside)?)
            } else {
                None
            };
            let at = at_place(&mut inside);
            let has_shape = from.is_some() || at.is_some();
            let center = Amount::Plain(50.0, Unit::Percent);
            let at = at.unwrap_or_else(|| (center.clone(), center));
            let shape = GradientShape::Cone(from.unwrap_or(0.0), at);
            (has_shape.then(|| shape.clone()), shape)
        }
        _ => return None,
    };
    if inside.eat_word("in") {
        while inside.word().is_some() {}
        inside.eat(',').then_some(())?;
    } else if shape.0.is_some() {
        inside.eat(',').then_some(())?;
    }
    let is_cone = name == "conic-gradient";
    let place = |cursor: &mut Cursor<'_>| {
        if is_cone {
            return angle(cursor)
                .map(|angle| angle / 3.6)
                .map(|share| Amount::Plain(share, Unit::Percent))
                .or_else(|| Amount::of_kind(cursor, &[Kind::Share]));
        }
        Amount::length_or_share(cursor)
    };
    let mut stops = Vec::new();
    for mut part in inside.by_commas() {
        let before = place(&mut part);
        let color = Color::read(&mut part);
        if color.is_none() {
            stops.push(Stop {
                color: None,
                place: Some(before?),
            });
        } else {
            let first = before.or_else(|| place(&mut part));
            let second = place(&mut part);
            stops.push(Stop {
                color: color.clone(),
                place: first,
            });
            if second.is_some() {
                stops.push(Stop {
                    color,
                    place: second,
                });
            }
        }
        part.is_finished().then_some(())?;
    }
    (stops.iter().any(|stop| stop.color.is_some())).then(|| Gradient {
        shape: shape.0.unwrap_or(shape.1),
        stops: stops.into(),
        repeats,
    })
}

fn line_shape(cursor: &mut Cursor<'_>) -> Option<GradientShape<Amount>> {
    if let Some(angle) = angle(cursor) {
        return Some(GradientShape::Line(angle));
    }
    let is_old = !cursor.eat_word("to");
    let (mut across, mut down) = (0, 0);
    while let Some((axis, share)) = side(cursor) {
        let way = if (share > 50.0) == is_old { -1 } else { 1 };
        match axis {
            'x' => across = way,
            'y' => down = way,
            _ => return None,
        }
    }
    match (across, down) {
        (0, 0) => None,
        (0, 1) => Some(GradientShape::Line(180.0)),
        (0, _) => Some(GradientShape::Line(0.0)),
        (1, 0) => Some(GradientShape::Line(90.0)),
        (_, 0) => Some(GradientShape::Line(270.0)),
        _ => Some(GradientShape::ToCorner(across, down)),
    }
}

fn at_place(cursor: &mut Cursor<'_>) -> Option<(Amount, Amount)> {
    cursor.attempt(|cursor| {
        cursor.eat_word("at").then_some(())?;
        place(cursor)
    })
}

fn reach(cursor: &mut Cursor<'_>) -> Option<Reach> {
    [
        ("closest-side", Reach::ClosestSide),
        ("farthest-side", Reach::FarthestSide),
        ("closest-corner", Reach::ClosestCorner),
        ("farthest-corner", Reach::FarthestCorner),
    ]
    .into_iter()
    .find(|(word, _)| cursor.eat_word(word))
    .map(|(_, reach)| reach)
}

fn round_shape(cursor: &mut Cursor<'_>) -> Option<GradientShape<Amount>> {
    let (mut is_circle, mut is_ellipse) = (false, false);
    let mut found = None;
    let mut radii = Vec::new();
    loop {
        if cursor.eat_word("circle") {
            is_circle = true;
        } else if cursor.eat_word("ellipse") {
            is_ellipse = true;
        } else if let Some(reach) = reach(cursor) {
            found = Some(reach);
        } else if let Some(radius) = not_negative(cursor) {
            radii.push(radius);
        } else {
            break;
        }
    }
    let at = at_place(cursor);
    if !is_circle && !is_ellipse && found.is_none() && radii.is_empty() && at.is_none() {
        return None;
    }
    let center = Amount::Plain(50.0, Unit::Percent);
    let at = at.unwrap_or_else(|| (center.clone(), center));
    let reach = found.unwrap_or(Reach::FarthestCorner);
    let second = radii.pop();
    Some(match (radii.pop(), second) {
        (Some(across), Some(down)) => GradientShape::Ellipse(Some((across, down)), reach, at),
        (None, Some(radius)) => GradientShape::Circle(Some(radius), reach, at),
        _ if is_circle => GradientShape::Circle(None, reach, at),
        _ => GradientShape::Ellipse(None, reach, at),
    })
}

pub fn shadow(cursor: &mut Cursor<'_>) -> Option<Shadow<Color, Amount>> {
    let mut color = None;
    let mut is_inset = false;
    let mut lengths = Vec::new();
    loop {
        if cursor.eat_word("inset") {
            is_inset = true;
        } else if lengths.is_empty()
            && let Some(first) = Amount::length(cursor)
        {
            lengths.push(first);
            while let Some(next) = Amount::length(cursor) {
                lengths.push(next);
            }
        } else if color.is_none()
            && let Some(found) = Color::read(cursor)
        {
            color = Some(found);
        } else {
            break;
        }
    }
    if !(2..=4).contains(&lengths.len()) {
        return None;
    }
    let mut lengths = lengths.into_iter();
    Some(Shadow {
        color: color.unwrap_or(Color::Current),
        offset: (lengths.next()?, lengths.next()?),
        blur: lengths.next().unwrap_or(Amount::ZERO).not_negative()?,
        spread: lengths.next().unwrap_or(Amount::ZERO),
        is_inset,
    })
}

#[expect(clippy::cast_possible_truncation)]
fn cosine(degrees: f32) -> f32 {
    math::cosine(f64::from(degrees).to_radians()) as f32
}

pub fn transform(cursor: &mut Cursor<'_>) -> Option<Transform<Amount>> {
    let Token::Function(name) = cursor.solid()? else {
        return None;
    };
    let inside = cursor.inside('(');
    let parts: Vec<Cursor<'_>> = inside.by_commas().collect();
    let length = |index: usize| match parts.get(index) {
        Some(part) => Amount::length_or_share(&mut part.clone()),
        None => Some(Amount::ZERO),
    };
    let factor = |index: usize| values::number_or_share(&mut parts.get(index)?.clone());
    let turn = |index: usize| match parts.get(index) {
        Some(part) => angle(&mut part.clone()),
        None => Some(0.0),
    };
    let name = name.to_ascii_lowercase();
    let wanted = match name.as_str() {
        "translate" | "scale" | "skew" => 1..=2,
        "translate3d" | "scale3d" => 3..=3,
        "matrix" => 6..=6,
        "rotate3d" => 4..=4,
        "matrix3d" => 16..=16,
        _ => 1..=1,
    };
    wanted.contains(&parts.len()).then_some(())?;
    Some(match name.as_str() {
        "translate" | "translate3d" => Transform::Move(length(0)?, length(1)?),
        "translatex" => Transform::Move(length(0)?, Amount::ZERO),
        "translatey" => Transform::Move(Amount::ZERO, length(0)?),
        "translatez" => {
            length(0)?;
            Transform::Move(Amount::ZERO, Amount::ZERO)
        }
        "scale" | "scale3d" => {
            let across = factor(0)?;
            let down = if parts.len() > 1 { factor(1)? } else { across };
            Transform::Scale(across, down)
        }
        "scalex" => Transform::Scale(factor(0)?, 1.0),
        "scaley" => Transform::Scale(1.0, factor(0)?),
        "scalez" => Transform::Scale(1.0, 1.0),
        "rotate" | "rotatez" => Transform::Turn(turn(0)?),
        "rotatex" => Transform::Scale(1.0, cosine(turn(0)?)),
        "rotatey" => Transform::Scale(cosine(turn(0)?), 1.0),
        "rotate3d" => {
            let (x, y, z) = (factor(0)?, factor(1)?, factor(2)?);
            let angle = turn(3)?;
            if z != 0.0 {
                Transform::Turn(if z < 0.0 { -angle } else { angle })
            } else if x != 0.0 && y == 0.0 {
                Transform::Scale(1.0, cosine(angle))
            } else {
                Transform::Scale(cosine(angle), 1.0)
            }
        }
        "skew" => Transform::Skew(turn(0)?, turn(1)?),
        "skewx" => Transform::Skew(turn(0)?, 0.0),
        "skewy" => Transform::Skew(0.0, turn(0)?),
        "matrix" | "matrix3d" => {
            let indexes = if name == "matrix" {
                [0, 1, 2, 3, 4, 5]
            } else {
                [0, 1, 4, 5, 12, 13]
            };
            let mut matrix = [0.0; 6];
            for (slot, index) in matrix.iter_mut().zip(indexes) {
                *slot = factor(index)?;
            }
            Transform::Matrix(matrix)
        }
        "perspective" => Transform::Move(Amount::ZERO, Amount::ZERO),
        _ => return None,
    })
}

pub fn translate(cursor: &mut Cursor<'_>) -> Option<Option<(Amount, Amount)>> {
    if cursor.eat_word("none") {
        return Some(None);
    }
    let across = Amount::length_or_share(cursor)?;
    let down = Amount::length_or_share(cursor).unwrap_or(Amount::ZERO);
    Amount::length(cursor);
    Some(Some((across, down)))
}

pub fn rotate(cursor: &mut Cursor<'_>) -> Option<f32> {
    if cursor.eat_word("none") {
        return Some(0.0);
    }
    cursor.eat_word("z");
    angle(cursor)
}

pub fn scaling(cursor: &mut Cursor<'_>) -> Option<Option<(f32, f32)>> {
    if cursor.eat_word("none") {
        return Some(None);
    }
    let across = values::number_or_share(cursor)?;
    let down = values::number_or_share(cursor).unwrap_or(across);
    values::number_or_share(cursor);
    Some(Some((across, down)))
}

pub fn filter(cursor: &mut Cursor<'_>) -> Option<Filter<Color, Amount>> {
    let Token::Function(name) = cursor.solid()? else {
        return None;
    };
    let mut inside = cursor.inside('(');
    let is_empty = inside.is_finished();
    let mut part = || {
        if is_empty {
            Some(1.0)
        } else {
            values::number_or_share(&mut inside).filter(|value| *value >= 0.0)
        }
    };
    Some(match &*name.to_ascii_lowercase() {
        "blur" if is_empty => Filter::Blur(Amount::ZERO),
        "blur" => Filter::Blur(Amount::length(&mut inside)?.not_negative()?),
        "brightness" => Filter::Brightness(part()?),
        "contrast" => Filter::Contrast(part()?),
        "grayscale" => Filter::Grayscale(part()?.min(1.0)),
        "saturate" => Filter::Saturate(part()?),
        "invert" => Filter::Invert(part()?.min(1.0)),
        "sepia" => Filter::Sepia(part()?.min(1.0)),
        "opacity" => Filter::Opacity(part()?.min(1.0)),
        "hue-rotate" if is_empty => Filter::HueRotate(0.0),
        "hue-rotate" => Filter::HueRotate(angle(&mut inside)?),
        "drop-shadow" => Filter::DropShadow(shadow(&mut inside)?),
        _ => return None,
    })
}

pub fn four<T: Clone>(
    cursor: &mut Cursor<'_>,
    read: fn(&mut Cursor<'_>) -> Option<T>,
) -> Option<[T; 4]> {
    let top = read(cursor)?;
    let right = read(cursor).unwrap_or_else(|| top.clone());
    let bottom = read(cursor).unwrap_or_else(|| top.clone());
    let left = read(cursor).unwrap_or_else(|| right.clone());
    Some([top, right, bottom, left])
}

pub fn clip_path(cursor: &mut Cursor<'_>) -> Option<ClipPath<Amount>> {
    if cursor.eat_word("none") {
        return Some(ClipPath::None);
    }
    if let Some(address) = values::address(cursor) {
        return Some(ClipPath::Address(address));
    }
    BoxPart::read(cursor);
    let Token::Function(name) = cursor.solid()? else {
        return None;
    };
    let mut inside = cursor.inside('(');
    BoxPart::read(cursor);
    let center = || Amount::Plain(50.0, Unit::Percent);
    let inside = &mut inside;
    Some(match &*name.to_ascii_lowercase() {
        "inset" => {
            let sides = four(inside, Amount::length_or_share)?;
            let corners = if inside.eat_word("round") {
                four(inside, not_negative)?
            } else {
                [Amount::ZERO; 4]
            };
            ClipPath::Inset(sides, corners)
        }
        "circle" => {
            let reach = reach(inside);
            let radius = not_negative(inside);
            let at = at_place(inside).unwrap_or_else(|| (center(), center()));
            ClipPath::Circle(radius, reach.unwrap_or(Reach::ClosestSide), at)
        }
        "ellipse" => {
            let radii = match not_negative(inside) {
                Some(across) => Some((across, not_negative(inside)?)),
                None => None,
            };
            ClipPath::Ellipse(
                radii,
                at_place(inside).unwrap_or_else(|| (center(), center())),
            )
        }
        "polygon" => {
            let rule = fill_rule(inside)?;
            let points = list(|cursor| {
                let across = Amount::length_or_share(cursor)?;
                Some((across, Amount::length_or_share(cursor)?))
            })(inside)?;
            ClipPath::Polygon(rule, points)
        }
        "path" => {
            let rule = fill_rule(inside)?;
            ClipPath::Path(rule, Rc::from(values::text(inside)?))
        }
        _ => return None,
    })
}

fn fill_rule(cursor: &mut Cursor<'_>) -> Option<FillRule> {
    match FillRule::read(cursor) {
        Some(rule) => cursor.eat(',').then_some(rule),
        None => Some(FillRule::NonZero),
    }
}

fn breadth(cursor: &mut Cursor<'_>) -> Option<Breadth<Amount>> {
    for (word, breadth) in [
        ("auto", Breadth::Auto),
        ("min-content", Breadth::MinContent),
        ("max-content", Breadth::MaxContent),
    ] {
        if cursor.eat_word(word) {
            return Some(breadth);
        }
    }
    if let Some(part) = Amount::of_kind(cursor, &[Kind::Part]) {
        return Some(Breadth::Part(part.px(&Scale::PLAIN).max(0.0)));
    }
    not_negative(cursor).map(Breadth::Length)
}

pub fn track(cursor: &mut Cursor<'_>) -> Option<Track<Amount>> {
    if let Some(most) = breadth(cursor) {
        let least = match &most {
            Breadth::Part(_) => Breadth::Auto,
            other => other.clone(),
        };
        return Some(Track {
            least,
            most,
            fit: None,
        });
    }
    cursor.attempt(|cursor| {
        let Token::Function(name) = cursor.solid()? else {
            return None;
        };
        let mut inside = cursor.inside('(');
        if name.eq_ignore_ascii_case("fit-content") {
            return Some(Track {
                least: Breadth::Auto,
                most: Breadth::MaxContent,
                fit: Some(not_negative(&mut inside)?),
            });
        }
        name.eq_ignore_ascii_case("minmax").then_some(())?;
        let least = breadth(&mut inside)?;
        inside.eat(',').then_some(())?;
        let most = breadth(&mut inside)?;
        (!matches!(least, Breadth::Part(_)) && inside.is_finished()).then_some(Track {
            least,
            most,
            fit: None,
        })
    })
}

fn track_names(cursor: &mut Cursor<'_>) -> Option<Names> {
    cursor.eat('[').then_some(())?;
    let mut inside = cursor.inside('[');
    let mut names = Vec::new();
    while let Some(name) = inside.word() {
        names.push(Rc::from(&*name));
    }
    inside.is_finished().then(|| names.into())
}

pub fn tracks(cursor: &mut Cursor<'_>) -> Option<Rc<[TrackEntry<Amount>]>> {
    if cursor.eat_word("none") {
        return Some(Rc::from([]));
    }
    let mut entries = Vec::new();
    if cursor.eat_word("subgrid") {
        entries.push(TrackEntry::Subgrid);
    }
    loop {
        if let Some(names) = track_names(cursor) {
            entries.push(TrackEntry::Names(names));
        } else if let Some(track) = track(cursor) {
            entries.push(TrackEntry::Track(track));
        } else if let Some(repeat) = cursor.attempt(repeated) {
            entries.push(repeat);
        } else {
            return (!entries.is_empty()).then(|| entries.into());
        }
    }
}

fn repeated(cursor: &mut Cursor<'_>) -> Option<TrackEntry<Amount>> {
    let Token::Function(name) = cursor.solid()? else {
        return None;
    };
    name.eq_ignore_ascii_case("repeat").then_some(())?;
    let mut inside = cursor.inside('(');
    let repeat = if inside.eat_word("auto-fill") {
        Repeat::Fill
    } else if inside.eat_word("auto-fit") {
        Repeat::Fit
    } else {
        let times = values::whole(&mut inside)?;
        (times > 0).then_some(())?;
        Repeat::Times(u16::try_from(times.min(1000)).ok()?)
    };
    inside.eat(',').then_some(())?;
    let entries = tracks(&mut inside)?;
    let is_nested = entries
        .iter()
        .any(|entry| matches!(entry, TrackEntry::Repeat(..)));
    (inside.is_finished() && !is_nested).then_some(TrackEntry::Repeat(repeat, entries))
}

pub fn auto_tracks(cursor: &mut Cursor<'_>) -> Option<Rc<[Track<Amount>]>> {
    several(track)(cursor)
}

pub fn areas(cursor: &mut Cursor<'_>) -> Option<Areas> {
    let mut rows: Vec<Names> = Vec::new();
    if cursor.eat_word("none") {
        return Some(rows.into());
    }
    while let Some(text) = values::text(cursor) {
        let row: Names = text.split_ascii_whitespace().map(Rc::from).collect();
        if row.is_empty() || rows.first().is_some_and(|first| first.len() != row.len()) {
            return None;
        }
        rows.push(row);
    }
    (!rows.is_empty()).then(|| rows.into())
}

pub fn grid_line(cursor: &mut Cursor<'_>) -> Option<GridLine> {
    if cursor.eat_word("auto") {
        return Some(GridLine::default());
    }
    let mut line = GridLine::default();
    let mut has_any = false;
    loop {
        if !line.is_span && cursor.eat_word("span") {
            line.is_span = true;
            continue;
        }
        if line.number == 0
            && let Some(number) = values::whole(cursor)
        {
            (number != 0 && !(line.is_span && number < 0)).then_some(())?;
            line.number = number.clamp(-1000, 1000);
        } else if line.name.is_none()
            && let Some(name) = cursor.word()
        {
            line.name = Some(Rc::from(&*name));
        } else {
            break;
        }
        has_any = true;
    }
    if line.is_span && line.number == 0 {
        line.number = 1;
    }
    has_any.then_some(line)
}

pub fn grid_flow(cursor: &mut Cursor<'_>) -> Option<GridFlow> {
    let mut flow = GridFlow {
        by_column: false,
        is_dense: false,
    };
    let mut has_any = false;
    loop {
        if cursor.eat_word("dense") {
            flow.is_dense = true;
        } else if cursor.eat_word("column") {
            flow.by_column = true;
        } else if !cursor.eat_word("row") {
            return has_any.then_some(flow);
        }
        has_any = true;
    }
}

pub fn counting(cursor: &mut Cursor<'_>) -> Option<Counting> {
    if let Some(text) = values::text(cursor) {
        return Some(Counting::Text(Rc::from(text)));
    }
    let word = cursor.word()?.to_ascii_lowercase();
    Some(match word.as_str() {
        "none" => Counting::None,
        "disc" => Counting::Disc,
        "circle" => Counting::Circle,
        "square" => Counting::Square,
        "disclosure-open" => Counting::Open,
        "disclosure-closed" => Counting::Closed,
        "decimal-leading-zero" => Counting::DecimalZero,
        "lower-alpha" | "lower-latin" => Counting::LowerAlpha,
        "upper-alpha" | "upper-latin" => Counting::UpperAlpha,
        "lower-roman" => Counting::LowerRoman,
        "upper-roman" => Counting::UpperRoman,
        "lower-greek" => Counting::LowerGreek,
        _ => Counting::Decimal,
    })
}

pub fn contents(cursor: &mut Cursor<'_>) -> Option<Contents> {
    if cursor.eat_word("normal") {
        return Some(Contents::Normal);
    }
    if cursor.eat_word("none") {
        return Some(Contents::None);
    }
    let mut parts = Vec::new();
    while !cursor.is_finished() {
        if cursor.eat('/') {
            while cursor.solid().is_some() {}
            break;
        }
        parts.push(content_part(cursor)?);
    }
    (!parts.is_empty()).then(|| Contents::Parts(parts.into()))
}

fn content_part(cursor: &mut Cursor<'_>) -> Option<ContentPart> {
    if let Some(address) = values::address(cursor) {
        return Some(ContentPart::Image(address));
    }
    Some(match cursor.solid()? {
        Token::Text(text) => ContentPart::Text(Rc::from(&*text)),
        Token::Word(word) => match &*word.to_ascii_lowercase() {
            "open-quote" => ContentPart::OpenQuote,
            "close-quote" => ContentPart::CloseQuote,
            "no-open-quote" => ContentPart::NoQuote(true),
            "no-close-quote" => ContentPart::NoQuote(false),
            _ => return None,
        },
        Token::Function(name) => {
            let mut inside = cursor.inside('(');
            let first = Rc::from(&*inside.word()?);
            match &*name.to_ascii_lowercase() {
                "attr" => {
                    let fallback = if inside.eat(',') {
                        values::text(&mut inside).unwrap_or_default()
                    } else {
                        String::new()
                    };
                    ContentPart::Attribute(first, Rc::from(fallback))
                }
                "counter" => ContentPart::Counter(first, None, counter_style(&mut inside)?),
                "counters" => {
                    inside.eat(',').then_some(())?;
                    let between = Rc::from(values::text(&mut inside)?);
                    ContentPart::Counter(first, Some(between), counter_style(&mut inside)?)
                }
                _ => return None,
            }
        }
        _ => return None,
    })
}

fn counter_style(cursor: &mut Cursor<'_>) -> Option<Counting> {
    if cursor.eat(',') {
        counting(cursor)
    } else {
        Some(Counting::Decimal)
    }
}

pub fn counters(missing: i32) -> impl Fn(&mut Cursor<'_>) -> Option<Counters> {
    move |cursor| {
        let mut counters = Vec::new();
        if cursor.eat_word("none") {
            return Some(counters.into());
        }
        while let Some(name) = cursor.word() {
            let value = values::whole(cursor).unwrap_or(missing);
            counters.push((Rc::from(&*name), value));
        }
        (!counters.is_empty()).then(|| counters.into())
    }
}

pub fn quotes(cursor: &mut Cursor<'_>) -> Option<Option<Names>> {
    if cursor.eat_word("auto") {
        return Some(None);
    }
    if cursor.eat_word("none") {
        return Some(Some(Rc::from([])));
    }
    let mut quotes = Vec::new();
    while let Some(text) = values::text(cursor) {
        quotes.push(Rc::from(text));
    }
    (!quotes.is_empty() && quotes.len().is_multiple_of(2)).then(|| Some(quotes.into()))
}

pub fn decoration(cursor: &mut Cursor<'_>) -> Option<Decoration> {
    let mut found = Decoration::default();
    if cursor.eat_word("none") {
        return Some(found);
    }
    let mut has_any = false;
    loop {
        if cursor.eat_word("underline") {
            found.under = true;
        } else if cursor.eat_word("overline") {
            found.over = true;
        } else if cursor.eat_word("line-through") {
            found.through = true;
        } else if !cursor.eat_word("blink") {
            return has_any.then_some(found);
        }
        has_any = true;
    }
}

pub fn thickness(cursor: &mut Cursor<'_>) -> Option<Option<Distance>> {
    if cursor.eat_word("auto") || cursor.eat_word("from-font") {
        return Some(None);
    }
    Amount::length_or_share(cursor).map(|amount| Some(Distance(amount)))
}

pub fn easing(cursor: &mut Cursor<'_>) -> Option<Easing> {
    let words = [
        ("linear", Easing::Curve([0.0, 0.0, 1.0, 1.0])),
        ("ease", Easing::Curve([0.25, 0.1, 0.25, 1.0])),
        ("ease-in", Easing::Curve([0.42, 0.0, 1.0, 1.0])),
        ("ease-out", Easing::Curve([0.0, 0.0, 0.58, 1.0])),
        ("ease-in-out", Easing::Curve([0.42, 0.0, 0.58, 1.0])),
        ("step-start", Easing::Steps(1, true, false)),
        ("step-end", Easing::Steps(1, false, true)),
    ];
    for (word, easing) in words {
        if cursor.eat_word(word) {
            return Some(easing);
        }
    }
    let Token::Function(name) = cursor.solid()? else {
        return None;
    };
    let mut inside = cursor.inside('(');
    match &*name.to_ascii_lowercase() {
        "cubic-bezier" => {
            let numbers = list(number)(&mut inside)?;
            let curve: [f32; 4] = (&*numbers).try_into().ok()?;
            let allowed = 0.0..=1.0;
            (allowed.contains(&curve[0]) && allowed.contains(&curve[2]))
                .then_some(Easing::Curve(curve))
        }
        "steps" => {
            let count = values::whole(&mut inside)?;
            let (starts, ends) = if inside.eat(',') {
                match &*inside.word()?.to_ascii_lowercase() {
                    "start" | "jump-start" => (true, false),
                    "end" | "jump-end" => (false, true),
                    "jump-both" => (true, true),
                    "jump-none" => (false, false),
                    _ => return None,
                }
            } else {
                (false, true)
            };
            let count = u16::try_from(count).ok()?;
            (count > 0).then_some(Easing::Steps(count, starts, ends))
        }
        "linear" => linear_points(inside),
        _ => None,
    }
}

fn linear_points(inside: Cursor<'_>) -> Option<Easing> {
    let mut points: Vec<(Option<f32>, f32)> = Vec::new();
    for mut part in inside.by_commas() {
        let share = |cursor: &mut Cursor<'_>| {
            Amount::of_kind(cursor, &[Kind::Share]).map(|amount| amount.at(&Scale::PLAIN, 1.0))
        };
        let before = share(&mut part);
        let value = number(&mut part)?;
        let first = before.or_else(|| share(&mut part));
        points.push((first, value));
        if let Some(second) = share(&mut part) {
            points.push((Some(second), value));
        }
    }
    let last = points.len().checked_sub(1)?;
    points.first_mut()?.0.get_or_insert(0.0);
    points.get_mut(last)?.0.get_or_insert(1.0);
    let mut placed: Vec<(f32, f32)> = Vec::new();
    let mut waiting: Vec<f32> = Vec::new();
    for (place, value) in points {
        let Some(place) = place else {
            waiting.push(value);
            continue;
        };
        let start = placed.last().map_or(0.0, |(before, _)| *before);
        let place = place.max(start);
        let mut count = 1.0;
        for _ in &waiting {
            count += 1.0;
        }
        let step = (place - start) / count;
        let mut at = start;
        for value in waiting.drain(..) {
            at += step;
            placed.push((at, value));
        }
        placed.push((place, value));
    }
    Some(Easing::Points(placed.into()))
}

pub fn schemes(cursor: &mut Cursor<'_>) -> Option<Schemes> {
    let mut schemes = Schemes::default();
    let mut has_any = false;
    while let Some(word) = cursor.word() {
        has_any = true;
        schemes.light |= word.eq_ignore_ascii_case("light");
        schemes.dark |= word.eq_ignore_ascii_case("dark");
    }
    has_any.then_some(schemes)
}

pub fn contain(cursor: &mut Cursor<'_>) -> Option<Contain> {
    let mut contain = Contain::default();
    let mut has_any = false;
    while let Some(word) = cursor.word() {
        has_any = true;
        match &*word.to_ascii_lowercase() {
            "layout" => contain.layout = true,
            "paint" => contain.paint = true,
            "size" => contain.size = true,
            "inline-size" => contain.inline_size = true,
            "strict" => {
                contain = Contain {
                    layout: true,
                    paint: true,
                    size: true,
                    inline_size: false,
                }
            }
            "content" => {
                contain.layout = true;
                contain.paint = true;
            }
            "style" | "none" => {}
            _ => return None,
        }
    }
    has_any.then_some(contain)
}

pub fn paint(cursor: &mut Cursor<'_>) -> Option<Paint<Color>> {
    if cursor.eat_word("none") {
        return Some(Paint::None);
    }
    if cursor.eat_word("context-fill") || cursor.eat_word("context-stroke") {
        return Some(Paint::Context);
    }
    if let Some(address) = values::address(cursor) {
        let other = Color::read(cursor);
        cursor.eat_word("none");
        return Some(Paint::Address(address, other));
    }
    Color::read(cursor).map(Paint::Color)
}

pub fn svg_length(cursor: &mut Cursor<'_>) -> Option<Amount> {
    number(cursor)
        .map(|value| Amount::Plain(value, Unit::Px))
        .or_else(|| Amount::length_or_share(cursor))
}

pub fn names(cursor: &mut Cursor<'_>) -> Option<Names> {
    let mut names = Vec::new();
    if cursor.eat_word("none") {
        return Some(names.into());
    }
    while let Some(name) = cursor.word() {
        names.push(Rc::from(&*name));
        cursor.eat(',');
    }
    (!names.is_empty()).then(|| names.into())
}

pub fn animation_name(cursor: &mut Cursor<'_>) -> Option<Option<Rc<str>>> {
    if cursor.eat_word("none") {
        return Some(None);
    }
    if let Some(text) = values::text(cursor) {
        return Some(Some(Rc::from(text)));
    }
    cursor.word().map(|name| Some(Rc::from(&*name)))
}

pub fn repeat_count(cursor: &mut Cursor<'_>) -> Option<f32> {
    if cursor.eat_word("infinite") {
        return Some(f32::INFINITY);
    }
    positive(cursor)
}

pub fn whole_or_auto(cursor: &mut Cursor<'_>) -> Option<Option<i32>> {
    or_word("auto", values::whole)(cursor)
}

pub fn tab_size(cursor: &mut Cursor<'_>) -> Option<LineHeight<Amount>> {
    if let Some(count) = positive(cursor) {
        return Some(LineHeight::Times(count));
    }
    Amount::length(cursor)?
        .not_negative()
        .map(LineHeight::Length)
}

impl fmt::Display for Display {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::None => "none",
            Self::Contents => "contents",
            Self::Block => "block",
            Self::Inline => "inline",
            Self::InlineBlock => "inline-block",
            Self::FlowRoot => "flow-root",
            Self::ListItem => "list-item",
            Self::Flex => "flex",
            Self::InlineFlex => "inline-flex",
            Self::OldFlex => "-webkit-box",
            Self::InlineOldFlex => "-webkit-inline-box",
            Self::Grid => "grid",
            Self::InlineGrid => "inline-grid",
            Self::Table => "table",
            Self::InlineTable => "inline-table",
            Self::RowGroup => "table-row-group",
            Self::HeaderGroup => "table-header-group",
            Self::FooterGroup => "table-footer-group",
            Self::Row => "table-row",
            Self::Cell => "table-cell",
            Self::Column => "table-column",
            Self::ColumnGroup => "table-column-group",
            Self::Caption => "table-caption",
        })
    }
}

impl fmt::Display for Align {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Normal => "normal",
            Self::Auto => "auto",
            Self::Start => "start",
            Self::End => "end",
            Self::Center => "center",
            Self::Stretch => "stretch",
            Self::Baseline => "baseline",
            Self::LastBaseline => "last baseline",
            Self::Left => "left",
            Self::Right => "right",
            Self::FlexStart => "flex-start",
            Self::FlexEnd => "flex-end",
            Self::SpaceBetween => "space-between",
            Self::SpaceAround => "space-around",
            Self::SpaceEvenly => "space-evenly",
        })
    }
}

impl fmt::Display for Decoration {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines = [
            (self.under, "underline"),
            (self.over, "overline"),
            (self.through, "line-through"),
        ];
        let lines: Vec<&str> = lines
            .into_iter()
            .filter_map(|(is_on, name)| is_on.then_some(name))
            .collect();
        out.write_str(if lines.is_empty() { "none" } else { "" })?;
        out.write_str(&lines.join(" "))
    }
}
