pub mod steps;

use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;

use choscormobile_ui::{Blending, Cap, Join, Matrix, Point, Rgba, Step, Stroke};

use crate::css::conditions::Surroundings;
use crate::css::kinds::{
    Blend, ClipPath, Display, FillRule, Filter, Image, LineCap, LineJoin, Overflow, Paint,
    TextAnchor, Visibility,
};
use crate::css::properties::Style;
use crate::css::selectors::Situation;
use crate::css::sheet::Sheet;
use crate::css::values::{Extent, Length};
use crate::dom::{AttributeSpace, Content, Document, Element, NodeId, Space};
use crate::layout::tree::Natural;
use crate::paint::shades;
use crate::style::{Origin, Rules, Styler, Styles, Wardrobe, Worn, plain_sheet};
use crate::xml;
use steps::{Numbers, shift, stretch, transform};

const DEEPEST: u16 = 48;
const MOST_ITEMS: usize = 20_000;
const MOST_STOPS: usize = 256;
const WIDTH: f32 = 300.0;
const HEIGHT: f32 = 150.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Spread {
    Line(Point, Point),
    Round(Point, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ink {
    Plain(Rgba),
    Blend {
        spread: Spread,
        place: Matrix,
        stops: Vec<(f32, Rgba)>,
    },
    Tiles {
        items: Vec<Item>,
        place: Matrix,
        tile: [f32; 4],
        opacity: f32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub steps: Rc<[Step]>,
    pub place: Matrix,
    pub fill: Option<(Ink, bool)>,
    pub stroke: Option<(Ink, Stroke)>,
    pub keeps_width: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub style: Rc<Style>,
    pub color: Rgba,
    pub at: (Option<f32>, Option<f32>),
    pub by: (f32, f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub items: Vec<Item>,
    pub opacity: f32,
    pub blending: Blending,
    pub blur: f32,
    pub cut: Option<Vec<Item>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Figure(Figure),
    Words(Matrix, Vec<Run>),
    Picture(Rc<str>, Matrix, [f32; 4], Fit),
    Group(Group),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub x: f32,
    pub y: f32,
    pub covers: bool,
    pub stretches: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub items: Vec<Item>,
    pub view: Option<[f32; 4]>,
    pub fit: Fit,
    pub natural: Natural,
}

#[derive(Clone, Copy, PartialEq)]
enum Use {
    Shown,
    Clip,
    Mask,
}

#[derive(Clone, Copy)]
struct At {
    place: Matrix,
    room: (f32, f32),
    depth: u16,
    purpose: Use,
}

pub type Dresser<'d> = dyn Fn(NodeId, Option<&Rc<Style>>) -> Option<Rc<Style>> + 'd;

pub type Sprites<'d> = dyn Fn(&str) -> Option<Rc<Sprite>> + 'd;

pub struct Sprite {
    document: Document,
    rules: Wardrobe,
    around: Surroundings,
}

pub struct Drawer<'d> {
    document: &'d Document,
    situation: &'d Situation,
    dresser: &'d Dresser<'d>,
    sprites: &'d Sprites<'d>,
    names: BTreeMap<&'d str, NodeId>,
    count: Cell<usize>,
}

impl Fit {
    fn read(text: Option<&str>) -> Self {
        let text = text.unwrap_or_default();
        let along = |least: &str, most: &str| {
            if text.contains(least) {
                0.0
            } else if text.contains(most) {
                1.0
            } else {
                0.5
            }
        };
        Self {
            x: along("xMin", "xMax"),
            y: along("YMin", "YMax"),
            covers: text.contains("slice"),
            stretches: text.contains("none"),
        }
    }

    #[must_use]
    pub fn place(&self, view: [f32; 4], room: [f32; 4]) -> Matrix {
        let [left, top, width, height] = view;
        if width <= 0.0 || height <= 0.0 {
            return stretch(0.0, 0.0);
        }
        let (mut across, mut down) = (room[2] / width, room[3] / height);
        if !self.stretches {
            let both = if self.covers {
                across.max(down)
            } else {
                across.min(down)
            };
            (across, down) = (both, both);
        }
        shift(
            room[0] + (room[2] - width * across) * self.x,
            room[1] + (room[3] - height * down) * self.y,
        )
        .after(&stretch(across, down))
        .after(&shift(-left, -top))
    }
}

fn view_of(element: &Element) -> Option<[f32; 4]> {
    let mut numbers = Numbers::new(element.attribute("viewBox")?);
    let view = [
        numbers.next()?,
        numbers.next()?,
        numbers.next()?,
        numbers.next()?,
    ];
    (view[2] >= 0.0 && view[3] >= 0.0).then_some(view)
}

fn length(text: &str, whole: f32, font: f32) -> Option<f32> {
    let text = text.trim();
    let end = text
        .find(|letter: char| {
            letter == '%' || letter.is_ascii_alphabetic() && !matches!(letter, 'e' | 'E')
        })
        .unwrap_or(text.len());
    let (number, unit) = text.split_at_checked(end)?;
    let (number, unit) = number
        .strip_suffix('e')
        .map_or((number, unit), |number| (number, "em"));
    let number: f32 = number.trim().parse().ok()?;
    let share = match unit {
        "" | "px" => 1.0,
        "%" => whole / 100.0,
        "em" | "m" => font,
        "rem" | "pc" => 16.0,
        "ex" | "ch" => font * 0.5,
        "pt" => 4.0 / 3.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 9.6 / 2.54,
        _ => return None,
    };
    let found = number * share;
    found.is_finite().then_some(found)
}

pub fn linked(element: &Element) -> Option<&str> {
    element.attribute("href").or_else(|| {
        let mut attributes = element.attributes.iter();
        attributes
            .find(|found| found.space == AttributeSpace::XLink && &*found.name == "href")
            .map(|found| &*found.value)
    })
}

fn target(element: &Element) -> Option<&str> {
    linked(element)?.trim().strip_prefix('#')
}

fn named(address: &str) -> &str {
    address.rsplit_once('#').map_or(address, |(_, name)| name)
}

#[must_use]
pub fn natural(element: &Element) -> Natural {
    let size = |name| {
        let text = element.attribute(name)?;
        (!text.contains('%')).then(|| length(text, 0.0, 16.0))?
    };
    let (width, height) = (size("width"), size("height"));
    let ratio = view_of(element)
        .map(|view| view[2] / view[3])
        .or_else(|| Some(width? / height?))
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0);
    Natural {
        width,
        height,
        ratio,
    }
}

const fn diagonal(room: (f32, f32)) -> f32 {
    f32::midpoint(room.0, room.1)
}

fn faded(color: Rgba, share: f32) -> Rgba {
    crate::paint::faded(color, share)
}

fn lit(color: Rgba) -> Rgba {
    let light = 0.2126 * f32::from(color.red)
        + 0.7152 * f32::from(color.green)
        + 0.0722 * f32::from(color.blue);
    faded(
        Rgba {
            red: 0,
            green: 0,
            blue: 0,
            ..color
        },
        light / 255.0,
    )
}

impl Ink {
    fn lit(self) -> Self {
        match self {
            Self::Plain(color) => Self::Plain(lit(color)),
            tiles @ Self::Tiles { .. } => tiles,
            Self::Blend {
                spread,
                place,
                stops,
            } => Self::Blend {
                spread,
                place,
                stops: stops
                    .into_iter()
                    .map(|(at, color)| (at, lit(color)))
                    .collect(),
            },
        }
    }

    const fn is_clear(&self) -> bool {
        matches!(self, Self::Plain(color) if color.alpha == 0)
    }
}

impl<'d> Drawer<'d> {
    #[must_use]
    pub fn new(
        document: &'d Document,
        situation: &'d Situation,
        dresser: &'d Dresser<'d>,
        sprites: &'d Sprites<'d>,
    ) -> Self {
        let mut names = BTreeMap::new();
        for id in document.deep(Document::ROOT) {
            if let Some(element) = document.element(id)
                && element.space == Space::Svg
                && let Some(name) = element.attribute("id")
            {
                names.entry(name).or_insert(id);
            }
        }
        Self {
            document,
            situation,
            dresser,
            sprites,
            names,
            count: Cell::new(0),
        }
    }

    pub fn draw(&self, id: NodeId, style: &Rc<Style>) -> Option<Drawing> {
        let element = self.document.element(id)?;
        let natural = natural(element);
        let view = view_of(element);
        let stated = |extent: &Extent<Length>| match extent {
            Extent::Length(length) => Some(length.at(0.0)).filter(|length| *length > 0.0),
            _ => None,
        };
        let shape = &style.shape;
        let room = view.map_or_else(
            || {
                (
                    stated(&shape.width).or(natural.width).unwrap_or(WIDTH),
                    stated(&shape.height).or(natural.height).unwrap_or(HEIGHT),
                )
            },
            |view| (view[2], view[3]),
        );
        self.count.set(0);
        let at = At {
            place: Matrix::SAME,
            room,
            depth: DEEPEST,
            purpose: Use::Shown,
        };
        Some(Drawing {
            items: self.inside(id, style, at),
            view,
            fit: Fit::read(element.attribute("preserveAspectRatio")),
            natural,
        })
    }

    fn inside(&self, id: NodeId, style: &Rc<Style>, at: At) -> Vec<Item> {
        let document = self.document;
        let mut items = Vec::new();
        for child in document.children(id) {
            self.node(child, style, at, &mut items);
        }
        items
    }

    fn node(&self, id: NodeId, parent: &Rc<Style>, at: At, out: &mut Vec<Item>) {
        let document = self.document;
        let Some(element) = document.element(id) else {
            return;
        };
        if element.space != Space::Svg || self.count.get() > MOST_ITEMS {
            return;
        }
        let Some(depth) = at.depth.checked_sub(1) else {
            return;
        };
        if matches!(
            &*element.name,
            "defs"
                | "symbol"
                | "clipPath"
                | "mask"
                | "linearGradient"
                | "radialGradient"
                | "pattern"
                | "marker"
                | "filter"
                | "style"
                | "title"
                | "desc"
                | "metadata"
                | "script"
                | "foreignObject"
        ) {
            return;
        }
        self.count.set(self.count.get() + 1);
        let Some(style) = (self.dresser)(id, Some(parent)) else {
            return;
        };
        if style.shape.display == Display::None {
            return;
        }
        let mut at = At { depth, ..at };
        if let Some(text) = element.attribute("transform")
            && &*element.name != "svg"
        {
            let origin = element.attribute("transform-origin").and_then(|text| {
                let mut sides = text.split_ascii_whitespace();
                let font = style.text.font_size;
                let x = length(sides.next()?, at.room.0, font)?;
                Some((x, length(sides.next()?, at.room.1, font)?))
            });
            let (x, y) = origin.unwrap_or((0.0, 0.0));
            at.place = at
                .place
                .after(&shift(x, y))
                .after(&transform(text))
                .after(&shift(-x, -y));
        }
        if shades::transforms(&style) {
            at.place = at.place.after(&shades::within(&style, at.room));
        }
        let mut items = Vec::new();
        match &*element.name {
            "g" | "a" | "switch" => items = self.inside(id, &style, at),
            "svg" => {
                let area = self.area(element, &style, at.room);
                items.extend(self.nested(id, area, &style, at));
            }
            "use" => self.used(id, element, &style, at, &mut items),
            "text" => {
                let mut runs = Vec::new();
                self.words(id, &style, at, &mut runs);
                if !runs.is_empty() {
                    items.push(Item::Words(at.place, runs));
                }
            }
            "image" => {
                if let Some(address) = self.situation.sources.get(&id) {
                    let area = self.area(element, &style, at.room);
                    let fit = Fit::read(element.attribute("preserveAspectRatio"));
                    items.push(Item::Picture(Rc::clone(address), at.place, area, fit));
                }
            }
            _ => {
                let steps = self.outline(element, &style, at.room);
                if !steps.is_empty() {
                    items.extend(self.figure(element, steps, &style, at));
                }
            }
        }
        self.grouped(&style, at, items, out);
    }

    fn area(&self, element: &Element, style: &Style, room: (f32, f32)) -> [f32; 4] {
        let size = |name, whole| self.measure(element, name, whole, style);
        [
            size("x", room.0).unwrap_or(0.0),
            size("y", room.1).unwrap_or(0.0),
            size("width", room.0).unwrap_or(room.0),
            size("height", room.1).unwrap_or(room.1),
        ]
    }

    #[expect(clippy::unused_self)]
    fn measure(&self, element: &Element, name: &str, whole: f32, style: &Style) -> Option<f32> {
        length(element.attribute(name)?, whole, style.text.font_size)
    }

    fn nested(&self, source: NodeId, area: [f32; 4], style: &Rc<Style>, at: At) -> Option<Item> {
        let element = self.document.element(source)?;
        let view = view_of(element);
        let fit = Fit::read(element.attribute("preserveAspectRatio"));
        let inner = view.map_or_else(|| shift(area[0], area[1]), |view| fit.place(view, area));
        let room = view.map_or((area[2], area[3]), |view| (view[2], view[3]));
        let items = self.inside(
            source,
            style,
            At {
                place: at.place.after(&inner),
                room,
                ..at
            },
        );
        let hides = style.shape.overflow_x != Overflow::Visible;
        let cut = hides.then(|| {
            let corner = Point {
                x: area[0],
                y: area[1],
            };
            let steps = steps::rectangle(corner, area[2], area[3], (0.0, 0.0));
            alloc::vec![solid(steps.into(), at.place, false)]
        });
        if items.is_empty() {
            return None;
        }
        Some(Item::Group(Group {
            items,
            opacity: 1.0,
            blending: Blending::Normal,
            blur: 0.0,
            cut,
        }))
    }

    fn used(
        &self,
        id: NodeId,
        element: &Element,
        style: &Rc<Style>,
        at: At,
        items: &mut Vec<Item>,
    ) {
        let size = |name, whole| {
            self.measure(element, name, whole, style)
                .unwrap_or_default()
        };
        let moved = At {
            place: at
                .place
                .after(&shift(size("x", at.room.0), size("y", at.room.1))),
            ..at
        };
        let sides = [("width", at.room.0), ("height", at.room.1)]
            .map(|(name, whole)| self.measure(element, name, whole, style));
        if let Some(name) = target(element) {
            self.copied(name, sides, style, moved, items);
        } else if let Some(address) = self.situation.sources.get(&id)
            && let Some((file, name)) = address.split_once('#')
            && let Some(sprite) = (self.sprites)(file)
        {
            items.extend(sprite.part(name, sides, style, moved));
        }
    }

    fn copied(
        &self,
        name: &str,
        sides: [Option<f32>; 2],
        style: &Rc<Style>,
        moved: At,
        items: &mut Vec<Item>,
    ) {
        let Some(found) = self.names.get(name).copied() else {
            return;
        };
        let Some(source) = self.document.element(found) else {
            return;
        };
        if matches!(&*source.name, "symbol" | "svg") {
            let Some(inner) = (self.dresser)(found, Some(style)) else {
                return;
            };
            if inner.shape.display == Display::None {
                return;
            }
            let side = |stated: Option<f32>, name, whole| {
                stated
                    .or_else(|| self.measure(source, name, whole, style))
                    .unwrap_or(whole)
            };
            let area = [
                0.0,
                0.0,
                side(sides[0], "width", moved.room.0),
                side(sides[1], "height", moved.room.1),
            ];
            items.extend(self.nested(found, area, &inner, moved));
        } else {
            self.node(found, style, moved, items);
        }
    }

    fn outline(&self, element: &Element, style: &Style, room: (f32, f32)) -> Vec<Step> {
        let size = |name, whole| self.measure(element, name, whole, style);
        let point = |x, y| Point {
            x: size(x, room.0).unwrap_or(0.0),
            y: size(y, room.1).unwrap_or(0.0),
        };
        match &*element.name {
            "path" => steps::path(element.attribute("d").unwrap_or_default()),
            "polygon" | "polyline" => steps::points(
                element.attribute("points").unwrap_or_default(),
                &*element.name == "polygon",
            ),
            "line" => alloc::vec![Step::Move(point("x1", "y1")), Step::Line(point("x2", "y2"))],
            "circle" => {
                let radius = size("r", diagonal(room)).unwrap_or(0.0);
                steps::oval(point("cx", "cy"), radius, radius)
            }
            "ellipse" => {
                let (across, down) = (size("rx", room.0), size("ry", room.1));
                let across_or = across.or(down).unwrap_or(0.0);
                let down_or = down.or(across).unwrap_or(0.0);
                steps::oval(point("cx", "cy"), across_or, down_or)
            }
            "rect" => {
                let (across, down) = (size("rx", room.0), size("ry", room.1));
                let radii = (
                    across.or(down).unwrap_or(0.0).max(0.0),
                    down.or(across).unwrap_or(0.0).max(0.0),
                );
                steps::rectangle(
                    point("x", "y"),
                    size("width", room.0).unwrap_or(0.0),
                    size("height", room.1).unwrap_or(0.0),
                    radii,
                )
            }
            _ => Vec::new(),
        }
    }

    fn figure(
        &self,
        element: &Element,
        steps: Vec<Step>,
        style: &Rc<Style>,
        at: At,
    ) -> Option<Item> {
        if style.text.visibility != Visibility::Visible {
            return None;
        }
        let text = &style.text;
        if at.purpose == Use::Clip {
            let is_even = text.clip_rule == FillRule::EvenOdd;
            return Some(solid(steps.into(), at.place, is_even));
        }
        let ink = |paint: &Paint<Rgba>, share: f32| {
            let ink = match paint {
                Paint::None | Paint::Context => return None,
                Paint::Color(color) => Ink::Plain(faded(*color, share)),
                Paint::Address(address, other) => self
                    .blend(named(address), &steps, style, at, share)
                    .or_else(|| other.map(|color| Ink::Plain(faded(color, share))))?,
            };
            let ink = if at.purpose == Use::Mask {
                ink.lit()
            } else {
                ink
            };
            (!ink.is_clear()).then_some(ink)
        };
        let fill = ink(&text.fill, text.fill_opacity);
        let fill = fill
            .filter(|_| &*element.name != "line")
            .map(|ink| (ink, text.fill_rule == FillRule::EvenOdd));
        let whole = diagonal(at.room);
        let width = text.stroke_width.at(whole);
        let stroke = ink(&text.stroke, text.stroke_opacity).filter(|_| width > 0.0);
        let stroke = stroke.map(|ink| {
            let mut dashes: Vec<f32> = text
                .stroke_dashes
                .iter()
                .map(|dash| dash.at(whole).max(0.0))
                .collect();
            if dashes.len() % 2 == 1 {
                dashes.extend_from_within(..);
            }
            let stroke = Stroke {
                width,
                cap: match text.stroke_cap {
                    LineCap::Butt => Cap::Butt,
                    LineCap::Round => Cap::Round,
                    LineCap::Square => Cap::Square,
                },
                join: match text.stroke_join {
                    LineJoin::Miter => Join::Miter,
                    LineJoin::Round => Join::Round,
                    LineJoin::Bevel => Join::Bevel,
                },
                miter: text.stroke_miter,
                dashes,
                phase: text.stroke_shift.at(whole),
            };
            (ink, stroke)
        });
        if fill.is_none() && stroke.is_none() {
            return None;
        }
        Some(Item::Figure(Figure {
            steps: steps.into(),
            place: at.place,
            fill,
            stroke,
            keeps_width: element.attribute("vector-effect") == Some("non-scaling-stroke"),
        }))
    }

    fn blend(
        &self,
        name: &str,
        steps: &[Step],
        style: &Rc<Style>,
        at: At,
        share: f32,
    ) -> Option<Ink> {
        let mut chain: Vec<NodeId> = Vec::new();
        let mut next = self.names.get(name).copied();
        while let Some(id) = next
            && !chain.contains(&id)
        {
            let element = self.document.element(id)?;
            if !matches!(
                &*element.name,
                "linearGradient" | "radialGradient" | "pattern"
            ) {
                break;
            }
            chain.push(id);
            next = target(element).and_then(|name| self.names.get(name).copied());
        }
        let own = self.document.element(*chain.first()?)?;
        let stated = |name: &str| {
            chain
                .iter()
                .filter_map(|id| self.document.element(*id))
                .find_map(|element| element.attribute(name))
        };
        if &*own.name == "pattern" {
            return self.tiles(&chain, &stated, steps, style, at, share);
        }
        let colors = self.stops(&chain, share);
        let Some(last) = colors.last() else {
            return Some(Ink::Plain(Rgba::CLEAR));
        };
        let is_fixed = stated("gradientUnits") == Some("userSpaceOnUse");
        let (room, mut place) = if is_fixed {
            (at.room, at.place)
        } else {
            let [x, y, width, height] = steps::bounds(steps);
            if width <= 0.0 || height <= 0.0 {
                return Some(Ink::Plain(last.1));
            }
            let over = shift(x, y).after(&stretch(width, height));
            ((1.0, 1.0), at.place.after(&over))
        };
        if let Some(text) = stated("gradientTransform") {
            place = place.after(&transform(text));
        }
        place.inverse()?;
        let size = |name, whole: f32, plain: f32| {
            stated(name)
                .and_then(|text| length(text, whole, style.text.font_size))
                .unwrap_or(plain * whole)
        };
        let spread = if &*own.name == "linearGradient" {
            let from = Point {
                x: size("x1", room.0, 0.0),
                y: size("y1", room.1, 0.0),
            };
            let to = Point {
                x: size("x2", room.0, 1.0),
                y: size("y2", room.1, 0.0),
            };
            if from == to {
                return Some(Ink::Plain(last.1));
            }
            Spread::Line(from, to)
        } else {
            let center = Point {
                x: size("cx", room.0, 0.5),
                y: size("cy", room.1, 0.5),
            };
            let radius = size("r", diagonal(room), 0.5);
            if radius <= 0.0 {
                return Some(Ink::Plain(last.1));
            }
            Spread::Round(center, radius)
        };
        Some(Ink::Blend {
            spread,
            place,
            stops: colors,
        })
    }

    fn tiles<'a>(
        &self,
        chain: &[NodeId],
        stated: &dyn Fn(&str) -> Option<&'a str>,
        steps: &[Step],
        style: &Rc<Style>,
        at: At,
        share: f32,
    ) -> Option<Ink> {
        let depth = at.depth.checked_sub(4)?;
        let [x, y, width, height] = steps::bounds(steps);
        let over = shift(x, y).after(&stretch(width, height));
        let is_fixed = stated("patternUnits") == Some("userSpaceOnUse");
        let room = if is_fixed { at.room } else { (1.0, 1.0) };
        let size = |name, whole| {
            let text = stated(name)?;
            length(text, whole, style.text.font_size)
        };
        let mut tile = [
            size("x", room.0).unwrap_or(0.0),
            size("y", room.1).unwrap_or(0.0),
            size("width", room.0).unwrap_or(0.0),
            size("height", room.1).unwrap_or(0.0),
        ];
        if !is_fixed {
            tile = [
                x + tile[0] * width,
                y + tile[1] * height,
                tile[2] * width,
                tile[3] * height,
            ];
        }
        if tile[2] <= 0.0 || tile[3] <= 0.0 {
            return Some(Ink::Plain(Rgba::CLEAR));
        }
        let source = chain.iter().copied().find(|id| {
            self.document
                .children(*id)
                .any(|child| self.document.element(child).is_some())
        })?;
        let holder = chain
            .iter()
            .filter_map(|id| self.document.element(*id))
            .find(|element| element.attribute("viewBox").is_some());
        let inner = if let Some(view) = holder.and_then(view_of) {
            Fit::read(stated("preserveAspectRatio")).place(view, tile)
        } else if stated("patternContentUnits") == Some("objectBoundingBox") {
            shift(tile[0] - x, tile[1] - y).after(&over)
        } else {
            shift(tile[0], tile[1])
        };
        let own = (self.dresser)(source, None)?;
        let items = self.inside(
            source,
            &own,
            At {
                place: inner,
                depth,
                ..at
            },
        );
        let turned = stated("patternTransform").map_or(Matrix::SAME, transform);
        Some(Ink::Tiles {
            items,
            place: at.place.after(&turned),
            tile,
            opacity: share,
        })
    }

    fn stops(&self, chain: &[NodeId], share: f32) -> Vec<(f32, Rgba)> {
        let is_stop = |id: &NodeId| {
            let element = self.document.element(*id);
            element.is_some_and(|element| &*element.name == "stop")
        };
        let mut largest = 0.0_f32;
        let mut found = Vec::new();
        for id in chain {
            for stop in self.document.children(*id).filter(is_stop) {
                let Some(element) = self.document.element(stop) else {
                    continue;
                };
                let Some(own) = (self.dresser)(stop, None) else {
                    continue;
                };
                let place = element
                    .attribute("offset")
                    .and_then(|text| length(text, 1.0, 1.0));
                largest = largest.max(place.unwrap_or(0.0).clamp(0.0, 1.0));
                let color = own.paint.stop_color;
                found.push((largest, faded(color, own.paint.stop_opacity * share)));
                if found.len() >= MOST_STOPS {
                    return found;
                }
            }
            if !found.is_empty() {
                break;
            }
        }
        found
    }

    fn words(&self, id: NodeId, style: &Rc<Style>, at: At, runs: &mut Vec<Run>) {
        let document = self.document;
        let Some(element) = document.element(id) else {
            return;
        };
        let size = |name, whole| self.measure(element, name, whole, style);
        let mut start = (size("x", at.room.0), size("y", at.room.1));
        let mut by = (
            size("dx", at.room.0).unwrap_or(0.0),
            size("dy", at.room.1).unwrap_or(0.0),
        );
        for child in document.children(id) {
            match &document.node(child).content {
                Content::Text(text) => {
                    let mut plain = String::new();
                    for letter in text.chars() {
                        let letter = if letter.is_ascii_whitespace() {
                            ' '
                        } else {
                            letter
                        };
                        let last = plain.chars().last().or_else(|| {
                            runs.last().map_or(Some(' '), |run| run.text.chars().last())
                        });
                        if letter != ' ' || last != Some(' ') {
                            plain.push(letter);
                        }
                    }
                    if plain.is_empty() || runs.len() > MOST_ITEMS {
                        continue;
                    }
                    let color = match &style.text.fill {
                        Paint::Color(color) => *color,
                        Paint::Address(_, other) => other.unwrap_or(style.text.color),
                        _ => Rgba::CLEAR,
                    };
                    let color = faded(color, style.text.fill_opacity);
                    let is_shown = style.text.visibility == Visibility::Visible;
                    let color = match at.purpose {
                        _ if !is_shown => Rgba::CLEAR,
                        Use::Shown => color,
                        Use::Clip => BLACK,
                        Use::Mask => lit(color),
                    };
                    runs.push(Run {
                        text: plain,
                        style: Rc::clone(style),
                        color,
                        at: core::mem::take(&mut start),
                        by: core::mem::take(&mut by),
                    });
                }
                Content::Element(inner) if matches!(&*inner.name, "tspan" | "a" | "textPath") => {
                    let Some(depth) = at.depth.checked_sub(1) else {
                        continue;
                    };
                    let Some(own) = (self.dresser)(child, Some(style)) else {
                        continue;
                    };
                    if own.shape.display == Display::None {
                        continue;
                    }
                    let before = runs.len();
                    self.words(child, &own, At { depth, ..at }, runs);
                    if let Some(run) = runs.get_mut(before) {
                        run.at = (run.at.0.or(start.0), run.at.1.or(start.1));
                        run.by = (run.by.0 + by.0, run.by.1 + by.1);
                        (start, by) = ((None, None), (0.0, 0.0));
                    }
                }
                _ => {}
            }
        }
    }

    fn grouped(&self, style: &Rc<Style>, at: At, items: Vec<Item>, out: &mut Vec<Item>) {
        if items.is_empty() {
            return;
        }
        let effects = &style.effects;
        let blur = effects.filter.iter().find_map(|filter| match filter {
            Filter::Blur(length) => Some(*length),
            _ => None,
        });
        let blur = blur.unwrap_or(0.0);
        let clip = match &effects.clip_path {
            ClipPath::Address(address) => self.cut(named(address), at, &items, Use::Clip),
            _ => None,
        };
        let mask = effects.mask_image.iter().find_map(|image| match image {
            Image::Address(address) => Some(Rc::clone(address)),
            _ => None,
        });
        let mask = mask.and_then(|name| self.cut(named(&name), at, &items, Use::Mask));
        let opacity = style.paint.opacity;
        let blending = shades::blending(effects.mix_blend);
        let is_plain = opacity >= 1.0
            && blur <= 0.0
            && effects.mix_blend == Blend::Normal
            && clip.is_none()
            && mask.is_none();
        if is_plain {
            out.extend(items);
            return;
        }
        let (first, second) = match (clip, mask) {
            (Some(clip), Some(mask)) => (Some(clip), Some(mask)),
            (clip, mask) => (None, clip.or(mask)),
        };
        let mut items = items;
        if first.is_some() {
            items = alloc::vec![Item::Group(Group {
                items,
                opacity: 1.0,
                blending: Blending::Normal,
                blur: 0.0,
                cut: first,
            })];
        }
        out.push(Item::Group(Group {
            items,
            opacity,
            blending,
            blur,
            cut: second,
        }));
    }

    fn cut(&self, name: &str, at: At, items: &[Item], purpose: Use) -> Option<Vec<Item>> {
        let id = self.names.get(name).copied()?;
        let element = self.document.element(id)?;
        let (wanted, units) = if purpose == Use::Clip {
            ("clipPath", "clipPathUnits")
        } else {
            ("mask", "maskContentUnits")
        };
        if &*element.name != wanted {
            return None;
        }
        let depth = at.depth.checked_sub(1)?;
        let mut place = at.place;
        if element.attribute(units) == Some("objectBoundingBox")
            && let [Item::Figure(figure)] = items
        {
            let [x, y, width, height] = steps::bounds(&figure.steps);
            place = place.after(&shift(x, y)).after(&stretch(width, height));
        }
        if let Some(text) = element.attribute("transform") {
            place = place.after(&transform(text));
        }
        let own = (self.dresser)(id, None)?;
        let is_alpha = element
            .attribute("style")
            .or_else(|| element.attribute("mask-type"))
            .is_some_and(|text| text.contains("alpha"));
        let purpose = if is_alpha { Use::Shown } else { purpose };
        Some(self.inside(
            id,
            &own,
            At {
                place,
                depth,
                purpose,
                ..at
            },
        ))
    }
}

impl Sprite {
    #[must_use]
    pub fn read(text: &str, around: Surroundings) -> Self {
        let document = xml::parse(text);
        let mut worn = alloc::vec![plain_sheet()];
        for id in document.descendants(Document::ROOT) {
            let element = document.element(id);
            if element.is_some_and(|element| &*element.name == "style") {
                worn.push(Worn {
                    origin: Origin::Author,
                    sheet: Rc::new(Sheet::read(&document.text(id))),
                    media: Rc::from(""),
                    layer: None,
                });
            }
        }
        let rules = Wardrobe {
            main: Rules::new(&worn, &around),
            ..Wardrobe::default()
        };
        Self {
            document,
            rules,
            around,
        }
    }

    fn with<T>(&self, act: impl FnOnce(&Drawer<'_>, &Styler<'_>) -> T) -> T {
        let situation = Situation::default();
        let containers = BTreeMap::new();
        let styler = Styler::new(
            &self.document,
            &self.rules,
            &situation,
            self.around,
            &containers,
        );
        let none = Styles::default();
        let dresser = |id, parent: Option<&Rc<Style>>| styler.under(id, parent, &none);
        let drawer = Drawer::new(&self.document, &situation, &dresser, &|_| None);
        act(&drawer, &styler)
    }

    fn part(&self, name: &str, sides: [Option<f32>; 2], style: &Rc<Style>, at: At) -> Vec<Item> {
        self.with(|drawer, _| {
            let mut items = Vec::new();
            drawer.copied(name, sides, style, at, &mut items);
            items
        })
    }

    #[must_use]
    pub fn whole(&self) -> Option<Drawing> {
        let root = self.document.children(Document::ROOT).find(|id| {
            let element = self.document.element(*id);
            element.is_some_and(|element| &*element.name == "svg")
        })?;
        self.with(|drawer, styler| {
            let style = styler.all().of(root).cloned()?;
            drawer.draw(root, &style)
        })
    }
}

const BLACK: Rgba = Rgba::from_hex(0xFF00_0000);

const fn solid(steps: Rc<[Step]>, place: Matrix, is_even: bool) -> Item {
    Item::Figure(Figure {
        steps,
        place,
        fill: Some((Ink::Plain(BLACK), is_even)),
        stroke: None,
        keeps_width: false,
    })
}

#[must_use]
pub fn anchor(style: &Style) -> f32 {
    match style.text.text_anchor {
        TextAnchor::Start => 0.0,
        TextAnchor::Middle => 0.5,
        TextAnchor::End => 1.0,
    }
}
