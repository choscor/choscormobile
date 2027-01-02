use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::Cell;
use core::ops::Range;

use crate::bend::{Bend, Matrix};
use crate::color::{Color, Rgba, Theme};
use crate::comfort::Comfort;
use crate::drawing::Stroke;
use crate::effect::{Blending, Effects, Finish, blur_reach};
use crate::frame::{WORK, measuring_cost};
use crate::geometry::{Insets, PixelRect, Point, Rect, Size};
use crate::icon::Icon;
use crate::motion::{Content, Look, Motion, Seen, Sight, Timing, child_id};
use crate::num::{ceil, cosine, count_to_f32, floor, index, round, sine, to_f32};
use crate::paint::{Blend, Gradient, Pattern};
use crate::path::Path;
use crate::picture::Picture;
use crate::scene::{Card, Clip, Edges, Mark, Passage, Scene, Shape, Target, Use};
use crate::spoken::{Speech, finish};
use crate::text::{Span, TextBlock, Typesetter, Typography, Words};
use crate::view::{
    Align, Aspect, Axis, Columns, Cut, Facing, Field, Fit, Font, Hand, Hit, Key, Kind, Layer,
    Letters, Limits, Material, Shadow, Shown, Spills, Stick, Style, TouchUse, View, Weight,
    Writing,
};

use crate::wire::FIRST_SYSTEM_KEY;

pub const FIRST_GRIP: u32 = FIRST_SYSTEM_KEY + 0x11_0100;
const FIRST_WRITING: u32 = FIRST_SYSTEM_KEY | 1 << 30;
const GRIP: f32 = 12.0;
const FROST: f32 = 16.0;
const ENDLESS: f32 = 1_000_000_000.0;
const ICON_SHARE: f32 = 1.25;
const CARET_WIDTH: f32 = 2.0;
const BULLET: &str = "•";
const FIRST_LAYER: usize = 1 << 41;
pub const FURTHEST_PULL: f32 = 120.0;
const UPRIGHT: Point = Point { x: 1.0, y: 0.0 };
const MOST_COLUMNS: f32 = 1000.0;
const SMALL_SHAPE: f32 = 10.0;
const LARGEST_MASK: f32 = 400.0;
const NAMED: u64 = 1 << 40;
const ROUNDING: f32 = 0.01;
const LIMITLESS: Rect = Rect {
    origin: Point {
        x: -ENDLESS,
        y: -ENDLESS,
    },
    size: Size {
        width: 2.0 * ENDLESS,
        height: 2.0 * ENDLESS,
    },
};

#[derive(Clone, Copy)]
struct Inherited {
    font: Font,
    weight: Option<Weight>,
    color: Color,
    text_align: Align,
    line_limit: Option<u32>,
    opacity: f32,
    full: f32,
    disabled: bool,
    is_mirrored: bool,
    theme: Option<Theme>,
    tint: Option<Color>,
    text_scale: f32,
    comfort: Comfort,
    writing: Writing,
}

#[derive(Clone, Copy)]
struct Place {
    area: Rect,
    visible: Rect,
    reach: Rect,
    map: Map,
    rest: Map,
    id: u64,
    origin: Point,
    animate: Option<Timing>,
    clip: Option<Clip>,
    inherited: Inherited,
}

#[derive(Clone, Copy, PartialEq)]
struct Map {
    zoom: f32,
    degrees: f32,
    turn: Point,
    shift: Point,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Focus {
    pub key: Key,
    pub caret: usize,
    pub anchor: usize,
}

impl Focus {
    pub const fn at(key: Key, caret: usize) -> Self {
        Self {
            key,
            caret,
            anchor: caret,
        }
    }

    pub fn range(self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
}

pub struct Layout<'a> {
    pub type_setter: &'a Typesetter,
    pub theme: Theme,
    pub scale: f32,
    pub text_scale: f32,
    pub comfort: Comfort,
    pub seek: Option<u32>,
    pub moving: Option<Key>,
    pub scrolled: &'a BTreeMap<Key, f32>,
    pub focus: Option<Focus>,
    pub picked: Option<Focus>,
    pub motion: &'a Motion,
    pub pictures: &'a BTreeMap<String, Picture>,
    pub work: Cell<usize>,
}

impl Axis {
    pub const fn main(self, size: Size) -> f32 {
        match self {
            Self::Across => size.width,
            Self::Down => size.height,
        }
    }

    const fn cross(self, size: Size) -> f32 {
        match self {
            Self::Across => size.height,
            Self::Down => size.width,
        }
    }

    const fn size(self, main: f32, cross: f32) -> Size {
        match self {
            Self::Across => Size {
                width: main,
                height: cross,
            },
            Self::Down => Size {
                width: cross,
                height: main,
            },
        }
    }

    const fn main_share(self, align: Align) -> f32 {
        match self {
            Self::Across => align.across(),
            Self::Down => align.down(),
        }
    }

    const fn cross_share(self, align: Align) -> f32 {
        match self {
            Self::Across => align.down(),
            Self::Down => align.across(),
        }
    }
}

impl Map {
    const SAME: Self = Self {
        zoom: 1.0,
        degrees: 0.0,
        turn: UPRIGHT,
        shift: Point { x: 0.0, y: 0.0 },
    };

    fn is_upright(self) -> bool {
        self.turn == UPRIGHT
    }

    fn point(self, point: Point) -> Point {
        let turned = turned(point, self.turn);
        Point {
            x: turned.x * self.zoom + self.shift.x,
            y: turned.y * self.zoom + self.shift.y,
        }
    }

    fn rect(self, rect: Rect) -> Rect {
        let Size { width, height } = rect.size;
        if self.is_upright() {
            return Rect {
                origin: self.point(rect.origin),
                size: Size {
                    width: width * self.zoom,
                    height: height * self.zoom,
                },
            };
        }
        let corners = [(0.0, 0.0), (width, 0.0), (0.0, height), (width, height)].map(|(x, y)| {
            self.point(Point {
                x: rect.origin.x + x,
                y: rect.origin.y + y,
            })
        });
        let least = |pick: fn(&Point) -> f32| corners.iter().map(pick).fold(f32::MAX, f32::min);
        let most = |pick: fn(&Point) -> f32| corners.iter().map(pick).fold(f32::MIN, f32::max);
        let origin = Point {
            x: least(|point| point.x),
            y: least(|point| point.y),
        };
        Rect {
            origin,
            size: Size {
                width: most(|point| point.x) - origin.x,
                height: most(|point| point.y) - origin.y,
            },
        }
    }

    fn bend(self, area: Rect, bend: &Bend) -> Option<(Matrix, Matrix)> {
        let Point { x, y } = self.turn;
        let Point { x: right, y: down } = self.point(area.origin);
        let here = Matrix([
            [x * self.zoom, -y * self.zoom, right],
            [y * self.zoom, x * self.zoom, down],
            [0.0, 0.0, 1.0],
        ]);
        let matrix = bend.matrix(area.size);
        let back = matrix.inverse()?;
        Some((matrix.seen_from(&here)?, back.seen_from(&here)?))
    }

    fn inside(self, area: Rect, look: &Look, drift: Point) -> Self {
        let center = Point {
            x: area.origin.x + look.size.width * 0.5,
            y: area.origin.y + look.size.height * 0.5,
        };
        let turn = if look.turn.abs() > 0.0 {
            Point {
                x: cosine(look.turn),
                y: sine(look.turn),
            }
        } else {
            UPRIGHT
        };
        let moved = turned(center, turn);
        Self {
            zoom: self.zoom * look.zoom,
            degrees: self.degrees + look.turn,
            turn: turned(self.turn, turn),
            shift: self.point(Point {
                x: drift.x + look.shift.x + center.x - moved.x * look.zoom,
                y: drift.y + look.shift.y + center.y - moved.y * look.zoom,
            }),
        }
    }
}

fn turned(point: Point, turn: Point) -> Point {
    Point {
        x: point.x * turn.x - point.y * turn.y,
        y: point.x * turn.y + point.y * turn.x,
    }
}

impl Limits {
    fn apply(self, natural: f32, offer: f32) -> f32 {
        let size = match self.largest {
            Some(largest) if offer < ENDLESS => offer.min(largest),
            Some(largest) => natural.min(largest),
            None => natural,
        };
        size.max(self.smallest)
    }

    fn offer(self, offer: f32) -> f32 {
        self.largest
            .map_or(offer, |largest| offer.min(largest))
            .max(self.smallest)
    }
}

impl Inherited {
    const BASE: Self = Self {
        font: Font::Body,
        weight: None,
        color: Color::Text,
        text_align: Align::Leading,
        line_limit: None,
        opacity: 1.0,
        full: 1.0,
        disabled: false,
        is_mirrored: false,
        theme: None,
        tint: None,
        text_scale: 1.0,
        comfort: Comfort::NONE,
        writing: Writing::PLAIN,
    };

    fn with(self, style: &Style) -> Self {
        Self {
            font: style.font.unwrap_or(self.font),
            weight: style.weight.or(self.weight),
            color: style.color.unwrap_or(self.color),
            text_align: style.text_align.unwrap_or(self.text_align),
            line_limit: style.line_limit.or(self.line_limit),
            opacity: self.opacity * style.opacity.unwrap_or(1.0),
            full: self.full * style.opacity.unwrap_or(1.0),
            disabled: self.disabled || style.disabled || style.touch.includes(TouchUse::UNTOUCHED),
            is_mirrored: style.is_mirrored.unwrap_or(self.is_mirrored),
            theme: style.theme.or(self.theme),
            tint: style.tint.or(self.tint),
            text_scale: match style.text_sizes {
                Some((least, most)) => self.text_scale.max(least).min(most.max(least)),
                None => self.text_scale,
            },
            comfort: self.comfort,
            writing: style.writing.inside(self.writing),
        }
    }

    const fn points(self) -> f32 {
        self.font.points() * self.text_scale
    }

    const fn hand_weight(self) -> Weight {
        self.comfort.weight(match self.weight {
            Some(weight) => weight,
            None => self.font.weight(),
        })
    }

    fn typography(self) -> Typography {
        Typography {
            points: self.points(),
            hand: Hand {
                weight: self.hand_weight(),
                is_slanted: self.writing.slanted.unwrap_or(false),
            },
            leading_share: if self.is_mirrored {
                1.0 - self.text_align.across()
            } else {
                self.text_align.across()
            },
            line_limit: self.line_limit,
            line_gap: self.writing.line_gap.unwrap_or(0.0),
            letter_gap: self.writing.letter_gap.unwrap_or(0.0),
            cut: self.writing.cut.unwrap_or_default(),
            even_digits: self.writing.even_digits.unwrap_or(false),
        }
    }

    const fn sided(&self, insets: Insets) -> Insets {
        if self.is_mirrored {
            Insets {
                leading: insets.trailing,
                trailing: insets.leading,
                ..insets
            }
        } else {
            insets
        }
    }

    fn seat(&self, area: Rect, room: Rect) -> Rect {
        if !self.is_mirrored {
            return area;
        }
        let right = room.origin.x + room.size.width;
        Rect {
            origin: Point {
                x: room.origin.x + right - area.origin.x - area.size.width,
                ..area.origin
            },
            ..area
        }
    }

    fn corners(&self, style: &Style) -> Option<[f32; 4]> {
        let corners = **style.corners.as_ref()?;
        let [first, second, third, fourth] = corners;
        Some(if self.is_mirrored {
            [second, first, fourth, third]
        } else {
            corners
        })
    }

    const fn field_typography(self, field: &Field) -> Typography {
        Typography {
            points: self.points(),
            hand: Hand {
                weight: self.hand_weight(),
                is_slanted: false,
            },
            leading_share: 0.0,
            line_limit: if field.multiline { None } else { Some(1) },
            line_gap: 0.0,
            letter_gap: 0.0,
            cut: Cut::End,
            even_digits: false,
        }
    }
}

const REDACTED_CORNER: f32 = 4.0;
const BAR_WIDTH: f32 = 3.0;
const SHORTEST_BAR: f32 = 32.0;
const SHRINK_STEP: f32 = 0.95;
const RULE_SHARE: f32 = 0.06;
const UNDERLINE_SHARE: f32 = 0.86;
const STRIKE_SHARE: f32 = 0.56;

struct Run<'a> {
    end: usize,
    inherited: Inherited,
    part: Option<&'a View>,
}

struct Runs<'a> {
    text: String,
    parts: Vec<Run<'a>>,
    hands: Vec<(usize, Hand)>,
}

impl<'a> Runs<'a> {
    fn of(view: &'a View, inherited: Inherited) -> Self {
        let mut runs = Self {
            text: String::new(),
            parts: Vec::new(),
            hands: Vec::new(),
        };
        runs.add(view, None, inherited);
        runs
    }

    fn add(&mut self, view: &'a View, part: Option<&'a View>, inherited: Inherited) {
        let Kind::Text(text) = &view.kind else {
            return;
        };
        match inherited.writing.letters.unwrap_or_default() {
            Letters::AsWritten => self.text.push_str(text),
            Letters::Upper => self.text.push_str(&text.to_uppercase()),
            Letters::Lower => self.text.push_str(&text.to_lowercase()),
        }
        let end = self.text.len();
        self.hands.push((end, inherited.typography().hand));
        self.parts.push(Run {
            end,
            inherited,
            part,
        });
        for child in &view.children {
            self.add(child, Some(child), inherited.with(&child.style));
        }
    }

    fn words(&self) -> Words<'_> {
        Words {
            text: &self.text,
            hands: &self.hands,
        }
    }
}

fn hold(view: &View, axis: Axis, sizes: &[Size], starts: &mut [f32]) {
    let mut next = f32::MAX;
    for ((child, &size), start) in view.children.iter().zip(sizes).zip(starts).rev() {
        if child.style.stick == Stick::Stays {
            let natural = *start;
            *start = natural.max(0.0).min((next - axis.main(size)).max(natural));
            next = natural;
        }
    }
}

fn by_depth<T>(mut views: Vec<(T, &View)>) -> Vec<(T, &View)> {
    if views.iter().any(|(_, view)| view.style.depth.abs() > 0.0) {
        views.sort_by(|(_, first), (_, second)| first.style.depth.total_cmp(&second.style.depth));
    }
    views
}

fn fixed_size(style: &Style, offer: Size) -> (Option<f32>, Option<f32>) {
    let Some(Aspect { ratio, covers }) = style.aspect else {
        return (style.width, style.height);
    };
    let width = style.width.unwrap_or(offer.width);
    let height = style.height.unwrap_or(offer.height);
    let across = height * ratio;
    let by_width = match (style.width, style.height) {
        (Some(_), None) => true,
        (None, Some(_)) => false,
        _ => (width <= across) != covers || across >= ENDLESS,
    };
    if width >= ENDLESS && height >= ENDLESS {
        (style.width, style.height)
    } else if by_width && width < ENDLESS {
        (Some(width), Some(width / ratio))
    } else {
        (Some(across), Some(height))
    }
}

fn growth(view: &View, axis: Axis) -> Option<f32> {
    let style = &view.style;
    let fixed = match axis {
        Axis::Across => style.width,
        Axis::Down => style.height,
    };
    let held = match axis {
        Axis::Across => style.fixed.0,
        Axis::Down => style.fixed.1,
    };
    if fixed.is_some() || held || style.aspect.is_some() {
        return None;
    }
    let own_axis = match view.kind {
        Kind::Column => Some(Axis::Down),
        Kind::Row => Some(Axis::Across),
        _ => None,
    };
    let flexes = || match view.kind {
        Kind::Spacer | Kind::Scroll(_) | Kind::Shape(_) | Kind::Frame(_) => true,
        Kind::Grid(_) => axis == Axis::Across,
        Kind::Column | Kind::Row | Kind::Stack => view
            .children
            .iter()
            .filter(|child| child.kind != Kind::Spacer || own_axis == Some(axis))
            .any(|child| growth(child, axis).is_some()),
        Kind::First(_)
        | Kind::Picture(_)
        | Kind::Text(_)
        | Kind::Field(_)
        | Kind::Icon(_)
        | Kind::Offstage => false,
    };
    style.grow.or_else(|| flexes().then_some(1.0))
}

pub fn shown_text(field: &Field) -> String {
    if field.secure {
        BULLET.repeat(field.text.chars().count())
    } else {
        field.text.clone()
    }
}

pub fn shown_place(field: &Field, place: usize) -> usize {
    if field.secure {
        field
            .text
            .get(..place)
            .map_or(0, |before| before.chars().count() * BULLET.len())
    } else {
        place
    }
}

impl Place {
    const fn whole(area: Rect, inherited: Inherited) -> Self {
        Self {
            area,
            visible: area,
            reach: area,
            map: Map::SAME,
            rest: Map::SAME,
            id: 0,
            origin: area.origin,
            animate: None,
            clip: None,
            inherited,
        }
    }
}

impl Layout<'_> {
    pub fn scene(&self, view: &View, edges: Edges, screen: Size, look: bool) -> Scene {
        let mut scene = Scene {
            edges,
            sight: look.then(Sight::new),
            ..Scene::default()
        };
        let whole = Rect {
            origin: Point::default(),
            size: screen,
        };
        let place = Place::whole(whole, self.base());
        self.fill(place, Color::Background, 0.0, &mut scene);
        self.add(view, edges.safe, &mut scene);
        scene
    }

    const fn base(&self) -> Inherited {
        Inherited {
            text_scale: self.text_scale,
            comfort: self.comfort,
            ..Inherited::BASE
        }
    }

    pub fn add(&self, view: &View, room: Rect, scene: &mut Scene) {
        let inherited = self.base();
        let area = aligned(
            self.measure(view, room.size, inherited),
            room,
            Align::Center,
        );
        let within = room.expand(scene.edges.beyond(room));
        let place = Place {
            area,
            ..Place::whole(within, inherited)
        };
        self.place(view, 0, place, scene);
    }

    pub fn size_of(&self, view: &View, room: Size) -> Size {
        self.measure(view, room, self.base())
    }

    pub fn rows(&self, view: &View, key: Key, room: Size) -> Vec<(Option<u32>, f32)> {
        let Some((scroll, axis, inherited)) = find_scroll(view, key, self.base()) else {
            return Vec::new();
        };
        let room = axis.size(ENDLESS, axis.cross(room));
        let (_, sizes) = self.measure_line(scroll, room, axis, inherited);
        let names = scroll.children.iter().map(|child| child.style.name);
        names
            .zip(sizes.into_iter().map(|size| axis.main(size)))
            .collect()
    }

    fn measure(&self, view: &View, offer: Size, inherited: Inherited) -> Size {
        if let Some(size) = view.known_size(offer) {
            return size;
        }
        let Some(work) = self.work.get().checked_sub(measuring_cost(view)) else {
            return Size::default();
        };
        self.work.set(work);
        let size = self.measure_afresh(view, offer, inherited);
        view.remember_size(offer, size);
        size
    }

    fn measure_afresh(&self, view: &View, offer: Size, inherited: Inherited) -> Size {
        let style = &view.style;
        let inherited = inherited.with(style);
        let offer = Size {
            width: if style.fixed.0 { ENDLESS } else { offer.width },
            height: if style.fixed.1 { ENDLESS } else { offer.height },
        };
        let (width, height) = fixed_size(style, offer);
        let room = Size {
            width: width.unwrap_or_else(|| style.across.offer(offer.width)),
            height: height.unwrap_or_else(|| style.down.offer(offer.height)),
        };
        let hug = self.hug(view, room, inherited);
        let inner = room.shrink(hug);
        let content = match &view.kind {
            Kind::Column => self.measure_line(view, inner, Axis::Down, inherited).0,
            Kind::Row => self.measure_line(view, inner, Axis::Across, inherited).0,
            Kind::Stack => view
                .children
                .iter()
                .map(|child| self.measure_layer(child, inner, inherited))
                .fold(Size::default(), |most, size| Size {
                    width: most.width.max(size.width),
                    height: most.height.max(size.height),
                }),
            Kind::Text(_) => {
                let run = Runs::of(view, inherited);
                let width = inner.width + ROUNDING;
                let style = self.fitted(&run, inherited, width);
                self.type_setter.measure(run.words(), style, width)
            }
            Kind::Scroll(axis) => {
                let content = self.measure_content(view, inner, *axis, inherited);
                let main = axis.main(inner);
                let main = if main < ENDLESS {
                    main
                } else {
                    axis.main(content)
                };
                axis.size(main, axis.cross(content))
            }
            Kind::Field(field) => self.measure_field(field, inner, inherited),
            Kind::Icon(_) => {
                let side = inherited.points() * ICON_SHARE;
                Size {
                    width: side,
                    height: side,
                }
            }
            Kind::Grid(columns) => {
                let cells = self.cells(view, *columns, inner, inherited);
                let bottom = |(_, cell): &(usize, Rect)| cell.origin.y + cell.size.height;
                Size {
                    width: inner.width,
                    height: cells.last().map_or(0.0, bottom),
                }
            }
            Kind::Shape(_) | Kind::Frame(_) => {
                let fill = |offer: f32| {
                    if offer < ENDLESS { offer } else { SMALL_SHAPE }
                };
                Size {
                    width: fill(inner.width),
                    height: fill(inner.height),
                }
            }
            Kind::First(axis) => self
                .first_fitting(view, *axis, inner, inherited)
                .map_or_else(Size::default, |(_, child)| {
                    self.measure(child, inner, inherited)
                }),
            Kind::Picture(shown) => self.measure_picture(shown, inner),
            Kind::Spacer | Kind::Offstage => Size::default(),
        };
        let natural = content.expand(hug);
        Size {
            width: width.unwrap_or_else(|| style.across.apply(natural.width, offer.width)),
            height: height.unwrap_or_else(|| style.down.apply(natural.height, offer.height)),
        }
    }

    fn hug(&self, view: &View, room: Size, inherited: Inherited) -> Insets {
        let style = &view.style;
        let mut hug = inherited.sided(style.padding.plus(style.margins));
        for child in &view.layers {
            let height = match child.style.layer {
                Layer::TopBar => &mut hug.top,
                Layer::BottomBar => &mut hug.bottom,
                Layer::Inside | Layer::Behind | Layer::Over | Layer::Mask => continue,
            };
            *height += self.measure(child, room, inherited).height;
        }
        hug
    }

    fn measure_layer(&self, view: &View, room: Size, inherited: Inherited) -> Size {
        let natural = self.measure(view, room, inherited);
        let fills = |axis: Axis| axis.main(room) < ENDLESS && growth(view, axis).is_some();
        Size {
            width: if fills(Axis::Across) {
                room.width
            } else {
                natural.width
            },
            height: if fills(Axis::Down) {
                room.height
            } else {
                natural.height
            },
        }
    }

    fn measure_content(&self, view: &View, room: Size, axis: Axis, inherited: Inherited) -> Size {
        self.measure_line(view, axis.size(ENDLESS, axis.cross(room)), axis, inherited)
            .0
    }

    fn measure_field(&self, field: &Field, room: Size, inherited: Inherited) -> Size {
        let style = inherited.field_typography(field);
        let line = self.type_setter.line_height(style);
        let width = if room.width < ENDLESS {
            room.width
        } else {
            line * 8.0
        };
        let height = if field.multiline {
            self.type_setter
                .measure(field.text.as_str().into(), style, width)
                .height
                .max(line)
        } else {
            line
        };
        Size { width, height }
    }

    fn measure_line(
        &self,
        view: &View,
        room: Size,
        axis: Axis,
        inherited: Inherited,
    ) -> (Size, Vec<Size>) {
        let endless = axis.main(room) >= ENDLESS;
        let shown = view
            .children
            .iter()
            .filter(|child| child.kind != Kind::Offstage)
            .count();
        let gaps = view.style.gap * count_to_f32(shown.saturating_sub(1));
        let mut left = (axis.main(room) - gaps).max(0.0);
        let mut sizes = vec![Size::default(); view.children.len()];
        let mut steady = Vec::new();
        for (place, (child, size)) in view.children.iter().zip(&mut sizes).enumerate() {
            if endless || growth(child, axis).is_none() {
                *size = self.measure(child, room, inherited);
                steady.push((place, axis.main(*size)));
            }
        }
        if !endless {
            let wanted: f32 = steady.iter().map(|(_, main)| main).sum();
            if wanted > left {
                let rank = |place: usize| {
                    view.children
                        .get(place)
                        .map_or(0.0, |child| child.style.priority)
                };
                steady.sort_by(|&(first, small), &(second, large)| {
                    let order = rank(second).total_cmp(&rank(first));
                    order.then(small.total_cmp(&large))
                });
                for (position, &(place, main)) in steady.iter().enumerate() {
                    let rest = steady.iter().skip(position);
                    let equals = rest
                        .take_while(|(other, _)| rank(*other).total_cmp(&rank(place)).is_eq())
                        .count();
                    let lesser: f32 = steady
                        .iter()
                        .skip(position + equals)
                        .filter_map(|&(other, _)| view.children.get(other))
                        .map(|child| {
                            let least = axis.size(0.0, axis.cross(room));
                            axis.main(self.measure(child, least, inherited))
                        })
                        .sum();
                    let share = (left - lesser).max(0.0) / count_to_f32(equals);
                    if let (Some(child), Some(size), true) =
                        (view.children.get(place), sizes.get_mut(place), main > share)
                    {
                        *size = self.measure(child, axis.size(share, axis.cross(room)), inherited);
                    }
                    left = (left - sizes.get(place).map_or(0.0, |&size| axis.main(size))).max(0.0);
                }
            } else {
                left -= wanted;
            }
        }
        if !endless {
            let mut growing: Vec<_> = view
                .children
                .iter()
                .zip(&mut sizes)
                .filter_map(|(child, size)| Some((child, size, growth(child, axis)?)))
                .collect();
            growing.sort_by(|(first, ..), (second, ..)| {
                second.style.priority.total_cmp(&first.style.priority)
            });
            let least = growing
                .last()
                .map_or(0.0, |(child, ..)| child.style.priority);
            for group in growing.chunk_by_mut(|(first, ..), (second, ..)| {
                first
                    .style
                    .priority
                    .total_cmp(&second.style.priority)
                    .is_eq()
            }) {
                let shares: f32 = group.iter().map(|(.., share)| share).sum();
                let mut used = 0.0;
                for (child, size, share) in group {
                    let most = if shares > 0.0 {
                        left * *share / shares
                    } else {
                        0.0
                    };
                    let natural = self.measure(child, axis.size(most, axis.cross(room)), inherited);
                    let main = if child.style.priority > least {
                        axis.main(natural).min(most)
                    } else {
                        most
                    };
                    used += main;
                    **size = axis.size(main, axis.cross(natural));
                }
                left = (left - used).max(0.0);
            }
        }
        let main = gaps + sizes.iter().map(|&size| axis.main(size)).sum::<f32>();
        let cross = sizes
            .iter()
            .fold(0.0_f32, |most, &size| most.max(axis.cross(size)));
        (axis.size(main, cross), sizes)
    }

    fn resolve(&self, color: Color, inherited: &Inherited) -> Rgba {
        let theme = inherited.theme.unwrap_or(self.theme);
        let color = self.comfort.color(color);
        match (color, inherited.tint) {
            (Color::Accent, Some(tint)) => tint.resolve(theme),
            (Color::FadedAccent(alpha), Some(tint)) => tint.resolve(theme).faded(alpha),
            _ => color.resolve(theme),
        }
    }

    fn look(&self, style: &Style, place: &Place, inherited: &Inherited) -> Look {
        let paint = |color: Option<Color>| {
            color.map_or(Rgba::CLEAR, |color| self.resolve(color, inherited))
        };
        Look {
            origin: Point {
                x: place.area.origin.x - place.origin.x,
                y: place.area.origin.y - place.origin.y,
            },
            size: place.area.size,
            shift: style.shift,
            zoom: style.zoom,
            turn: style.turn,
            opacity: style.opacity.unwrap_or(1.0),
            corner: style.corner,
            background: paint(style.background),
            color: paint(Some(inherited.color)),
            border: paint(style.border.map(|border| border.color)),
            effects: style
                .effects
                .as_ref()
                .map_or(Effects::NONE, |look| Effects {
                    multiply: look.multiply.map_or(Effects::NONE.multiply, |color| {
                        self.resolve(color, inherited)
                    }),
                    ..look.effects
                }),
            bend: bend_of(style, place.area.size, inherited),
        }
    }

    fn measure_picture(&self, shown: &Shown, room: Size) -> Size {
        let natural = self
            .pictures
            .get(&shown.name)
            .map_or_else(Size::default, Picture::size);
        let limit = |offer: f32, natural: f32| if offer < ENDLESS { offer } else { natural };
        match shown.fit {
            Fit::Natural => Size {
                width: natural.width / shown.density,
                height: natural.height / shown.density,
            },
            Fit::Inside => {
                let share = (room.width / natural.width.max(1.0))
                    .min(room.height / natural.height.max(1.0));
                Size {
                    width: natural.width * share,
                    height: natural.height * share,
                }
            }
            Fit::Cover | Fit::Stretch => Size {
                width: limit(room.width, natural.width),
                height: limit(room.height, natural.height),
            },
        }
    }

    fn first_fitting<'a>(
        &self,
        view: &'a View,
        axis: Option<Axis>,
        room: Size,
        inherited: Inherited,
    ) -> Option<(usize, &'a View)> {
        let endless = Size {
            width: ENDLESS,
            height: ENDLESS,
        };
        let fits = |child: &View| {
            let size = self.measure(child, endless, inherited);
            let across = axis == Some(Axis::Down) || size.width <= room.width + ROUNDING;
            let down = axis == Some(Axis::Across) || size.height <= room.height + ROUNDING;
            across && down
        };
        let mut children = view.children.iter().enumerate();
        children
            .find(|(_, child)| fits(child))
            .or_else(|| view.children.iter().enumerate().last())
    }

    fn redact(&self, place: Place, scene: &mut Scene) {
        self.fill(place, Color::Separator, REDACTED_CORNER, scene);
    }

    fn place_picture(
        &self,
        shown: &Shown,
        (align, corner): (Align, f32),
        room: Place,
        scene: &mut Scene,
    ) {
        let Some(picture) = self.pictures.get(&shown.name) else {
            return;
        };
        let size = match shown.fit {
            Fit::Cover | Fit::Stretch => room.area.size,
            Fit::Natural | Fit::Inside => self.measure_picture(shown, room.area.size),
        };
        let area = aligned(size, room.area, align);
        let natural = picture.size();
        let whole = if shown.fit == Fit::Cover {
            let share = (area.size.width / natural.width).max(area.size.height / natural.height);
            let size = Size {
                width: natural.width * share,
                height: natural.height * share,
            };
            aligned(size, area, Align::Center)
        } else {
            area
        };
        let on_screen = |x: f32, y: f32| {
            let point = room.map.point(Point {
                x: whole.origin.x + x,
                y: whole.origin.y + y,
            });
            Point {
                x: point.x * self.scale,
                y: point.y * self.scale,
            }
        };
        let origin = on_screen(0.0, 0.0);
        let axis = |end: Point| Point {
            x: end.x - origin.x,
            y: end.y - origin.y,
        };
        let sampler = picture.clone().sampler(
            origin,
            axis(on_screen(whole.size.width, 0.0)),
            axis(on_screen(0.0, whole.size.height)),
        );
        let place = Place { area, ..room };
        let shape = self.placed(
            Shape::Fill {
                corner: self.pixels(corner, room.map),
            },
            &place,
        );
        self.push(
            shape,
            place,
            Color::White,
            Some(Pattern::Picture(sampler)),
            scene,
        );
    }

    fn pixels(&self, length: f32, map: Map) -> i32 {
        round(length * map.zoom * self.scale)
    }

    fn cast(&self, shadow: Shadow, place: Place, corner: f32, scene: &mut Scene) {
        let blur = self.pixels(shadow.blur, place.map);
        let bleed = to_f32(blur) / (self.scale * place.map.zoom).max(f32::MIN_POSITIVE);
        let area = Rect {
            origin: Point {
                x: place.area.origin.x + shadow.shift.x - bleed,
                y: place.area.origin.y + shadow.shift.y - bleed,
            },
            size: place.area.size.expand(Insets::all(bleed)),
        };
        let corner = self.pixels(corner, place.map);
        let place = Place { area, ..place };
        self.mark(
            Shape::Shadow { corner, blur },
            place,
            shadow.color,
            None,
            scene,
        );
    }

    fn clipped(&self, style: &Style, place: Place, within: Rect, corner: f32) -> Place {
        if !style.clip {
            return place;
        }
        let corner = style.corners.as_ref().map_or(corner, |_| 0.0);
        let area = place.map.rect(within);
        let corner = self.pixels(corner, place.map);
        let clip = Clip {
            area: area.to_pixels(self.scale),
            corner,
            ..Clip::default()
        };
        Place {
            visible: place.visible.intersect(area),
            reach: place.reach.intersect(place.rest.rect(place.area)),
            clip: if corner > 0 { Some(clip) } else { place.clip },
            ..place
        }
    }

    fn cells(
        &self,
        view: &View,
        columns: Columns,
        room: Size,
        inherited: Inherited,
    ) -> Vec<(usize, Rect)> {
        let gap = view.style.gap;
        let most = count_to_f32(view.children.len().max(1));
        let fits = match columns {
            Columns::Count(count) => to_f32(i32::try_from(count).unwrap_or(i32::MAX)),
            Columns::AtLeast(width) => {
                to_f32(floor((room.width + gap) / (width + gap).max(1.0))).min(most)
            }
        };
        let count = fits.clamp(1.0, MOST_COLUMNS);
        let width = ((room.width - gap * (count - 1.0)) / count).max(0.0);
        let shown = view.children.iter().enumerate();
        let shown: Vec<_> = shown
            .filter(|(_, child)| child.kind != Kind::Offstage)
            .collect();
        let mut top = 0.0;
        let mut cells = Vec::with_capacity(shown.len());
        let most = index(floor(count));
        let mut rest = shown.as_slice();
        while !rest.is_empty() {
            let mut used = 0;
            let fitting = rest.iter().take_while(|(_, child)| {
                used += span(child, most);
                used <= most
            });
            let (row, next) = rest.split_at(fitting.count().max(1));
            rest = next;
            let offers = row.iter().map(|&(slot, child)| {
                let share = count_to_f32(span(child, most));
                let width = (width + gap) * share - gap;
                (slot, child, width)
            });
            let height = offers
                .clone()
                .map(|(_, child, width)| {
                    let offer = Size {
                        width,
                        height: ENDLESS,
                    };
                    self.measure(child, offer, inherited).height
                })
                .fold(0.0, f32::max);
            let mut left = 0.0;
            for (slot, _, width) in offers {
                let origin = Point { x: left, y: top };
                let size = Size { width, height };
                cells.push((slot, Rect { origin, size }));
                left += width + gap;
            }
            top += height + gap;
        }
        cells
    }

    fn place_grid(&self, view: &View, room: Place, columns: Columns, scene: &mut Scene) {
        for (slot, cell) in self.cells(view, columns, room.area.size, room.inherited) {
            let Some(child) = view.children.get(slot) else {
                continue;
            };
            let cell = Rect {
                origin: Point {
                    x: room.area.origin.x + cell.origin.x,
                    y: room.area.origin.y + cell.origin.y,
                },
                ..cell
            };
            let size = self.measure_layer(child, cell.size, room.inherited);
            let area = aligned(size, cell, view.style.align);
            let area = room.inherited.seat(area, room.area);
            if self.may_show(child, area, &room) {
                self.place(child, slot, Place { area, ..room }, scene);
            }
        }
    }

    fn may_show(&self, view: &View, area: Rect, room: &Place) -> bool {
        let style = &view.style;
        let steady = self.motion.is_idle()
            && self.seek.is_none()
            && style.zoom <= 1.0
            && style.turn.abs() <= 0.0
            && style
                .effects
                .as_ref()
                .is_none_or(|look| look.bend == Bend::NONE)
            && style.shadow.is_none()
            && style.facing == Facing::Stays
            && style.shift == Point::default();
        let mut shown = room.map.rect(area);
        shown.size.width = shown.size.width.max(ROUNDING);
        shown.size.height = shown.size.height.max(ROUNDING);
        !steady || !shown.intersect(room.visible).is_empty()
    }

    fn open_group(&self, place: &Place, shown: &Look, scene: &mut Scene) {
        let blur = shown.effects.blur * place.map.zoom * self.scale;
        let shape = Shape::Open {
            reach: blur_reach(blur),
        };
        scene.marks.push(Mark::bare(shape));
    }

    fn close_group(
        &self,
        view: &View,
        place: Place,
        shown: &Look,
        (opened, opacity): (usize, f32),
        scene: &mut Scene,
    ) {
        let Some((first, drawn)) = scene.marks[opened..].split_first() else {
            return;
        };
        let Shape::Open { reach } = first.shape else {
            return;
        };
        let covered = drawn
            .iter()
            .fold(PixelRect::default(), |all, mark| all.union(mark.visible));
        if covered.is_empty() {
            scene.marks.truncate(opened);
            return;
        }
        let visible = covered
            .shrink(-reach)
            .intersect(place.visible.to_pixels(self.scale));
        scene.marks[opened].visible = visible;
        if has_mask(view) {
            scene.marks.push(Mark {
                visible,
                ..Mark::bare(Shape::Cut)
            });
            if let (true, Some(corners)) = (view.style.clip, place.inherited.corners(&view.style)) {
                let shape = Shape::Path(Path::uneven(place.area, corners));
                self.mark(shape, place, Color::White, None, scene);
            } else {
                self.place_layers(view, Layer::Mask, place, scene);
            }
        }
        let effects = Effects {
            blur: shown.effects.blur * place.map.zoom * self.scale,
            ..shown.effects
        };
        let blending = if shown.bend == Bend::NONE {
            blending_of(view)
        } else {
            Blending::Normal
        };
        scene.marks.push(Mark {
            visible,
            color: faded(Rgba::from_hex(0xFFFF_FFFF), opacity),
            ..Mark::bare(Shape::Close(Finish {
                effects,
                blending,
                bend: None,
            }))
        });
    }

    fn place_layers(&self, view: &View, layer: Layer, place: Place, scene: &mut Scene) {
        let layers = (FIRST_LAYER..).zip(&view.layers);
        for (slot, child) in layers.filter(|(_, child)| child.style.layer == layer) {
            let size = self.measure_layer(child, place.area.size, place.inherited);
            let area = aligned(size, place.area, Align::Center);
            let area = place.inherited.seat(area, place.area);
            self.place(child, slot, Place { area, ..place }, scene);
        }
    }

    fn add_target(view: &View, place: &Place, scene: &mut Scene) {
        if let Some(key) = view.style.key {
            let uses = if place.inherited.disabled {
                view.style
                    .touch
                    .only(TouchUse::MEASURES.and(TouchUse::WATCHES))
            } else {
                view.style.touch
            };
            let wants = match view.kind {
                Kind::Scroll(_) => None,
                Kind::Field(_) => (!place.inherited.disabled).then_some(Use::Field),
                _ => (uses != TouchUse::NONE).then_some(Use::Touch(uses)),
            };
            if let Some(wants) = wants {
                let Hit { reach, is_round } = view.style.hit;
                let area = place.rest.rect(place.area.expand(Insets::all(reach)));
                let visible = area.intersect(place.reach);
                scene.targets.push(Target {
                    key,
                    area,
                    visible,
                    wants,
                    is_round,
                });
            }
        }
    }

    fn place_backing(&self, view: &View, body: Place, shown: &Look, scene: &mut Scene) {
        let style = &view.style;
        let extra = scene.edges.beyond(body.rest.rect(body.area));
        let body = Place {
            area: body.area.expand(extra),
            ..body
        };
        if let Some(shadow) = style.shadow {
            self.cast(shadow, body, shown.corner, scene);
        }
        if let Some(material) = style.material {
            let corner = self.pixels(shown.corner, body.map);
            let blur = round(FROST * body.map.zoom * self.scale);
            let is_solid = self.comfort.includes(Comfort::SOLID);
            if !is_solid {
                self.mark(
                    Shape::Frost { corner, blur },
                    body,
                    Color::White,
                    None,
                    scene,
                );
            }
            let tint = self.resolve(Color::Background, &body.inherited);
            let tint = tint.faded(match material {
                _ if is_solid => u8::MAX,
                Material::Thin => 120,
                Material::Regular => 170,
                Material::Thick => 220,
            });
            self.fill(body, Color::Exact(tint), shown.corner, scene);
        }
        let shape = self.backing_shape(style, body, shown);
        let background = Color::Exact(shown.background);
        self.mark(shape.clone(), body, background, None, scene);
        if let Some(gradient) = &style.gradient
            && !matches!(view.kind, Kind::Shape(_))
        {
            self.mark(shape, body, Color::White, Some(gradient), scene);
        }
    }

    fn backing_shape(&self, style: &Style, body: Place, shown: &Look) -> Shape {
        body.inherited.corners(style).map_or_else(
            || Shape::Fill {
                corner: self.pixels(shown.corner, body.map),
            },
            |corners| Shape::Path(Path::uneven(body.area, corners)),
        )
    }

    fn place_content(&self, view: &View, inner: Place, corner: f32, scene: &mut Scene) {
        let style = &view.style;
        match &view.kind {
            Kind::Column => self.place_line(view, inner, Axis::Down, (inner.area, 0.0), scene),
            Kind::Row => self.place_line(view, inner, Axis::Across, (inner.area, 0.0), scene),
            Kind::Stack => {
                for (slot, child) in by_depth(view.children.iter().enumerate().collect()) {
                    let size = self.measure_layer(child, inner.area.size, inner.inherited);
                    let area = aligned(size, inner.area, style.align);
                    let area = inner.inherited.seat(area, inner.area);
                    self.place(child, slot, Place { area, ..inner }, scene);
                }
            }
            Kind::Text(_) => self.place_text(view, inner, scene),
            Kind::Scroll(axis) => self.place_scroll(view, inner, *axis, scene),
            Kind::Field(field) => self.place_field(field, style.key, inner, scene),
            Kind::Picture(_) | Kind::Icon(_) if inner.inherited.writing.redacted == Some(true) => {
                self.redact(inner, scene);
            }
            Kind::Icon(icon) => self.place_icon(*icon, inner, style.align, scene),
            Kind::Shape(drawing) => {
                let path =
                    drawing.path(inner.area, corner, inner.inherited.corners(style).as_ref());
                let gradient = style.gradient.as_ref();
                self.mark(
                    Shape::Path(path),
                    inner,
                    inner.inherited.color,
                    gradient,
                    scene,
                );
            }
            Kind::Grid(columns) => self.place_grid(view, inner, *columns, scene),
            Kind::First(axis) => {
                let room = inner.area.size;
                let found = self.first_fitting(view, *axis, room, inner.inherited);
                if let Some((slot, child)) = found {
                    let size = self.measure(child, room, inner.inherited);
                    let area = aligned(size, inner.area, style.align);
                    let area = inner.inherited.seat(area, inner.area);
                    self.place(child, slot, Place { area, ..inner }, scene);
                }
            }
            Kind::Picture(shown) => self.place_picture(shown, (style.align, corner), inner, scene),
            Kind::Frame(_) => self.place_frame(view, inner, scene),
            Kind::Spacer | Kind::Offstage => {}
        }
    }

    fn place_frame(&self, view: &View, room: Place, scene: &mut Scene) {
        let inner = Place {
            visible: room.map.rect(room.area).intersect(room.visible),
            reach: Rect::default(),
            inherited: Inherited {
                disabled: true,
                ..room.inherited
            },
            ..room
        };
        let edges = core::mem::take(&mut scene.edges);
        let work = self.work.replace(WORK);
        for (slot, child) in view.children.iter().enumerate() {
            let size = self.measure_layer(child, room.area.size, inner.inherited);
            let area = aligned(size, room.area, Align::Center);
            self.place(child, slot, Place { area, ..inner }, scene);
        }
        self.work.set(work);
        scene.edges = edges;
    }

    fn freed(&self, place: Place, id: u64) -> Place {
        if !self.motion.flies(id) {
            return place;
        }
        Place {
            map: place.rest,
            inherited: Inherited {
                opacity: place.inherited.full,
                ..place.inherited
            },
            ..place
        }
    }

    fn place_within_bars(
        &self,
        view: &View,
        place: Place,
        inner: Place,
        shown: &Look,
        scene: &mut Scene,
    ) {
        let is_bar = |child: &&View| matches!(child.style.layer, Layer::TopBar | Layer::BottomBar);
        if !view.layers.iter().any(|child| is_bar(&child)) {
            self.place_changing(view, inner, shown, scene);
            return;
        }
        let area = place.rest.rect(place.area);
        let edges = scene.edges;
        let style = &view.style;
        scene.edges = Edges {
            safe: place.rest.rect(
                inner
                    .area
                    .expand(place.inherited.sided(style.padding.plus(style.margins))),
            ),
            whole: area.expand(edges.beyond(area)),
        };
        self.place_changing(view, inner, shown, scene);
        scene.edges = edges;
        let mut room = place.area;
        for (slot, child) in (FIRST_LAYER..).zip(&view.layers) {
            let height = self.measure(child, place.area.size, place.inherited).height;
            let mut area = Rect {
                size: Size {
                    height,
                    ..room.size
                },
                ..room
            };
            match child.style.layer {
                Layer::TopBar => room.origin.y += height,
                Layer::BottomBar => area.origin.y += room.size.height - height,
                Layer::Inside | Layer::Behind | Layer::Over | Layer::Mask => continue,
            }
            room.size.height -= height;
            self.place(child, slot, Place { area, ..place }, scene);
        }
    }

    fn place_changing(&self, view: &View, mut inner: Place, shown: &Look, scene: &mut Scene) {
        let start = scene.marks.len();
        if let Some((pose, amount)) = self.motion.swap(inner.id) {
            let look = Look {
                shift: Point::default(),
                zoom: 1.0,
                turn: 0.0,
                bend: Bend::NONE,
                opacity: 1.0,
                ..*shown
            };
            let look = look.toward_pose(pose, amount);
            inner.map = inner.map.inside(inner.area, &look, Point::default());
            inner.inherited.opacity *= look.opacity;
        }
        self.place_content(view, inner, shown.corner, scene);
        let end = scene.marks.len();
        let seen = scene.sight.as_mut().and_then(|all| all.get_mut(&inner.id));
        if let Some(content) = seen.and_then(|seen| seen.content.as_mut()) {
            content.marks = start..end;
        }
    }

    fn place_border(&self, view: &View, place: Place, shown: &Look, scene: &mut Scene) {
        if shown.border.alpha == 0 {
            return;
        }
        let width = view.style.border.map_or(1.0, |border| border.width) * place.map.zoom;
        let shape = if let Some(corners) = place.inherited.corners(&view.style) {
            let half = width * 0.5;
            let middle = place.area.shrink(Insets::all(half));
            let path = Path::uneven(middle, corners.map(|corner| corner - half));
            Shape::Path(path.stroke(&Stroke::round(width)))
        } else {
            Shape::Border {
                corner: self.pixels(shown.corner, place.map),
                width: round(width * self.scale).max(1),
            }
        };
        self.mark(shape, place, Color::Exact(shown.border), None, scene);
    }

    fn place(&self, view: &View, slot: usize, place: Place, scene: &mut Scene) {
        let style = &view.style;
        let id = child_id(place.id, own_slot(style, slot));
        let mut inherited = place.inherited.with(style);
        let place = let_out(style, place, &scene.edges);
        let mut target = self.look(style, &place, &inherited);
        if let Some(least) = style.follows {
            let area = place.rest.rect(place.area);
            let card = scene.card.as_ref();
            target.corner = card.map_or(least, |card| card.inner_corner(area).max(least));
        }
        let shown = near_edge(style, &place, scene.window, self.motion.shown(id, target));
        let place = self.freed(place, id);
        if shown.color != target.color {
            inherited.color = Color::Exact(shown.color);
        }
        let opacity = place.inherited.opacity * shown.opacity;
        let is_bent = shown.bend != Bend::NONE;
        let is_group = has_mask(view)
            || shown.effects != Effects::NONE
            || (style.effects.is_some() && !is_bent);
        inherited.opacity = if is_group || is_bent { 1.0 } else { opacity };
        inherited.full = if is_group || is_bent {
            1.0
        } else {
            place.inherited.full * target.opacity
        };
        let drift = shown.origin.minus(target.origin);
        let animate = style.animate.or(place.animate);
        if let Some(sight) = &mut scene.sight {
            let here = scene.marks.len()..scene.marks.len();
            let seen = Seen {
                parent: place.id,
                kind: core::mem::discriminant(&view.kind),
                shown,
                target,
                area: place.map.rect(place.area),
                shared: style.shared,
                transition: style.transition,
                animate,
                marks: here.clone(),
                offstage: view.kind == Kind::Offstage,
                content: content_of(view, here),
            };
            sight.insert(id, seen);
        }
        if view.kind == Kind::Offstage || style.hidden {
            return;
        }
        let place = Place {
            map: place.map.inside(place.area, &shown, drift),
            rest: place.rest.inside(place.area, &target, Point::default()),
            id,
            origin: place.area.origin,
            animate,
            inherited,
            ..place
        };
        if is_bent {
            self.place_bent(view, place, &shown, (is_group, opacity), scene);
        } else {
            self.place_shown(view, place, &shown, (is_group, opacity), scene);
        }
        let end = scene.marks.len();
        if let Some(seen) = scene.sight.as_mut().and_then(|sight| sight.get_mut(&id)) {
            seen.marks.end = end;
        }
    }

    fn place_bent(
        &self,
        view: &View,
        outer: Place,
        shown: &Look,
        (is_group, opacity): (bool, f32),
        scene: &mut Scene,
    ) {
        let was_bent = core::mem::replace(&mut scene.is_bent, true);
        let loose = |rect: Rect| {
            if was_bent {
                return rect;
            }
            let Size { width, height } = rect.size;
            rect.expand(Insets {
                top: height * 0.5,
                trailing: width * 0.5,
                bottom: height * 0.5,
                leading: width * 0.5,
            })
        };
        let inner = Place {
            visible: loose(outer.visible),
            reach: loose(outer.reach),
            clip: None,
            ..outer
        };
        let opened = scene.marks.len();
        let targets = scene.targets.len();
        let heard = scene.spoken.as_ref().map_or(0, Speech::place);
        scene.marks.push(Mark::bare(Shape::Open { reach: 0 }));
        self.place_shown(view, inner, shown, (is_group, 1.0), scene);
        scene.is_bent = was_bent;
        let touched = outer.rest.bend(outer.area, &shown.bend);
        let place = |area: Rect, reach: Rect| {
            let bounds = touched.as_ref().and_then(|(matrix, _)| matrix.bounds(area));
            bounds.map_or_else(Rect::default, |bounds| bounds.intersect(reach))
        };
        for target in &mut scene.targets[targets..] {
            target.visible = place(target.visible, outer.reach);
            target.area = place(target.area, LIMITLESS);
        }
        if let Some(spoken) = &mut scene.spoken {
            spoken.move_areas(heard, |area| place(area, LIMITLESS));
        }
        let drawn = scene.marks[opened..]
            .iter()
            .fold(PixelRect::default(), |all, mark| all.union(mark.visible))
            .intersect(inner.visible.to_pixels(self.scale));
        let bent = outer.map.bend(outer.area, &shown.bend);
        let scaled = bent.and_then(|(matrix, back)| {
            let scale = Matrix::zoom(self.scale);
            Some((matrix.seen_from(&scale)?, back.seen_from(&scale)?))
        });
        let (Some((matrix, back)), false) = (scaled, drawn.is_empty()) else {
            scene.marks.truncate(opened);
            return;
        };
        let most = outer.visible.to_pixels(self.scale);
        let visible = matrix.bounds(drawn.to_rect()).map_or(most, |bounds| {
            bounds.to_pixels(1.0).shrink(-1).intersect(most)
        });
        scene.marks[opened].area = drawn;
        scene.marks[opened].visible = visible;
        scene.marks.push(Mark {
            visible,
            color: faded(Rgba::from_hex(0xFFFF_FFFF), opacity),
            clip: outer.clip,
            ..Mark::bare(Shape::Close(Finish {
                effects: Effects::NONE,
                blending: blending_of(view),
                bend: Some(Box::new(back)),
            }))
        });
    }

    fn place_shown(
        &self,
        view: &View,
        place: Place,
        shown: &Look,
        (is_group, opacity): (bool, f32),
        scene: &mut Scene,
    ) {
        let style = &view.style;
        let body = Place {
            area: Rect {
                size: shown.size,
                ..place.area
            },
            ..place
        };
        let opened = scene.marks.len();
        if is_group {
            self.open_group(&place, shown, scene);
        }
        self.place_backing(view, body, shown, scene);
        let outer = place;
        let place = self.clipped(style, place, body.area, shown.corner);
        let stretches = matches!(view.kind, Kind::Shape(_) | Kind::Picture(_));
        let inner = Place {
            area: if stretches { body.area } else { place.area }.shrink(self.hug(
                view,
                place.area.size,
                place.inherited,
            )),
            ..place
        };
        if style.name.is_some() && style.name == self.seek {
            scene.landmark = Some(place.rest.rect(place.area));
        }
        Self::add_target(view, &place, scene);
        let heard = scene.spoken.as_ref().map_or(0, Speech::place);
        let card = scene.card;
        if shown.corner > 0.0 {
            scene.card = Some(Card {
                area: place.rest.rect(place.area),
                corner: shown.corner,
            });
        }
        self.place_layers(view, Layer::Behind, place, scene);
        self.place_within_bars(view, place, inner, shown, scene);
        self.place_layers(view, Layer::Over, place, scene);
        scene.card = card;
        if let Some(spoken) = &mut scene.spoken {
            let area = place.rest.rect(place.area);
            finish(view, area, place.inherited.disabled, heard, spoken);
        }
        let edge = Place {
            area: body.area,
            ..outer
        };
        self.place_border(view, edge, shown, scene);
        if is_group {
            self.close_group(view, outer, shown, (opened, opacity), scene);
        }
    }

    fn place_line(
        &self,
        view: &View,
        room: Place,
        axis: Axis,
        (window, moved): (Rect, f32),
        scene: &mut Scene,
    ) {
        let align = view.style.align;
        let (whole, sizes) = self.measure_line(view, room.area.size, axis, room.inherited);
        let spare = (axis.main(room.area.size) - axis.main(whole)).max(0.0);
        let mut along = if moved > 0.0 || axis.main(room.area.size) >= ENDLESS {
            -moved
        } else {
            spare * axis.main_share(align)
        };
        let room = Place {
            origin: scrolled_origin(
                room.area.origin,
                axis,
                if room.inherited.is_mirrored && axis == Axis::Across {
                    -moved
                } else {
                    moved
                },
            ),
            ..room
        };
        let gap = view.style.gap;
        let mut starts = Vec::with_capacity(sizes.len());
        for (child, &size) in view.children.iter().zip(&sizes) {
            starts.push(along);
            if child.kind != Kind::Offstage {
                along += axis.main(size) + gap;
            }
        }
        hold(view, axis, &sizes, &mut starts);
        let mut areas = Vec::new();
        for (slot, (child, (&size, &along))) in view
            .children
            .iter()
            .zip(sizes.iter().zip(&starts))
            .enumerate()
        {
            if child.kind == Kind::Offstage {
                self.place(child, slot, room, scene);
                continue;
            }
            let spare = (axis.cross(room.area.size) - axis.cross(size)).max(0.0);
            let shift = axis.size(along, spare * axis.cross_share(align));
            let origin = Point {
                x: room.area.origin.x + shift.width,
                y: room.area.origin.y + shift.height,
            };
            let area = room.inherited.seat(Rect { origin, size }, window);
            if self.may_show(child, area, &room) {
                areas.push(((slot, area), child));
            }
        }
        let (held, moving): (Vec<_>, Vec<_>) = by_depth(areas)
            .into_iter()
            .partition(|(_, child)| child.style.stick == Stick::Stays);
        for ((slot, area), child) in moving.into_iter().chain(held) {
            self.place(child, slot, Place { area, ..room }, scene);
        }
    }

    fn place_scroll(&self, view: &View, room: Place, axis: Axis, scene: &mut Scene) {
        let content = self.measure_content(view, room.area.size, axis, room.inherited);
        let furthest = (axis.main(content) - axis.main(room.area.size)).max(0.0);
        let more = scene.edges.beyond(room.rest.rect(room.area));
        let seen = room
            .area
            .expand(more.plus(room.inherited.sided(view.style.margins)));
        let visible = room.map.rect(seen).intersect(room.visible);
        let reach = room.rest.rect(seen).intersect(room.reach);
        let mut moved = 0.0;
        if let Some(key) = view.style.key {
            moved = self
                .scrolled
                .get(&key)
                .copied()
                .unwrap_or(0.0)
                .clamp(-FURTHEST_PULL, furthest);
            let uses = view.style.touch;
            let wants = Use::Scroll {
                axis,
                furthest,
                uses,
                is_mirrored: room.inherited.is_mirrored && axis == Axis::Across,
            };
            scene.targets.push(Target {
                key,
                is_round: false,
                area: room.rest.rect(room.area),
                visible: reach,
                wants,
            });
        }
        let size = axis.size(ENDLESS, axis.cross(room.area.size));
        let area = Rect {
            origin: room.area.origin,
            size,
        };
        let window = Some((room.rest.rect(room.area), axis));
        let outer = core::mem::replace(&mut scene.window, window);
        self.place_line(
            view,
            Place {
                area,
                visible,
                reach,
                ..room
            },
            axis,
            (room.area, moved),
            scene,
        );
        scene.window = outer;
        let shows_bar = view.style.key.is_some()
            && view.style.key == self.moving
            && !view.style.touch.includes(TouchUse::BARLESS);
        if shows_bar && furthest > 0.0 {
            let viewport = axis.main(room.area.size);
            let length = (viewport * viewport / axis.main(content)).max(SHORTEST_BAR);
            let along = (viewport - length) * moved.max(0.0) / furthest;
            let across = axis.cross(room.area.size) - BAR_WIDTH * 2.0;
            let shift = axis.size(along, across);
            let bar = Rect {
                origin: Point {
                    x: room.area.origin.x + shift.width,
                    y: room.area.origin.y + shift.height,
                },
                size: axis.size(length, BAR_WIDTH),
            };
            let place = Place {
                area: room.inherited.seat(bar, room.area),
                ..room
            };
            self.fill(place, Color::Tertiary, BAR_WIDTH / 2.0, scene);
        }
    }

    fn place_field(&self, field: &Field, key: Option<Key>, room: Place, scene: &mut Scene) {
        let style = room.inherited.field_typography(field);
        let text = shown_text(field);
        let inner = room.area;
        let width = if field.multiline {
            inner.size.width
        } else {
            ENDLESS
        };
        let caret = self
            .focus
            .filter(|focus| Some(focus.key) == key)
            .map(|focus| {
                self.type_setter.caret(
                    text.as_str().into(),
                    style,
                    width,
                    shown_place(field, focus.caret),
                )
            });
        let hidden = caret.map_or(0.0, |caret| {
            (caret.x + CARET_WIDTH - inner.size.width).max(0.0)
        });
        let origin = Point {
            x: inner.origin.x - hidden,
            y: inner.origin.y,
        };
        let visible = room.map.rect(inner).intersect(room.visible);
        let (shown, color) = if text.is_empty() {
            (field.placeholder.as_str(), Color::Placeholder)
        } else {
            (text.as_str(), room.inherited.color)
        };
        let (block, _) = self.type_setter.set(shown.into(), style, width);
        let area = Rect {
            origin,
            size: block.size,
        };
        let focus = self.focus.filter(|focus| Some(focus.key) == key);
        let range = focus
            .map(Focus::range)
            .map(|(start, end)| (shown_place(field, start), shown_place(field, end)));
        let chosen = range.filter(|(start, end)| start < end);
        let text_room = Place {
            area,
            visible,
            ..room
        };
        if let Some(key) = key {
            let raw_places = if field.secure {
                field.text.char_indices().map(|(at, _)| at).collect()
            } else {
                Vec::new()
            };
            let words = Words::from(text.as_str());
            Self::choosable(
                Passage {
                    key,
                    text: text.clone(),
                    hands: Vec::new(),
                    style,
                    width,
                    origin: room.map.rect(area).origin,
                    visible,
                    raw_length: field.text.len(),
                    raw_places,
                    is_field: true,
                    is_secret: field.secure,
                },
                scene,
            );
            if let Some(range) = chosen {
                self.place_choice(words, style, width, range, text_room, scene);
            }
        }
        self.write(block, text_room, color, scene);
        if let Some(caret) = caret.filter(|_| chosen.is_none()) {
            let origin = Point {
                x: origin.x + caret.x,
                y: origin.y + caret.y,
            };
            let size = Size {
                width: CARET_WIDTH,
                height: self.type_setter.line_height(style),
            };
            let place = Place {
                area: Rect { origin, size },
                visible: room.visible,
                ..room
            };
            scene.chosen = Some(room.map.rect(place.area));
            self.fill(place, room.inherited.color, 0.0, scene);
        }
    }

    fn choosable(passage: Passage, scene: &mut Scene) {
        if scene.sight.is_none() && !passage.visible.is_empty() {
            scene.writings.push(passage);
        }
    }

    fn place_choice(
        &self,
        words: Words<'_>,
        style: Typography,
        width: f32,
        range: (usize, usize),
        place: Place,
        scene: &mut Scene,
    ) {
        let bands = self.type_setter.bands(words, style, width, range);
        let shift = |mut band: Rect| {
            band.origin.x += place.area.origin.x;
            band.origin.y += place.area.origin.y;
            band
        };
        let bands: Vec<Rect> = bands.into_iter().map(shift).collect();
        for &area in &bands {
            self.fill(Place { area, ..place }, Color::FadedAccent(70), 0.0, scene);
        }
        let (Some(first), Some(last)) = (bands.first(), bands.last()) else {
            return;
        };
        let whole = bands.iter().skip(1).fold(*first, |all, band| {
            let left = all.origin.x.min(band.origin.x);
            let right = (all.origin.x + all.size.width).max(band.origin.x + band.size.width);
            let bottom = band.origin.y + band.size.height;
            Rect {
                origin: Point {
                    x: left,
                    y: all.origin.y,
                },
                size: Size {
                    width: right - left,
                    height: bottom - all.origin.y,
                },
            }
        });
        scene.chosen = Some(place.map.rect(whole));
        let ends = [
            (first.origin.x, first),
            (last.origin.x + last.size.width, last),
        ];
        for (key, (x, band)) in (FIRST_GRIP..).zip(ends) {
            self.place_grip(Key(key), x, *band, place, scene);
        }
    }

    fn place_grip(&self, key: Key, x: f32, band: Rect, place: Place, scene: &mut Scene) {
        let bottom = band.origin.y + band.size.height;
        let stem = Rect {
            origin: Point {
                x: x - CARET_WIDTH * 0.5,
                y: band.origin.y,
            },
            size: Size {
                width: CARET_WIDTH,
                height: band.size.height,
            },
        };
        let knob = Rect {
            origin: Point {
                x: x - GRIP * 0.5,
                y: bottom - 1.0,
            },
            size: Size {
                width: GRIP,
                height: GRIP,
            },
        };
        let middle = place.map.rect(Rect {
            origin: Point { x, y: bottom },
            size: Size::default(),
        });
        let touch = place.visible.shrink(Insets::all(-1.0));
        if !touch.contains(middle.origin) {
            return;
        }
        let free = Place {
            visible: place.reach,
            ..place
        };
        for (area, corner) in [(stem, 0.0), (knob, GRIP * 0.5)] {
            self.fill(Place { area, ..free }, Color::Accent, corner, scene);
        }
        let area = place.map.rect(knob).shrink(Insets::all(-GRIP));
        scene.targets.push(Target {
            key,
            is_round: false,
            area,
            visible: area,
            wants: Use::Touch(TouchUse::DRAGS),
        });
    }

    fn place_choosable(
        &self,
        runs: &Runs,
        style: Typography,
        width: f32,
        place: Place,
        scene: &mut Scene,
    ) {
        let [_, _, _, _, rest @ ..] = place.id.to_be_bytes();
        let key = Key(u32::from_be_bytes(rest) & 0x3FFF_FFFF | FIRST_WRITING);
        let length = runs.text.len();
        Self::choosable(
            Passage {
                key,
                text: runs.text.clone(),
                hands: runs.hands.clone(),
                style,
                width,
                origin: place.map.rect(place.area).origin,
                visible: place.map.rect(place.area).intersect(place.visible),
                raw_length: length,
                raw_places: Vec::new(),
                is_field: false,
                is_secret: false,
            },
            scene,
        );
        let picked = self.picked.filter(|picked| picked.key == key);
        let range = picked.map(Focus::range);
        if let Some(range) = range.filter(|(start, end)| start < end && *end <= length) {
            self.place_choice(runs.words(), style, width, range, place, scene);
        }
    }

    fn fitted(&self, runs: &Runs, inherited: Inherited, width: f32) -> Typography {
        let mut style = inherited.typography();
        let least = style.points * inherited.writing.least_size.unwrap_or(1.0);
        while style.points > least && self.type_setter.is_cut(runs.words(), style, width) {
            style.points = (style.points * SHRINK_STEP).max(least);
        }
        style
    }

    fn place_text(&self, view: &View, inner: Place, scene: &mut Scene) {
        let inherited = inner.inherited;
        let runs = Runs::of(view, inherited);
        let width = inner.area.size.width + ROUNDING;
        let style = self.fitted(&runs, inherited, width);
        let (block, spans) = self.type_setter.set(runs.words(), style, width);
        let area = aligned(block.size, inner.area, view.style.align);
        let area = inner.inherited.seat(area, inner.area);
        if inherited.writing.selectable == Some(true) {
            self.place_choosable(&runs, style, width, Place { area, ..inner }, scene);
        }
        let thickness = (style.points * RULE_SHARE).max(1.0 / self.scale);
        let height = self.type_setter.line_height(style);
        let mut start = 0;
        for run in &runs.parts {
            let count = spans.iter().skip(start);
            let count = count.take_while(|span| span.at < run.end).count();
            let glyphs = block.glyphs.iter().skip(start).take(count).copied();
            let words = TextBlock {
                size: block.size,
                glyphs: glyphs.collect(),
            };
            let place = Place {
                area,
                inherited: run.inherited,
                ..inner
            };
            let is_redacted = run.inherited.writing.redacted == Some(true);
            let spans = spans.get(start..start + count).unwrap_or_default();
            start += count;
            let marker = run.part.and_then(|part| part.style.background);
            if let (Some(color), false) = (marker, is_redacted) {
                for line in spans.chunk_by(|one, other| one.line == other.line) {
                    let band = self.line_band(line, style, area);
                    self.fill(
                        Place {
                            area: band,
                            ..place
                        },
                        color,
                        0.0,
                        scene,
                    );
                }
            }
            if !is_redacted {
                self.write(words, place, run.inherited.color, scene);
            }
            if let (Some(part), Some(speech)) = (run.part, &mut scene.spoken)
                && part.style.touch.includes(TouchUse::TAPS)
            {
                let heard = speech.place();
                let shown = inner.rest.rect(area);
                finish(part, shown, run.inherited.disabled, heard, speech);
            }
            for line in spans.chunk_by(|one, other| one.line == other.line) {
                let whole = self.line_band(line, style, area);
                let band = |y: f32, height: f32| Place {
                    area: Rect {
                        origin: Point {
                            x: whole.origin.x,
                            y: whole.origin.y + y,
                        },
                        size: Size {
                            width: whole.size.width,
                            height,
                        },
                    },
                    ..place
                };
                if is_redacted {
                    self.redact(band(height * 0.15, height * 0.7), scene);
                    continue;
                }
                let writing = run.inherited.writing;
                let lines = [
                    (writing.underline, UNDERLINE_SHARE),
                    (writing.strike, STRIKE_SHARE),
                ];
                for (_, share) in lines.into_iter().filter(|(on, _)| *on == Some(true)) {
                    let rule = band(height * share, thickness);
                    self.fill(rule, run.inherited.color, 0.0, scene);
                }
                if let Some(part) = run.part {
                    Self::add_target(part, &band(0.0, height), scene);
                }
            }
        }
    }

    fn line_band(&self, line: &[Span], style: Typography, area: Rect) -> Rect {
        let from = line.first().map_or(0.0, |span| span.from);
        let to = line.last().map_or(0.0, |span| span.to);
        let number = line.first().map_or(0, |span| span.line);
        Rect {
            origin: Point {
                x: area.origin.x + from,
                y: area.origin.y + self.type_setter.line_top(style, number),
            },
            size: Size {
                width: to - from,
                height: self.type_setter.line_height(style),
            },
        }
    }

    fn place_icon(&self, icon: Icon, room: Place, align: Align, scene: &mut Scene) {
        let edge = room.inherited.points() * ICON_SHARE;
        let size = Size {
            width: edge,
            height: edge,
        };
        let block = TextBlock {
            size,
            glyphs: vec![
                self.type_setter
                    .icon(icon.facing(room.inherited.is_mirrored), edge),
            ],
        };
        let area = room
            .inherited
            .seat(aligned(size, room.area, align), room.area);
        self.write(block, Place { area, ..room }, room.inherited.color, scene);
    }

    fn fill(&self, place: Place, color: Color, corner: f32, scene: &mut Scene) {
        let shape = Shape::Fill {
            corner: self.pixels(corner, place.map),
        };
        self.mark(shape, place, color, None, scene);
    }
    fn write(&self, block: TextBlock, place: Place, color: Color, scene: &mut Scene) {
        let bleed = Insets::all(place.inherited.points() * 0.25);
        let area = Rect {
            origin: Point {
                x: place.area.origin.x - bleed.leading,
                y: place.area.origin.y - bleed.top,
            },
            size: place.area.size.expand(bleed),
        };
        let block = if place.map == Map::SAME {
            block
        } else {
            block.zoomed(place.map.zoom)
        };
        let origin = place.map.point(place.area.origin);
        let shape = if place.map.is_upright() && block.is_small(LARGEST_MASK) {
            Shape::Glyphs {
                origin,
                glyphs: block.glyphs,
            }
        } else {
            let path = self.type_setter.path(&block, |point| {
                let turned = turned(point, place.map.turn);
                Point {
                    x: origin.x * self.scale + turned.x,
                    y: origin.y * self.scale + turned.y,
                }
            });
            Shape::Path(path)
        };
        self.push(shape, Place { area, ..place }, color, None, scene);
    }

    fn placed(&self, shape: Shape, place: &Place) -> Shape {
        let on_screen = |point: Point| {
            let point = place.map.point(point);
            Point {
                x: point.x * self.scale,
                y: point.y * self.scale,
            }
        };
        let length =
            |pixels: i32| to_f32(pixels) / (place.map.zoom * self.scale).max(f32::MIN_POSITIVE);
        match shape {
            Shape::Path(path) => Shape::Path(path.map(on_screen)),
            Shape::Fill { corner } if !place.map.is_upright() => {
                Shape::Path(Path::rounded(place.area, length(corner)).map(on_screen))
            }
            Shape::Border { corner, width } if !place.map.is_upright() => {
                let half = length(width) * 0.5;
                let middle =
                    Path::rounded(place.area.shrink(Insets::all(half)), length(corner) - half);
                Shape::Path(middle.stroke(&Stroke::round(half * 2.0)).map(on_screen))
            }
            shape => shape,
        }
    }

    fn mark(
        &self,
        shape: Shape,
        place: Place,
        color: Color,
        gradient: Option<&Gradient>,
        scene: &mut Scene,
    ) {
        let on_screen = |point: Point| {
            let point = place.map.point(point);
            Point {
                x: point.x * self.scale,
                y: point.y * self.scale,
            }
        };
        let shape = self.placed(shape, &place);
        let blend = gradient.map(|gradient| {
            Pattern::Blend(Blend {
                spread: gradient.spread.map(
                    |share| {
                        on_screen(Point {
                            x: place.area.origin.x + share.x * place.area.size.width,
                            y: place.area.origin.y + share.y * place.area.size.height,
                        })
                    },
                    place.map.zoom * self.scale,
                    place.map.degrees,
                ),
                stops: gradient
                    .stops
                    .iter()
                    .map(|&(at, color)| (at, self.resolve(color, &place.inherited)))
                    .collect(),
            })
        });
        self.push(shape, place, color, blend, scene);
    }

    fn push(
        &self,
        shape: Shape,
        place: Place,
        color: Color,
        pattern: Option<Pattern>,
        scene: &mut Scene,
    ) {
        let area = place.map.rect(place.area).to_pixels(self.scale);
        let bounds = match &shape {
            Shape::Path(path) => path.bounds(),
            _ => area,
        };
        let visible = bounds.intersect(place.visible.to_pixels(self.scale));
        let color = if pattern.is_some() {
            Rgba::from_hex(0xFFFF_FFFF)
        } else {
            self.resolve(color, &place.inherited)
        };
        let color = faded(color, place.inherited.opacity);
        if !visible.is_empty() && color.alpha > 0 {
            scene.marks.push(Mark {
                shape,
                area,
                visible,
                color,
                pattern,
                clip: place.clip,
            });
        }
    }
}

fn span(view: &View, most: usize) -> usize {
    usize::try_from(view.style.span)
        .unwrap_or(most)
        .clamp(1, most)
}

fn has_mask(view: &View) -> bool {
    let mut layers = view.layers.iter();
    let has_shape = view.style.clip && view.style.corners.is_some();
    has_shape || layers.any(|child| child.style.layer == Layer::Mask)
}

fn own_slot(style: &Style, slot: usize) -> u64 {
    match (style.name, style.order) {
        (Some(name), _) => u64::from(name) | NAMED,
        (None, Some(order)) => u64::from(order),
        (None, None) => u64::try_from(slot).map_or(u64::MAX, |slot| slot + 1),
    }
}

fn let_out(style: &Style, place: Place, edges: &Edges) -> Place {
    let mut place = place;
    if let Some(Point { x, y }) = style.spot {
        let Size { width, height } = place.area.size;
        place.area.origin = Point {
            x: place.origin.x + x - width / 2.0,
            y: place.origin.y + y - height / 2.0,
        };
    }
    if style.spills == Spills(0) {
        return place;
    }
    let extra = edges.beyond(place.rest.rect(place.area));
    Place {
        area: place.area.expand(style.spills.only(extra)),
        ..place
    }
}

fn content_of(view: &View, marks: Range<usize>) -> Option<Content> {
    let poses = **view.style.swap.as_ref()?;
    Some(Content {
        what: view.kind.clone(),
        poses,
        marks,
    })
}

fn bend_of(style: &Style, size: Size, inherited: &Inherited) -> Bend {
    let bend = style.effects.as_ref().map_or(Bend::NONE, |look| look.bend);
    if style.facing == Facing::Stays || !inherited.is_mirrored {
        return bend;
    }
    let flip = Matrix([[-1.0, 0.0, size.width], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    Bend {
        matrix: bend.matrix.after(&flip),
        ..bend
    }
}

fn blending_of(view: &View) -> Blending {
    let look = view.style.effects.as_ref();
    look.map_or(Blending::Normal, |look| look.blending)
}

fn near_edge(style: &Style, place: &Place, window: Option<(Rect, Axis)>, look: Look) -> Look {
    let (Some(poses), Some((window, axis))) = (style.near.as_deref(), window) else {
        return look;
    };
    let area = place.rest.rect(place.area);
    let length = axis.main(area.size).max(1.0);
    let before = axis.along(window.origin) - axis.along(area.origin);
    let after = axis.main(area.size) - axis.main(window.size) - before;
    let share = |hidden: f32| (hidden / length).clamp(0.0, 1.0);
    let (before, after) = if place.inherited.is_mirrored && axis == Axis::Across {
        (after, before)
    } else {
        (before, after)
    };
    look.toward_pose(&poses[0], share(before))
        .toward_pose(&poses[1], share(after))
}

fn scrolled_origin(origin: Point, axis: Axis, moved: f32) -> Point {
    let moved = axis.size(moved, 0.0);
    Point {
        x: origin.x - moved.width,
        y: origin.y - moved.height,
    }
}

fn faded(color: Rgba, opacity: f32) -> Rgba {
    let alpha = ceil(f32::from(color.alpha) * opacity.clamp(0.0, 1.0));
    Rgba {
        alpha: u8::try_from(alpha).unwrap_or(u8::MAX),
        ..color
    }
}

fn find_scroll(view: &View, key: Key, inherited: Inherited) -> Option<(&View, Axis, Inherited)> {
    let inherited = inherited.with(&view.style);
    match view.kind {
        Kind::Scroll(axis) if view.style.key == Some(key) => Some((view, axis, inherited)),
        Kind::Offstage => None,
        _ => view
            .parts()
            .find_map(|child| find_scroll(child, key, inherited)),
    }
}

fn aligned(size: Size, room: Rect, align: Align) -> Rect {
    Rect {
        origin: Point {
            x: room.origin.x + (room.size.width - size.width) * align.across(),
            y: room.origin.y + (room.size.height - size.height) * align.down(),
        },
        size,
    }
}
