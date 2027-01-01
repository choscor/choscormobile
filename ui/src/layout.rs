use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::color::{Color, Rgba, Theme};
use crate::geometry::{Insets, Point, Rect, Size};
use crate::icon::Icon;
use crate::motion::{Curve, Look, Motion, Seen, Sight, child_id};
use crate::num::{ceil, count_to_f32, round};
use crate::scene::{Mark, Scene, Shape, Target, Use};
use crate::text::{TextBlock, Typesetter, Typography};
use crate::view::{
    Align, Axis, Field, Font, Key, Kind, Layer, Limits, Style, TouchUse, View, Weight,
};

const ENDLESS: f32 = 1_000_000_000.0;
const ICON_SHARE: f32 = 1.25;
const CARET_WIDTH: f32 = 2.0;
const BULLET: &str = "•";
const FIRST_LAYER: usize = 1 << 41;
pub const FURTHEST_PULL: f32 = 120.0;
const NAMED: u64 = 1 << 40;
const ROUNDING: f32 = 0.01;

#[derive(Clone, Copy)]
struct Inherited {
    font: Font,
    weight: Option<Weight>,
    color: Color,
    text_align: Align,
    line_limit: Option<u32>,
    opacity: f32,
    disabled: bool,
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
    animate: Option<Curve>,
    inherited: Inherited,
}

#[derive(Clone, Copy, PartialEq)]
struct Map {
    zoom: f32,
    shift: Point,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Focus {
    pub key: Key,
    pub caret: usize,
}

pub struct Layout<'a> {
    pub type_setter: &'a Typesetter,
    pub theme: Theme,
    pub scale: f32,
    pub scrolled: &'a BTreeMap<Key, f32>,
    pub focus: Option<Focus>,
    pub motion: &'a Motion,
}

impl Axis {
    const fn main(self, size: Size) -> f32 {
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
        shift: Point { x: 0.0, y: 0.0 },
    };

    fn point(self, point: Point) -> Point {
        Point {
            x: point.x * self.zoom + self.shift.x,
            y: point.y * self.zoom + self.shift.y,
        }
    }

    fn rect(self, rect: Rect) -> Rect {
        Rect {
            origin: self.point(rect.origin),
            size: Size {
                width: rect.size.width * self.zoom,
                height: rect.size.height * self.zoom,
            },
        }
    }

    fn inside(self, area: Rect, look: &Look, drift: Point) -> Self {
        let keep = 1.0 - look.zoom;
        let center = Point {
            x: area.origin.x + look.size.width * 0.5,
            y: area.origin.y + look.size.height * 0.5,
        };
        Self {
            zoom: self.zoom * look.zoom,
            shift: self.point(Point {
                x: drift.x + look.shift.x + center.x * keep,
                y: drift.y + look.shift.y + center.y * keep,
            }),
        }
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
        disabled: false,
    };

    fn with(self, style: &Style) -> Self {
        Self {
            font: style.font.unwrap_or(self.font),
            weight: style.weight.or(self.weight),
            color: style.color.unwrap_or(self.color),
            text_align: style.text_align.unwrap_or(self.text_align),
            line_limit: style.line_limit.or(self.line_limit),
            opacity: self.opacity * style.opacity.unwrap_or(1.0),
            disabled: self.disabled || style.disabled,
        }
    }

    fn typography(self) -> Typography {
        Typography {
            points: self.font.points(),
            weight: self.weight.unwrap_or_else(|| self.font.weight()),
            leading_share: self.text_align.across(),
            line_limit: self.line_limit,
        }
    }

    const fn field_typography(self, field: &Field) -> Typography {
        Typography {
            points: self.font.points(),
            weight: match self.weight {
                Some(weight) => weight,
                None => self.font.weight(),
            },
            leading_share: 0.0,
            line_limit: if field.multiline { None } else { Some(1) },
        }
    }
}

fn growth(view: &View, axis: Axis) -> Option<f32> {
    let style = &view.style;
    let fixed = match axis {
        Axis::Across => style.width,
        Axis::Down => style.height,
    };
    if fixed.is_some() {
        return None;
    }
    let own_axis = match view.kind {
        Kind::Column => Some(Axis::Down),
        Kind::Row => Some(Axis::Across),
        _ => None,
    };
    let flexes = || match view.kind {
        Kind::Spacer | Kind::Scroll(_) => true,
        Kind::Column | Kind::Row | Kind::Stack => view
            .children
            .iter()
            .filter(|child| child.kind != Kind::Spacer || own_axis == Some(axis))
            .any(|child| growth(child, axis).is_some()),
        Kind::Text(_) | Kind::Field(_) | Kind::Icon(_) | Kind::Offstage => false,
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
    const fn whole(area: Rect) -> Self {
        Self {
            area,
            visible: area,
            reach: area,
            map: Map::SAME,
            rest: Map::SAME,
            id: 0,
            origin: area.origin,
            animate: None,
            inherited: Inherited::BASE,
        }
    }
}

impl Layout<'_> {
    pub fn scene(&self, view: &View, room: Size, screen: Size, look: bool) -> Scene {
        let mut scene = Scene {
            sight: look.then(Sight::new),
            ..Scene::default()
        };
        let whole = Rect {
            origin: Point::default(),
            size: screen,
        };
        let place = Place::whole(whole);
        self.fill(place, Color::Background, 0.0, &mut scene);
        self.add(
            view,
            Rect {
                size: room,
                ..whole
            },
            &mut scene,
        );
        scene
    }

    pub fn add(&self, view: &View, room: Rect, scene: &mut Scene) {
        let inherited = Inherited::BASE;
        let area = aligned(
            self.measure(view, room.size, inherited),
            room,
            Align::Center,
        );
        let place = Place {
            area,
            ..Place::whole(room)
        };
        self.place(view, 0, place, scene);
    }

    pub fn field_place(&self, view: &View, key: Key, area: Rect, point: Point) -> Option<usize> {
        let (field, style, inherited) = find_field(view, key, Inherited::BASE)?;
        let inner = area.shrink(style.padding);
        let style = inherited.field_typography(field);
        let text = shown_text(field);
        let width = if field.multiline {
            inner.size.width
        } else {
            ENDLESS
        };
        let point = Point {
            x: point.x - inner.origin.x,
            y: point.y - inner.origin.y,
        };
        let shown = self.type_setter.place_at(&text, style, width, point);
        if field.secure {
            let letters = shown / BULLET.len();
            return Some(
                field
                    .text
                    .char_indices()
                    .nth(letters)
                    .map_or(field.text.len(), |(at, _)| at),
            );
        }
        Some(shown)
    }

    pub fn rows(&self, view: &View, key: Key, room: Size) -> Vec<(Option<u32>, f32)> {
        let Some((scroll, axis, inherited)) = find_scroll(view, key, Inherited::BASE) else {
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
        let size = self.measure_afresh(view, offer, inherited);
        view.remember_size(offer, size);
        size
    }

    fn measure_afresh(&self, view: &View, offer: Size, inherited: Inherited) -> Size {
        let style = &view.style;
        let inherited = inherited.with(style);
        let room = Size {
            width: style
                .width
                .unwrap_or_else(|| style.across.offer(offer.width)),
            height: style
                .height
                .unwrap_or_else(|| style.down.offer(offer.height)),
        };
        let inner = room.shrink(style.padding);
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
            Kind::Text(text) => {
                self.type_setter
                    .measure(text, inherited.typography(), inner.width + ROUNDING)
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
                let side = inherited.font.points() * ICON_SHARE;
                Size {
                    width: side,
                    height: side,
                }
            }
            Kind::Spacer | Kind::Offstage => Size::default(),
        };
        let natural = content.expand(style.padding);
        Size {
            width: style
                .width
                .unwrap_or_else(|| style.across.apply(natural.width, offer.width)),
            height: style
                .height
                .unwrap_or_else(|| style.down.apply(natural.height, offer.height)),
        }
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
                .measure(&field.text, style, width)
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
                steady.sort_by(|(_, first), (_, second)| first.total_cmp(second));
                let mut waiting = steady.len();
                for &(place, main) in &steady {
                    let share = left / count_to_f32(waiting);
                    if let (Some(child), Some(size), true) =
                        (view.children.get(place), sizes.get_mut(place), main > share)
                    {
                        *size = self.measure(child, axis.size(share, axis.cross(room)), inherited);
                    }
                    left = (left - sizes.get(place).map_or(0.0, |&size| axis.main(size))).max(0.0);
                    waiting -= 1;
                }
            } else {
                left -= wanted;
            }
        }
        if !endless {
            let shares: f32 = view
                .children
                .iter()
                .filter_map(|child| growth(child, axis))
                .sum();
            for (child, size) in view.children.iter().zip(&mut sizes) {
                if let Some(share) = growth(child, axis) {
                    let main = if shares > 0.0 {
                        left * share / shares
                    } else {
                        0.0
                    };
                    let natural = self.measure(child, axis.size(main, axis.cross(room)), inherited);
                    *size = axis.size(main, axis.cross(natural));
                }
            }
        }
        let main = gaps + sizes.iter().map(|&size| axis.main(size)).sum::<f32>();
        let cross = sizes
            .iter()
            .fold(0.0_f32, |most, &size| most.max(axis.cross(size)));
        (axis.size(main, cross), sizes)
    }

    fn look(&self, style: &Style, place: &Place, inherited: &Inherited) -> Look {
        let paint =
            |color: Option<Color>| color.map_or(Rgba::CLEAR, |color| color.resolve(self.theme));
        Look {
            origin: Point {
                x: place.area.origin.x - place.origin.x,
                y: place.area.origin.y - place.origin.y,
            },
            size: place.area.size,
            shift: style.shift,
            zoom: style.zoom,
            opacity: style.opacity.unwrap_or(1.0),
            corner: style.corner,
            background: paint(style.background),
            color: paint(Some(inherited.color)),
            border: paint(style.border.map(|border| border.color)),
        }
    }

    fn place_layers(&self, view: &View, layer: Layer, place: Place, scene: &mut Scene) {
        let layers = (FIRST_LAYER..).zip(&view.layers);
        for (slot, child) in layers.filter(|(_, child)| child.style.layer == layer) {
            let size = self.measure_layer(child, place.area.size, place.inherited);
            let area = aligned(size, place.area, Align::Center);
            self.place(child, slot, Place { area, ..place }, scene);
        }
    }

    fn add_target(view: &View, place: &Place, scene: &mut Scene) {
        if let Some(key) = view.style.key.filter(|_| !place.inherited.disabled) {
            let wants = match view.kind {
                Kind::Field(_) => Some(Use::Field),
                _ => (view.style.touch != TouchUse::NONE).then_some(Use::Touch(view.style.touch)),
            };
            if let Some(wants) = wants {
                let area = place.rest.rect(place.area);
                let visible = area.intersect(place.reach);
                scene.targets.push(Target {
                    key,
                    area,
                    visible,
                    wants,
                });
            }
        }
    }

    fn place(&self, view: &View, slot: usize, place: Place, scene: &mut Scene) {
        let style = &view.style;
        let slot = match (style.name, style.order) {
            (Some(name), _) => u64::from(name) | NAMED,
            (None, Some(order)) => u64::from(order),
            (None, None) => u64::try_from(slot).map_or(u64::MAX, |slot| slot + 1),
        };
        let id = child_id(place.id, slot);
        let mut inherited = place.inherited.with(style);
        let target = self.look(style, &place, &inherited);
        let shown = self.motion.shown(id, target);
        if shown.color != target.color {
            inherited.color = Color::Exact(shown.color);
        }
        inherited.opacity = place.inherited.opacity * shown.opacity;
        let drift = Point {
            x: shown.origin.x - target.origin.x,
            y: shown.origin.y - target.origin.y,
        };
        let animate = style.animate.or(place.animate);
        if let Some(sight) = &mut scene.sight {
            sight.insert(
                id,
                Seen {
                    parent: place.id,
                    kind: core::mem::discriminant(&view.kind),
                    shown,
                    target,
                    transition: style.transition,
                    animate,
                    marks: scene.marks.len()..scene.marks.len(),
                    offstage: view.kind == Kind::Offstage,
                },
            );
        }
        if view.kind == Kind::Offstage {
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
        let body = Place {
            area: Rect {
                size: shown.size,
                ..place.area
            },
            ..place
        };
        self.fill(body, Color::Exact(shown.background), shown.corner, scene);
        let inner = Place {
            area: place.area.shrink(style.padding),
            ..place
        };
        Self::add_target(view, &place, scene);
        self.place_layers(view, Layer::Behind, place, scene);
        match &view.kind {
            Kind::Column => self.place_line(view, inner, Axis::Down, 0.0, scene),
            Kind::Row => self.place_line(view, inner, Axis::Across, 0.0, scene),
            Kind::Stack => {
                for (slot, child) in view.children.iter().enumerate() {
                    let size = self.measure_layer(child, inner.area.size, inherited);
                    let area = aligned(size, inner.area, style.align);
                    self.place(child, slot, Place { area, ..inner }, scene);
                }
            }
            Kind::Text(text) => {
                let width = inner.area.size.width + ROUNDING;
                let block = self.type_setter.set(text, inherited.typography(), width);
                let area = aligned(block.size, inner.area, style.align);
                self.write(block, Place { area, ..inner }, inherited.color, scene);
            }
            Kind::Scroll(axis) => self.place_scroll(view, inner, *axis, scene),
            Kind::Field(field) => self.place_field(field, style.key, inner, scene),
            Kind::Icon(icon) => self.place_icon(*icon, inner, style.align, scene),
            Kind::Spacer | Kind::Offstage => {}
        }
        self.place_layers(view, Layer::Over, place, scene);
        if shown.border.alpha > 0 {
            let width = style.border.map_or(1.0, |border| border.width) * place.map.zoom;
            let corner = round(shown.corner * place.map.zoom * self.scale);
            let width = round(width * self.scale).max(1);
            self.mark(
                Shape::Border { corner, width },
                body,
                Color::Exact(shown.border),
                scene,
            );
        }
        let end = scene.marks.len();
        if let Some(seen) = scene.sight.as_mut().and_then(|sight| sight.get_mut(&id)) {
            seen.marks.end = end;
        }
    }

    fn place_line(&self, view: &View, room: Place, axis: Axis, moved: f32, scene: &mut Scene) {
        let align = view.style.align;
        let (whole, sizes) = self.measure_line(view, room.area.size, axis, room.inherited);
        let spare = (axis.main(room.area.size) - axis.main(whole)).max(0.0);
        let mut along = if moved > 0.0 || axis.main(room.area.size) >= ENDLESS {
            -moved
        } else {
            spare * axis.main_share(align)
        };
        let room = Place {
            origin: scrolled_origin(room.area.origin, axis, moved),
            ..room
        };
        for (slot, (child, &size)) in view.children.iter().zip(&sizes).enumerate() {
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
            let area = Rect { origin, size };
            let steady = self.motion.is_idle()
                && child.style.zoom <= 1.0
                && child.style.shift == Point::default();
            if !steady || !room.map.rect(area).intersect(room.visible).is_empty() {
                self.place(child, slot, Place { area, ..room }, scene);
            }
            along += axis.main(size) + view.style.gap;
        }
    }

    fn place_scroll(&self, view: &View, room: Place, axis: Axis, scene: &mut Scene) {
        let content = self.measure_content(view, room.area.size, axis, room.inherited);
        let furthest = (axis.main(content) - axis.main(room.area.size)).max(0.0);
        let visible = room.map.rect(room.area).intersect(room.visible);
        let reach = room.rest.rect(room.area).intersect(room.reach);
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
            };
            scene.targets.push(Target {
                key,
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
        self.place_line(
            view,
            Place {
                area,
                visible,
                reach,
                ..room
            },
            axis,
            moved,
            scene,
        );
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
                self.type_setter
                    .caret(&text, style, width, shown_place(field, focus.caret))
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
        let block = self.type_setter.set(shown, style, width);
        let area = Rect {
            origin,
            size: block.size,
        };
        self.write(
            block,
            Place {
                area,
                visible,
                ..room
            },
            color,
            scene,
        );
        if let Some(caret) = caret {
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
            self.fill(place, room.inherited.color, 0.0, scene);
        }
    }

    fn place_icon(&self, icon: Icon, room: Place, align: Align, scene: &mut Scene) {
        let edge = room.inherited.font.points() * ICON_SHARE;
        let size = Size {
            width: edge,
            height: edge,
        };
        let block = TextBlock {
            size,
            glyphs: vec![self.type_setter.icon(icon, edge)],
        };
        let area = aligned(size, room.area, align);
        self.write(block, Place { area, ..room }, room.inherited.color, scene);
    }

    fn fill(&self, place: Place, color: Color, corner: f32, scene: &mut Scene) {
        self.mark(
            Shape::Fill {
                corner: round(corner * place.map.zoom * self.scale),
            },
            place,
            color,
            scene,
        );
    }

    fn write(&self, block: TextBlock, place: Place, color: Color, scene: &mut Scene) {
        let bleed = Insets::all(place.inherited.font.points() * 0.25);
        let area = Rect {
            origin: Point {
                x: place.area.origin.x - bleed.leading,
                y: place.area.origin.y - bleed.top,
            },
            size: place.area.size.expand(bleed),
        };
        let shape = Shape::Glyphs {
            origin: place.map.point(place.area.origin),
            glyphs: if place.map == Map::SAME {
                block
            } else {
                block.zoomed(place.map.zoom)
            }
            .glyphs,
        };
        self.mark(shape, Place { area, ..place }, color, scene);
    }

    fn mark(&self, shape: Shape, place: Place, color: Color, scene: &mut Scene) {
        let area = place.map.rect(place.area).to_pixels(self.scale);
        let visible = area.intersect(place.visible.to_pixels(self.scale));
        let color = faded(color.resolve(self.theme), place.inherited.opacity);
        if !visible.is_empty() && color.alpha > 0 {
            scene.marks.push(Mark {
                shape,
                area,
                visible,
                color,
            });
        }
    }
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

fn find_field(view: &View, key: Key, inherited: Inherited) -> Option<(&Field, &Style, Inherited)> {
    let inherited = inherited.with(&view.style);
    match &view.kind {
        Kind::Field(field) if view.style.key == Some(key) => Some((field, &view.style, inherited)),
        Kind::Offstage => None,
        _ => view
            .children
            .iter()
            .find_map(|child| find_field(child, key, inherited)),
    }
}

fn find_scroll(view: &View, key: Key, inherited: Inherited) -> Option<(&View, Axis, Inherited)> {
    let inherited = inherited.with(&view.style);
    match view.kind {
        Kind::Scroll(axis) if view.style.key == Some(key) => Some((view, axis, inherited)),
        Kind::Offstage => None,
        _ => view
            .children
            .iter()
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
