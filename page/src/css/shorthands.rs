use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::color::Color;
use super::kinds::{self, FontSize, GridFlow, GridLine, Overflow, SpaceCollapse, WrapMode};
use super::properties::{Declared, Property};
use super::tokens::{Cursor, Token};
use super::values::{Amount, Extent, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wide {
    Inherit,
    Initial,
    Unset,
    Revert,
    RevertLayer,
}

#[derive(Clone, Debug)]
pub enum Stated {
    Value(Declared),
    Wide(Property, Wide),
    Custom(Rc<str>, Option<Rc<str>>),
    Later(Rc<str>, Rc<str>),
}

#[derive(Clone, Debug)]
pub struct Declaration {
    pub stated: Stated,
    pub is_important: bool,
    pub is_logical: bool,
}

const ALIASES: &[(&str, &str)] = &[
    ("block-size", "height"),
    ("border-block-end-color", "border-bottom-color"),
    ("border-block-end-style", "border-bottom-style"),
    ("border-block-end-width", "border-bottom-width"),
    ("border-block-start-color", "border-top-color"),
    ("border-block-start-style", "border-top-style"),
    ("border-block-start-width", "border-top-width"),
    ("border-end-end-radius", "border-bottom-right-radius"),
    ("border-end-start-radius", "border-bottom-left-radius"),
    ("border-inline-end-color", "border-right-color"),
    ("border-inline-end-style", "border-right-style"),
    ("border-inline-end-width", "border-right-width"),
    ("border-inline-start-color", "border-left-color"),
    ("border-inline-start-style", "border-left-style"),
    ("border-inline-start-width", "border-left-width"),
    ("border-start-end-radius", "border-top-right-radius"),
    ("border-start-start-radius", "border-top-left-radius"),
    ("inline-size", "width"),
    ("inset-block-end", "bottom"),
    ("inset-block-start", "top"),
    ("inset-inline-end", "right"),
    ("inset-inline-start", "left"),
    ("margin-block-end", "margin-bottom"),
    ("margin-block-start", "margin-top"),
    ("margin-inline-end", "margin-right"),
    ("margin-inline-start", "margin-left"),
    ("max-block-size", "max-height"),
    ("max-inline-size", "max-width"),
    ("min-block-size", "min-height"),
    ("min-inline-size", "min-width"),
    ("overscroll-behavior-block", "overscroll-behavior-y"),
    ("overscroll-behavior-inline", "overscroll-behavior-x"),
    ("padding-block-end", "padding-bottom"),
    ("padding-block-start", "padding-top"),
    ("padding-inline-end", "padding-right"),
    ("padding-inline-start", "padding-left"),
    ("border-block-end", "border-bottom"),
    ("border-block-start", "border-top"),
    ("border-inline-end", "border-right"),
    ("border-inline-start", "border-left"),
    ("grid-column-gap", "column-gap"),
    ("grid-gap", "gap"),
    ("grid-row-gap", "row-gap"),
    ("line-clamp", "-webkit-line-clamp"),
    ("word-wrap", "overflow-wrap"),
    ("-webkit-box-align", "align-items"),
    ("-webkit-box-flex", "flex-grow"),
    ("-webkit-box-pack", "justify-content"),
    ("-webkit-box-ordinal-group", "order"),
    ("-webkit-margin-end", "margin-right"),
    ("-webkit-margin-start", "margin-left"),
    ("-webkit-padding-end", "padding-right"),
    ("-webkit-padding-start", "padding-left"),
    ("-moz-tab-size", "tab-size"),
    ("-moz-appearance", "appearance"),
    ("-moz-user-select", "user-select"),
    ("-webkit-print-color-adjust", "print-color-adjust"),
    ("color-adjust", "print-color-adjust"),
    ("-webkit-text-size-adjust", "text-size-adjust"),
    ("-moz-text-size-adjust", "text-size-adjust"),
];

use Property as P;

const MARGIN: &[P] = &[P::MarginTop, P::MarginRight, P::MarginBottom, P::MarginLeft];
const PADDING: &[P] = &[
    P::PaddingTop,
    P::PaddingRight,
    P::PaddingBottom,
    P::PaddingLeft,
];
const INSET: &[P] = &[P::Top, P::Right, P::Bottom, P::Left];
const WIDTHS: &[P] = &[
    P::BorderTopWidth,
    P::BorderRightWidth,
    P::BorderBottomWidth,
    P::BorderLeftWidth,
];
const STYLES: &[P] = &[
    P::BorderTopStyle,
    P::BorderRightStyle,
    P::BorderBottomStyle,
    P::BorderLeftStyle,
];
const COLORS: &[P] = &[
    P::BorderTopColor,
    P::BorderRightColor,
    P::BorderBottomColor,
    P::BorderLeftColor,
];
const TOP: &[P] = &[P::BorderTopWidth, P::BorderTopStyle, P::BorderTopColor];
const RIGHT: &[P] = &[
    P::BorderRightWidth,
    P::BorderRightStyle,
    P::BorderRightColor,
];
const BOTTOM: &[P] = &[
    P::BorderBottomWidth,
    P::BorderBottomStyle,
    P::BorderBottomColor,
];
const LEFT: &[P] = &[P::BorderLeftWidth, P::BorderLeftStyle, P::BorderLeftColor];
const BORDER: &[P] = &[
    P::BorderTopWidth,
    P::BorderTopStyle,
    P::BorderTopColor,
    P::BorderRightWidth,
    P::BorderRightStyle,
    P::BorderRightColor,
    P::BorderBottomWidth,
    P::BorderBottomStyle,
    P::BorderBottomColor,
    P::BorderLeftWidth,
    P::BorderLeftStyle,
    P::BorderLeftColor,
];
const RADII: &[P] = &[
    P::TopLeftRadius,
    P::TopRightRadius,
    P::BottomRightRadius,
    P::BottomLeftRadius,
];
const BACKGROUND: &[P] = &[
    P::BackgroundColor,
    P::BackgroundImage,
    P::BackgroundX,
    P::BackgroundY,
    P::BackgroundSize,
    P::BackgroundRepeat,
    P::BackgroundAttachment,
    P::BackgroundOrigin,
    P::BackgroundClip,
];
const FONT: &[P] = &[
    P::FontStyle,
    P::Capitals,
    P::FontWeight,
    P::FontSize,
    P::LineHeight,
    P::FontFamily,
];
const TRANSITION: &[P] = &[
    P::TransitionDuration,
    P::TransitionTiming,
    P::TransitionDelay,
    P::TransitionProperty,
];
const ANIMATION: &[P] = &[
    P::AnimationDuration,
    P::AnimationTiming,
    P::AnimationDelay,
    P::AnimationCount,
    P::AnimationDirection,
    P::AnimationFill,
    P::AnimationState,
    P::AnimationName,
];
const GRID_TEMPLATE: &[P] = &[P::GridRows, P::GridColumns, P::GridAreas];
const GRID: &[P] = &[
    P::GridRows,
    P::GridColumns,
    P::GridAreas,
    P::GridAutoRows,
    P::GridAutoColumns,
    P::GridFlow,
];
const GRID_AREA: &[P] = &[
    P::GridRowStart,
    P::GridColumnStart,
    P::GridRowEnd,
    P::GridColumnEnd,
];

fn longhands(name: &str) -> Option<&'static [P]> {
    Some(match name {
        "margin" => MARGIN,
        "padding" => PADDING,
        "inset" => INSET,
        "margin-block" => &[P::MarginTop, P::MarginBottom],
        "margin-inline" => &[P::MarginLeft, P::MarginRight],
        "padding-block" => &[P::PaddingTop, P::PaddingBottom],
        "padding-inline" => &[P::PaddingLeft, P::PaddingRight],
        "inset-block" => &[P::Top, P::Bottom],
        "inset-inline" => &[P::Left, P::Right],
        "border-width" => WIDTHS,
        "border-style" => STYLES,
        "border-color" => COLORS,
        "border-block-width" => &[P::BorderTopWidth, P::BorderBottomWidth],
        "border-block-style" => &[P::BorderTopStyle, P::BorderBottomStyle],
        "border-block-color" => &[P::BorderTopColor, P::BorderBottomColor],
        "border-inline-width" => &[P::BorderLeftWidth, P::BorderRightWidth],
        "border-inline-style" => &[P::BorderLeftStyle, P::BorderRightStyle],
        "border-inline-color" => &[P::BorderLeftColor, P::BorderRightColor],
        "border-top" => TOP,
        "border-right" => RIGHT,
        "border-bottom" => BOTTOM,
        "border-left" => LEFT,
        "border-block" => &[
            P::BorderTopWidth,
            P::BorderTopStyle,
            P::BorderTopColor,
            P::BorderBottomWidth,
            P::BorderBottomStyle,
            P::BorderBottomColor,
        ],
        "border-inline" => &[
            P::BorderLeftWidth,
            P::BorderLeftStyle,
            P::BorderLeftColor,
            P::BorderRightWidth,
            P::BorderRightStyle,
            P::BorderRightColor,
        ],
        "border" => BORDER,
        "border-radius" => RADII,
        "outline" => &[P::OutlineWidth, P::OutlineStyle, P::OutlineColor],
        "background" => BACKGROUND,
        "background-position" => &[P::BackgroundX, P::BackgroundY],
        "font" => FONT,
        "font-variant" => &[P::Capitals],
        "flex" => &[P::FlexGrow, P::FlexShrink, P::FlexBasis],
        "flex-flow" => &[P::FlexDirection, P::FlexWrap],
        "gap" => &[P::RowGap, P::ColumnGap],
        "overflow" => &[P::OverflowX, P::OverflowY],
        "overscroll-behavior" => &[P::OverscrollX, P::OverscrollY],
        "place-content" => &[P::AlignContent, P::JustifyContent],
        "place-items" => &[P::AlignItems, P::JustifyItems],
        "place-self" => &[P::AlignSelf, P::JustifySelf],
        "list-style" => &[P::ListPlace, P::ListImage, P::ListType],
        "text-decoration" => &[
            P::DecorationLine,
            P::DecorationStyle,
            P::DecorationThickness,
            P::DecorationColor,
        ],
        "columns" => &[P::ColumnCount, P::ColumnWidth],
        "white-space" => &[P::SpaceCollapse, P::WrapMode],
        "text-wrap" => &[P::WrapMode, P::WrapStyle],
        "transition" => TRANSITION,
        "animation" => ANIMATION,
        "container" => &[P::ContainerName, P::ContainerKind],
        "grid-row" => &[P::GridRowStart, P::GridRowEnd],
        "grid-column" => &[P::GridColumnStart, P::GridColumnEnd],
        "grid-area" => GRID_AREA,
        "grid-template" => GRID_TEMPLATE,
        "grid" => GRID,
        "mask" => &[P::MaskImage, P::MaskSize, P::MaskRepeat, P::MaskPosition],
        _ => return None,
    })
}

fn has_later(mut cursor: Cursor<'_>) -> bool {
    while let Some(token) = cursor.token() {
        if let Token::Function(name) = token
            && ["var", "env"]
                .into_iter()
                .any(|known| name.eq_ignore_ascii_case(known))
        {
            return true;
        }
    }
    false
}

fn wide(mut cursor: Cursor<'_>) -> Option<Wide> {
    let word = cursor.word()?;
    let found = [
        ("inherit", Wide::Inherit),
        ("initial", Wide::Initial),
        ("unset", Wide::Unset),
        ("revert", Wide::Revert),
        ("revert-layer", Wide::RevertLayer),
    ]
    .into_iter()
    .find(|(known, _)| word.eq_ignore_ascii_case(known))?;
    cursor.is_finished().then_some(found.1)
}

fn known_name(name: &str) -> Option<(&str, bool)> {
    let known = |name: &str| Property::longhand(name).is_some() || longhands(name).is_some();
    if let Some((_, alias)) = ALIASES.iter().find(|(other, _)| *other == name) {
        return Some((
            alias,
            name.contains("inline") || name.starts_with("-webkit-"),
        ));
    }
    if known(name) || name == "all" {
        return Some((name, name.contains("inline")));
    }
    let plain = name.strip_prefix("-webkit-")?;
    known(plain).then_some((plain, false))
}

#[must_use]
pub fn is_known(name: &str) -> bool {
    name.starts_with("--") || known_name(&name.to_ascii_lowercase()).is_some()
}

pub fn declare(
    name: &str,
    value: Cursor<'_>,
    is_important: bool,
    out: &mut Vec<Declaration>,
) -> Option<()> {
    let (name, is_logical, stated) = if name.starts_with("--") {
        let source = match wide(value) {
            Some(Wide::Initial) => None,
            Some(_) => return Some(()),
            None => Some(Rc::from(value.source())),
        };
        let custom = Stated::Custom(Rc::from(name), source);
        (String::new(), false, Vec::from([custom]))
    } else {
        let name = name.to_ascii_lowercase();
        let (name, is_logical) = known_name(&name)?;
        let stated = read(name, value)?;
        (String::from(name), is_logical, stated)
    };
    let is_logical = is_logical && !name.is_empty();
    out.extend(stated.into_iter().map(|stated| Declaration {
        stated,
        is_important,
        is_logical,
    }));
    Some(())
}

pub fn read(name: &str, value: Cursor<'_>) -> Option<Vec<Stated>> {
    if let Some(wide) = wide(value) {
        let all = |property: &&P| !matches!(property, P::Direction | P::UnicodeBidi);
        return Some(if name == "all" {
            let every = P::ALL.iter().filter(all);
            every
                .map(|property| Stated::Wide(*property, wide))
                .collect()
        } else if let Some(property) = Property::longhand(name) {
            Vec::from([Stated::Wide(property, wide)])
        } else {
            let longhands = longhands(name)?.iter();
            longhands
                .map(|property| Stated::Wide(*property, wide))
                .collect()
        });
    }
    if has_later(value) {
        return Some(Vec::from([Stated::Later(
            Rc::from(name),
            Rc::from(value.source()),
        )]));
    }
    let mut cursor = value;
    if let Some(property) = Property::longhand(name) {
        let declared = property.read(&mut cursor)?;
        return cursor
            .is_finished()
            .then(|| Vec::from([Stated::Value(declared)]));
    }
    let mut shorthand = Shorthand {
        longhands: longhands(name)?,
        found: Vec::new(),
    };
    shorthand.read(name, &mut cursor)?;
    cursor.is_finished().then_some(())?;
    Some(shorthand.finish())
}

struct Shorthand {
    longhands: &'static [P],
    found: Vec<Declared>,
}

impl Shorthand {
    fn finish(self) -> Vec<Stated> {
        let missing: Vec<P> = self
            .longhands
            .iter()
            .copied()
            .filter(|property| !self.found.iter().any(|found| found.property() == *property))
            .collect();
        let missing = missing
            .into_iter()
            .map(|property| Stated::Wide(property, Wide::Initial));
        self.found
            .into_iter()
            .map(Stated::Value)
            .chain(missing)
            .collect()
    }

    fn read(&mut self, name: &str, cursor: &mut Cursor<'_>) -> Option<()> {
        match name {
            "border" | "border-block" | "border-inline" => {
                let start = *cursor;
                for side in self.longhands.chunks(3) {
                    *cursor = start;
                    self.any_order(side, cursor)?;
                }
                Some(())
            }
            "border-radius" => self.radii(cursor),
            "background" => self.background(cursor),
            "background-position" => {
                let places = kinds::list(kinds::place)(cursor)?;
                let (across, down): (Vec<_>, Vec<_>) = places.iter().cloned().unzip();
                self.found.push(Declared::BackgroundX(across.into()));
                self.found.push(Declared::BackgroundY(down.into()));
                Some(())
            }
            "font" => self.font(cursor),
            "font-variant" => {
                while !cursor.is_finished() {
                    if let Some(found) = P::Capitals.read(cursor) {
                        self.found.push(found);
                    } else {
                        cursor.solid();
                    }
                }
                Some(())
            }
            "flex" => self.flex(cursor),
            "list-style" => self.list_style(cursor),
            "overflow" => {
                let across = Overflow::read(cursor)?;
                let down = Overflow::read(cursor).unwrap_or(across);
                self.found.push(Declared::OverflowX(across));
                self.found.push(Declared::OverflowY(down));
                Some(())
            }
            "white-space" => self.white_space(cursor),
            "transition" | "animation" => self.layers(cursor),
            "container" | "grid-row" | "grid-column" | "grid-area" => self.slashed(cursor),
            "grid-template" => self.grid_template(cursor),
            "grid" => self.grid(cursor),
            "mask" => {
                let first = cursor.by_commas().next()?;
                let mut first = first;
                while !first.is_finished() {
                    if self.one_of(self.longhands, &mut first).is_none() {
                        first.solid();
                    }
                }
                while cursor.solid().is_some() {}
                Some(())
            }
            "border-top" | "border-right" | "border-bottom" | "border-left" | "outline"
            | "flex-flow" | "text-decoration" | "columns" | "text-wrap" => {
                self.any_order(self.longhands, cursor)
            }
            _ => self.sides(cursor),
        }
    }

    fn one_of(&mut self, among: &[P], cursor: &mut Cursor<'_>) -> Option<()> {
        for property in among {
            if self.found.iter().any(|found| found.property() == *property) {
                continue;
            }
            if let Some(found) = property.read(cursor) {
                self.found.push(found);
                return Some(());
            }
        }
        None
    }

    fn any_order(&mut self, among: &[P], cursor: &mut Cursor<'_>) -> Option<()> {
        (!cursor.is_finished()).then_some(())?;
        while !cursor.is_finished() {
            self.one_of(among, cursor)?;
        }
        Some(())
    }

    fn sides(&mut self, cursor: &mut Cursor<'_>) -> Option<()> {
        let mut places = Vec::new();
        while !cursor.is_finished() && places.len() < self.longhands.len() {
            places.push(*cursor);
            self.longhands.first()?.read(cursor)?;
        }
        for (index, property) in self.longhands.iter().enumerate() {
            let place = places
                .get(index)
                .or_else(|| places.get(index.checked_sub(2)?))
                .or_else(|| places.first())?;
            let mut place = *place;
            self.found.push(property.read(&mut place)?);
        }
        Some(())
    }

    fn radii(&mut self, cursor: &mut Cursor<'_>) -> Option<()> {
        let across = kinds::four(cursor, kinds::not_negative)?;
        let down = if cursor.eat('/') {
            kinds::four(cursor, kinds::not_negative)?
        } else {
            across.clone()
        };
        let mut pairs = across.into_iter().zip(down);
        self.found.extend([
            Declared::TopLeftRadius(pairs.next()?),
            Declared::TopRightRadius(pairs.next()?),
            Declared::BottomRightRadius(pairs.next()?),
            Declared::BottomLeftRadius(pairs.next()?),
        ]);
        Some(())
    }

    fn slashed(&mut self, cursor: &mut Cursor<'_>) -> Option<()> {
        let mut lines = Vec::new();
        for property in self.longhands {
            if !lines.is_empty() && !cursor.eat('/') {
                break;
            }
            lines.push(*property);
            self.found.push(property.read(cursor)?);
        }
        let name_of = |found: &Declared| match found {
            Declared::GridRowStart(line) | Declared::GridColumnStart(line) => {
                line.name.clone().filter(|_| line.number == 0)
            }
            _ => None,
        };
        let first = self.found.first().and_then(name_of);
        let second = self.found.get(1).and_then(name_of);
        for property in self.longhands.iter().skip(lines.len()) {
            let name = match property {
                P::GridColumnStart | P::GridRowEnd => first.clone(),
                P::GridColumnEnd if lines.len() < 2 => first.clone(),
                P::GridColumnEnd => second.clone(),
                _ => continue,
            };
            let name = name.or_else(|| first.clone().filter(|_| self.longhands.len() == 2));
            let line = GridLine {
                name,
                ..GridLine::default()
            };
            self.found.push(match property {
                P::GridColumnStart => Declared::GridColumnStart(line),
                P::GridRowEnd => Declared::GridRowEnd(line),
                _ => Declared::GridColumnEnd(line),
            });
        }
        Some(())
    }

    fn font(&mut self, cursor: &mut Cursor<'_>) -> Option<()> {
        let system = [
            "caption",
            "icon",
            "menu",
            "message-box",
            "small-caption",
            "status-bar",
        ];
        if system.into_iter().any(|word| cursor.eat_word(word)) {
            let size = Amount::Plain(16.0, Unit::Px);
            self.found.push(Declared::FontSize(FontSize::Amount(size)));
            return Some(());
        }
        let size = loop {
            if let Some(size) = P::FontSize.read(cursor) {
                break size;
            }
            if cursor.eat_word("normal") {
                continue;
            }
            let found = self.one_of(&[P::FontStyle, P::Capitals, P::FontWeight], cursor);
            if found.is_none() {
                let width = cursor.word()?;
                (width.ends_with("condensed") || width.ends_with("expanded")).then_some(())?;
            }
        };
        self.found.push(size);
        if cursor.eat('/') {
            self.found.push(P::LineHeight.read(cursor)?);
        }
        self.found.push(P::FontFamily.read(cursor)?);
        Some(())
    }

    fn flex(&mut self, cursor: &mut Cursor<'_>) -> Option<()> {
        let (mut grow, mut shrink, mut basis) = (None, None, None);
        if cursor.eat_word("none") {
            (grow, shrink, basis) = (Some(0.0), Some(0.0), Some(Extent::Auto));
        } else {
            while !cursor.is_finished() {
                if grow.is_none()
                    && let Some(factor) = kinds::positive(cursor)
                {
                    grow = Some(factor);
                    shrink = kinds::positive(cursor);
                } else if basis.is_none()
                    && let Some(Declared::FlexBasis(found)) = P::FlexBasis.read(cursor)
                {
                    basis = Some(found);
                } else {
                    return None;
                }
            }
            if grow.is_none() && basis.is_none() {
                return None;
            }
        }
        let none = Extent::Length(Amount::Plain(0.0, Unit::Percent));
        self.found.extend([
            Declared::FlexGrow(grow.unwrap_or(1.0)),
            Declared::FlexShrink(shrink.unwrap_or(1.0)),
            Declared::FlexBasis(basis.unwrap_or(none)),
        ]);
        Some(())
    }

    fn list_style(&mut self, cursor: &mut Cursor<'_>) -> Option<()> {
        let mut nones = 0;
        while !cursor.is_finished() {
            if cursor.eat_word("none") {
                nones += 1;
            } else {
                self.one_of(self.longhands, cursor)?;
            }
        }
        let has_type = self
            .found
            .iter()
            .any(|found| found.property() == P::ListType);
        if nones > 0 && !has_type {
            self.found.push(Declared::ListType(kinds::Counting::None));
        }
        (nones <= 2).then_some(())
    }

    fn white_space(&mut self, cursor: &mut Cursor<'_>) -> Option<()> {
        let known = [
            ("normal", SpaceCollapse::Collapse, WrapMode::Wrap),
            ("nowrap", SpaceCollapse::Collapse, WrapMode::None),
            ("pre", SpaceCollapse::Preserve, WrapMode::None),
            ("pre-wrap", SpaceCollapse::Preserve, WrapMode::Wrap),
            ("pre-line", SpaceCollapse::PreserveBreaks, WrapMode::Wrap),
            ("break-spaces", SpaceCollapse::BreakSpaces, WrapMode::Wrap),
            ("-webkit-nowrap", SpaceCollapse::Collapse, WrapMode::None),
        ];
        for (word, collapse, wrap) in known {
            if cursor.eat_word(word) {
                self.found.push(Declared::SpaceCollapse(collapse));
                self.found.push(Declared::WrapMode(wrap));
                return Some(());
            }
        }
        self.any_order(self.longhands, cursor)
    }

    fn layers(&mut self, cursor: &mut Cursor<'_>) -> Option<()> {
        let mut layers = Vec::new();
        for mut part in cursor.by_commas() {
            let mut layer = Self {
                longhands: self.longhands,
                found: Vec::new(),
            };
            while !part.is_finished() {
                if part.eat_word("allow-discrete") || part.eat_word("normal") {
                    continue;
                }
                layer.item(&mut part)?;
            }
            layers.push(layer.found);
        }
        while cursor.solid().is_some() {}
        for property in self.longhands {
            let parts: Vec<Option<&Declared>> = layers
                .iter()
                .map(|layer| layer.iter().find(|found| found.property() == *property))
                .collect();
            if parts.iter().any(Option::is_some) {
                self.found.push(joined(*property, &parts)?);
            }
        }
        Some(())
    }

    fn item(&mut self, part: &mut Cursor<'_>) -> Option<()> {
        for property in self.longhands {
            if self.found.iter().any(|found| found.property() == *property) {
                continue;
            }
            let found = part.attempt(|part| {
                let start = part.place();
                property.read(&mut part.clone())?;
                let token = part.solid()?;
                if matches!(token, Token::Function(_)) {
                    let _ = part.inside('(');
                }
                let source = part.since(start);
                let mut only = Cursor::new(source);
                let found = property.read(&mut only)?;
                only.is_finished().then_some(found)
            });
            if let Some(found) = found {
                self.found.push(found);
                return Some(());
            }
        }
        None
    }

    fn background(&mut self, cursor: &mut Cursor<'_>) -> Option<()> {
        let mut layers = Vec::new();
        let parts: Vec<Cursor<'_>> = cursor.by_commas().collect();
        let last = parts.len().checked_sub(1)?;
        for (index, mut part) in parts.into_iter().enumerate() {
            let mut layer = Self {
                longhands: self.longhands,
                found: Vec::new(),
            };
            (!part.is_finished()).then_some(())?;
            let mut place = None;
            while !part.is_finished() {
                if place.is_none()
                    && let Some((across, down)) = kinds::place(&mut part)
                {
                    place = Some(());
                    layer.found.push(Declared::BackgroundX(Rc::from([across])));
                    layer.found.push(Declared::BackgroundY(Rc::from([down])));
                    if part.eat('/') {
                        let size = kinds::image_size(&mut part)?;
                        layer.found.push(Declared::BackgroundSize(Rc::from([size])));
                    }
                    continue;
                }
                let among = [
                    P::BackgroundImage,
                    P::BackgroundRepeat,
                    P::BackgroundAttachment,
                    P::BackgroundOrigin,
                    P::BackgroundClip,
                ];
                if layer.one_of(&among, &mut part).is_some() {
                    continue;
                }
                (index == last).then_some(())?;
                layer.one_of(&[P::BackgroundColor], &mut part)?;
            }
            layer.same_box();
            layers.push(layer.found);
        }
        while cursor.solid().is_some() {}
        for property in self.longhands {
            let parts: Vec<Option<&Declared>> = layers
                .iter()
                .map(|layer| layer.iter().find(|found| found.property() == *property))
                .collect();
            if *property == P::BackgroundColor {
                self.found.extend(parts.last()?.cloned());
            } else if parts.iter().any(Option::is_some) || parts.len() > 1 {
                self.found.push(joined(*property, &parts)?);
            }
        }
        Some(())
    }

    fn same_box(&mut self) {
        let clip = self
            .found
            .iter()
            .any(|found| found.property() == P::BackgroundClip);
        let origin = self.found.iter().find_map(|found| match found {
            Declared::BackgroundOrigin(origin) => Some(Rc::clone(origin)),
            _ => None,
        });
        if let Some(origin) = origin.filter(|_| !clip) {
            self.found.push(Declared::BackgroundClip(origin));
        }
    }

    fn grid_template(&mut self, cursor: &mut Cursor<'_>) -> Option<()> {
        if cursor.eat_word("none") {
            return Some(());
        }
        let mut ahead = *cursor;
        if let Some(rows) = P::GridRows.read(&mut ahead)
            && ahead.eat('/')
        {
            *cursor = ahead;
            self.found.push(rows);
            self.found.push(P::GridColumns.read(cursor)?);
            return Some(());
        }
        let mut areas = String::new();
        let mut rows = String::new();
        while !cursor.is_finished() && !cursor.eat('/') {
            cursor.skip_spaces();
            let start = cursor.place();
            match cursor.solid()? {
                Token::Text(_) => {
                    areas.push_str(cursor.since(start));
                    let mut ahead = *cursor;
                    ahead.skip_spaces();
                    let start = ahead.place();
                    if kinds::track(&mut ahead).is_some() {
                        rows.push_str(ahead.since(start));
                        *cursor = ahead;
                    } else {
                        rows.push_str("auto");
                    }
                }
                Token::Open('[') => {
                    let _ = cursor.inside('[');
                    rows.push_str(cursor.since(start));
                }
                _ => return None,
            }
            rows.push(' ');
        }
        self.found
            .push(P::GridAreas.read(&mut Cursor::new(&areas))?);
        self.found.push(P::GridRows.read(&mut Cursor::new(&rows))?);
        if !cursor.is_finished() {
            self.found.push(P::GridColumns.read(cursor)?);
        }
        Some(())
    }

    fn grid(&mut self, cursor: &mut Cursor<'_>) -> Option<()> {
        let start = *cursor;
        if self.grid_template(cursor).is_some() && cursor.is_finished() {
            return Some(());
        }
        self.found.clear();
        *cursor = start;
        let flow = |cursor: &mut Cursor<'_>| {
            let is_dense = cursor.eat_word("dense");
            cursor.eat_word("auto-flow").then_some(())?;
            Some(is_dense || cursor.eat_word("dense"))
        };
        if let Some(is_dense) = cursor.attempt(flow) {
            self.found.push(Declared::GridFlow(GridFlow {
                by_column: false,
                is_dense,
            }));
            self.found.extend(P::GridAutoRows.read(cursor));
            cursor.eat('/').then_some(())?;
            self.found.push(P::GridColumns.read(cursor)?);
            return Some(());
        }
        self.found.push(P::GridRows.read(cursor)?);
        cursor.eat('/').then_some(())?;
        let is_dense = cursor.attempt(flow)?;
        self.found.push(Declared::GridFlow(GridFlow {
            by_column: true,
            is_dense,
        }));
        self.found.extend(P::GridAutoColumns.read(cursor));
        Some(())
    }
}

fn joined(property: P, parts: &[Option<&Declared>]) -> Option<Declared> {
    macro_rules! join {
        ($($variant:ident $initial:expr;)*) => {
            match property {
                $(P::$variant => {
                    let mut items = Vec::new();
                    for part in parts {
                        match part {
                            Some(Declared::$variant(list)) => items.extend(list.iter().cloned()),
                            _ => items.push($initial),
                        }
                    }
                    Declared::$variant(items.into())
                })*
                _ => return None,
            }
        };
    }
    let ease = || kinds::easing(&mut Cursor::new("ease"));
    Some(join! {
        BackgroundImage kinds::Image::None;
        BackgroundX Amount::Plain(0.0, Unit::Percent);
        BackgroundY Amount::Plain(0.0, Unit::Percent);
        BackgroundSize kinds::ImageSize::Fixed(None, None);
        BackgroundRepeat (kinds::Repeating::Repeat, kinds::Repeating::Repeat);
        BackgroundAttachment kinds::Attachment::Scroll;
        BackgroundOrigin kinds::BoxPart::Padding;
        BackgroundClip kinds::BoxPart::Border;
        TransitionDuration 0.0;
        TransitionTiming ease()?;
        TransitionDelay 0.0;
        TransitionProperty Rc::from("all");
        AnimationDuration 0.0;
        AnimationTiming ease()?;
        AnimationDelay 0.0;
        AnimationCount 1.0;
        AnimationDirection kinds::PlayDirection::Normal;
        AnimationFill kinds::FillMode::None;
        AnimationState kinds::PlayState::Running;
        AnimationName None;
    })
}

#[must_use]
pub fn mirrored(declared: Declared) -> Declared {
    macro_rules! swap {
        ($($one:ident $two:ident,)*) => {
            match declared {
                $(Declared::$one(value) => Declared::$two(value),
                  Declared::$two(value) => Declared::$one(value),)*
                other => other,
            }
        };
    }
    swap! {
        MarginLeft MarginRight,
        PaddingLeft PaddingRight,
        Left Right,
        BorderLeftWidth BorderRightWidth,
        BorderLeftStyle BorderRightStyle,
        BorderLeftColor BorderRightColor,
        TopLeftRadius TopRightRadius,
        BottomLeftRadius BottomRightRadius,
    }
}

#[must_use]
pub fn color(text: &str) -> Option<Color> {
    let mut cursor = Cursor::new(text);
    Color::read(&mut cursor).filter(|_| cursor.is_finished())
}
