mod borders;
pub(crate) mod drawings;
mod grounds;
pub(crate) mod pen;
pub(crate) mod shades;
mod signs;

use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec::Vec;

use choscormobile_ui::{Blending, Finish, Mark, Matrix, Picture, PixelRect, Point as Dot, Rgba};

use crate::css::kinds::{
    Backface, Blend, ClipPath, Decoration, DecorationStyle, Display, Isolation, Overflow,
    PointerEvents, Position, Visibility,
};
use crate::css::properties::Style;
use crate::css::values::Length;
use crate::dom::NodeId;
use crate::fonts::Fonts;
use crate::layout::tree::{BoxId, Kind, LayoutBox, Replaced, Tree};
use crate::layout::{Fragment, Piece, Placed, Point, Words, hides};
use crate::svg::Drawing;
pub use pen::Area;
use pen::{Limit, Pen};
pub use shades::{forward, own_matrix, transforms};

pub(crate) use pen::faded;

const DEEPEST: u16 = 300;
const MOST_TILES: i32 = 4_000;
const EVERYWHERE: PixelRect = PixelRect {
    left: -(1 << 20),
    top: -(1 << 20),
    right: 1 << 20,
    bottom: 1 << 20,
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rule {
    which: Decoration,
    style: DecorationStyle,
    color: Rgba,
    thickness: Option<f32>,
    offset: Option<f32>,
    size: f32,
}

#[derive(Clone, Default)]
struct View {
    limit: Limit,
    window: Area,
    rules: Rc<[Rule]>,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Blocks,
    Floats,
    Lines,
}

#[derive(Clone)]
pub enum Shown {
    Picture(Picture),
    Drawing(Rc<Drawing>),
}

pub type Scrolls = BTreeMap<NodeId, Point>;

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub id: BoxId,
    corners: [Point; 4],
    limit: PixelRect,
}

pub struct Painted {
    pub below: Vec<Mark>,
    pub above: Vec<Mark>,
    pub hits: Vec<Hit>,
}

struct Later<'f> {
    level: i32,
    fragment: &'f Fragment,
    at: Point,
    view: View,
}

pub struct Painter<'p> {
    pub tree: &'p Tree,
    pub fonts: &'p Fonts,
    pub pictures: &'p dyn Fn(&str) -> Option<Shown>,
    pen: Pen,
    depth: u16,
    ground: Option<usize>,
    window: Area,
    tiles: i32,
    scroll: Point,
    scrolls: &'p Scrolls,
    hits: Vec<Hit>,
}

fn is_layer(style: &Style) -> bool {
    transforms(style) || !is_bare(style)
}

impl Hit {
    fn bend(&mut self, forward: &Matrix, scale: f32, limit: PixelRect) {
        self.corners = self.corners.map(|(x, y)| {
            let dot = Dot {
                x: x * scale,
                y: y * scale,
            };
            let seen = forward.point(dot);
            seen.map_or((x, y), |seen| (seen.x / scale, seen.y / scale))
        });
        self.limit = limit;
    }

    #[must_use]
    pub fn share(&self, (x, y): Point) -> Point {
        let [first, second, _, last] = self.corners;
        let across = (second.0 - first.0, second.1 - first.1);
        let down = (last.0 - first.0, last.1 - first.1);
        let by = (x - first.0, y - first.1);
        let whole = across.0 * down.1 - across.1 * down.0;
        if whole == 0.0 {
            return (0.0, 0.0);
        }
        (
            (by.0 * down.1 - by.1 * down.0) / whole,
            (across.0 * by.1 - across.1 * by.0) / whole,
        )
    }

    #[must_use]
    pub fn holds(&self, (x, y): Point, scale: f32) -> bool {
        let pixel = (pen::whole(x * scale), pen::whole(y * scale));
        let limit = self.limit;
        if pixel.0 < limit.left
            || pixel.0 >= limit.right
            || pixel.1 < limit.top
            || pixel.1 >= limit.bottom
        {
            return false;
        }
        let sides = [0, 1, 2, 3].map(|corner| {
            let (from, to) = (self.corners[corner], self.corners[(corner + 1) % 4]);
            (to.0 - from.0) * (y - from.1) - (to.1 - from.1) * (x - from.0)
        });
        sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
    }
}

fn is_bare(style: &Style) -> bool {
    let effects = &style.effects;
    style.paint.opacity >= 1.0
        && effects.filter.is_empty()
        && effects.backdrop.is_empty()
        && effects.mix_blend == Blend::Normal
        && effects.clip_path == ClipPath::None
        && effects
            .mask_image
            .iter()
            .all(|image| *image == crate::css::kinds::Image::None)
}

fn is_context(style: &Style) -> bool {
    let effects = &style.effects;
    let position = style.shape.position;
    is_layer(style)
        || effects.isolation == Isolation::Isolate
        || matches!(position, Position::Fixed | Position::Sticky)
        || style.shape.contain.paint
        || style.shape.contain.layout
        || effects
            .will_change
            .iter()
            .any(|name| matches!(&**name, "transform" | "opacity" | "filter"))
}

const fn arranges(display: Display) -> bool {
    matches!(
        display,
        Display::Flex
            | Display::InlineFlex
            | Display::Grid
            | Display::InlineGrid
            | Display::OldFlex
            | Display::InlineOldFlex
    )
}

impl<'p> Painter<'p> {
    #[must_use]
    pub fn new(
        tree: &'p Tree,
        fonts: &'p Fonts,
        pictures: &'p dyn Fn(&str) -> Option<Shown>,
        scale: f32,
        scrolls: &'p Scrolls,
    ) -> Self {
        Self {
            tree,
            fonts,
            pictures,
            pen: Pen::new(scale),
            depth: DEEPEST,
            ground: None,
            window: Area {
                at: (0.0, 0.0),
                size: (0.0, 0.0),
            },
            tiles: MOST_TILES,
            scroll: (0.0, 0.0),
            scrolls,
            hits: Vec::new(),
        }
    }

    #[must_use]
    pub fn paint(mut self, root: &Fragment, scroll: Point, size: (f32, f32)) -> Painted {
        self.scroll = scroll;
        let window = Area {
            at: (0.0, 0.0),
            size,
        };
        self.window = window;
        let view = View {
            limit: Limit {
                area: self.pen.snap(&window),
                ..Limit::default()
            },
            window,
            ..View::default()
        };
        self.pen
            .fill(&window, Rgba::from_hex(0xFFFF_FFFF), view.limit);
        let at = (-scroll.0, -scroll.1);
        self.canvas(root, at, &view);
        let split = self.base(root, at, &view);
        let above = self.pen.marks.split_off(split);
        Painted {
            below: self.pen.marks,
            above,
            hits: self.hits,
        }
    }

    fn of(&self, fragment: &Fragment) -> &'p LayoutBox {
        &self.tree.boxes[fragment.id]
    }

    fn canvas(&mut self, root: &Fragment, at: Point, view: &View) {
        let is_plain = |found: &LayoutBox| {
            let paint = &found.style.paint;
            paint.background_color.alpha == 0
                && paint
                    .background_image
                    .iter()
                    .all(|image| *image == crate::css::kinds::Image::None)
        };
        let Some(top) = self.tree.boxes[root.id].children.first().copied() else {
            return;
        };
        let mut chosen = top;
        if is_plain(&self.tree.boxes[top]) {
            let body = self.tree.boxes[top].children.iter().find(|child| {
                let found = &self.tree.boxes[**child];
                found.source.is_some() && !is_plain(found)
            });
            match body {
                Some(body) => chosen = *body,
                None => return,
            }
        }
        self.ground = Some(chosen);
        let style = Rc::clone(&self.tree.boxes[chosen].style);
        let whole = Area {
            at,
            size: (root.reach.0.max(root.size.0), root.reach.1.max(root.size.1)),
        };
        let mut boxes = [whole; 3];
        if let Some(element) = root.children.iter().find(|child| child.fragment.id == top) {
            let border = Area {
                at: (at.0 + element.at.0, at.1 + element.at.1),
                size: element.fragment.size,
            };
            boxes[1] = border.inset(element.fragment.border);
            boxes[2] = boxes[1].inset(element.fragment.padding);
        }
        self.grounds(&style, boxes, &[(0.0, 0.0); 4], view, true);
    }

    fn is_later(&self, child: &Fragment, parent: &Fragment) -> Option<i32> {
        if matches!(child.piece, Piece::Words(_)) || child.id == parent.id {
            return None;
        }
        let style = &self.of(child).style;
        let shape = &style.shape;
        if shape.position != Position::Static {
            return Some(shape.z_index.unwrap_or(0));
        }
        if arranges(self.of(parent).style.shape.display) && shape.z_index.is_some() {
            return shape.z_index;
        }
        is_context(style).then_some(0)
    }

    fn is_whole(&self, child: &Fragment, parent: &Fragment) -> bool {
        let style = &self.of(child).style;
        if matches!(child.piece, Piece::Words(_)) {
            return false;
        }
        let has_level = style.shape.z_index.is_some()
            && (style.shape.position != Position::Static
                || arranges(self.of(parent).style.shape.display));
        has_level || is_context(style)
    }

    fn inside(&self, fragment: &Fragment, at: Point, view: &View) -> View {
        let found = self.of(fragment);
        let mut view = view.clone();
        if !matches!(fragment.piece, Piece::Box) {
            return self.ruled(fragment, view);
        }
        let style = &found.style;
        let shape = &style.shape;
        let cuts = hides(style)
            || shape.overflow_x == Overflow::Clip
            || shape.contain.paint
            || matches!(found.kind, Kind::Replaced(_));
        if cuts {
            let area = Area {
                at,
                size: fragment.size,
            };
            let inner = area.inset(fragment.border);
            let corners = borders::inner(&borders::corners(style, &area), fragment.border);
            view.limit = self.pen.limited(view.limit, &inner, &corners);
            if hides(style) {
                view.window = inner;
            }
        }
        self.ruled(fragment, view)
    }

    fn ruled(&self, fragment: &Fragment, mut view: View) -> View {
        let style = &self.of(fragment).style;
        let which = style.paint.decoration_line;
        if which != Decoration::default() && !matches!(fragment.piece, Piece::Words(_)) {
            let mut rules = view.rules.to_vec();
            rules.push(Rule {
                which,
                style: style.paint.decoration_style,
                color: style.paint.decoration_color.unwrap_or(style.text.color),
                thickness: style.paint.decoration_thickness,
                offset: style.text.underline_offset,
                size: style.text.font_size,
            });
            view.rules = rules.into();
        }
        view
    }

    fn collect<'f>(
        &self,
        fragment: &'f Fragment,
        at: Point,
        view: &View,
        out: &mut Vec<Later<'f>>,
    ) {
        if fragment.children.is_empty() {
            return;
        }
        let view = self.inside(fragment, at, view);
        for child in &fragment.children {
            let inner = &*child.fragment;
            let at = self.placed(fragment, at, child, &view);
            if let Some(level) = self.is_later(inner, fragment) {
                let mut view = view.clone();
                if self.of(inner).is_out() {
                    view.rules = Rc::default();
                }
                out.push(Later {
                    level,
                    fragment: inner,
                    at,
                    view: view.clone(),
                });
                if self.is_whole(inner, fragment) {
                    continue;
                }
                self.collect(inner, at, &view, out);
            } else {
                self.collect(inner, at, &view, out);
            }
        }
    }

    fn context(&mut self, fragment: &Fragment, at: Point, view: &View) {
        let Some(depth) = self.depth.checked_sub(1) else {
            return;
        };
        self.depth = depth;
        let style = Rc::clone(&self.of(fragment).style);
        if is_layer(&style) && !matches!(fragment.piece, Piece::Words(_)) {
            self.layer(fragment, &style, at, view);
        } else {
            self.contents(fragment, at, view);
        }
        self.depth = depth + 1;
    }

    fn placed(&self, parent: &Fragment, at: Point, child: &Placed, view: &View) -> Point {
        let mut at = (at.0 + child.at.0, at.1 + child.at.1);
        if matches!(child.fragment.piece, Piece::Words(_)) && self.scrolls.is_empty() {
            return at;
        }
        let style = &self.of(&child.fragment).style;
        let position = if child.fragment.id == parent.id {
            Position::Static
        } else {
            style.shape.position
        };
        if position == Position::Fixed && parent.id == self.tree.root {
            return (at.0 + self.scroll.0, at.1 + self.scroll.1);
        }
        let holder = self.of(parent);
        if matches!(parent.piece, Piece::Box)
            && holder.pseudo.is_none()
            && let Some(scroll) = holder.source.and_then(|id| self.scrolls.get(&id))
        {
            at = (at.0 - scroll.0, at.1 - scroll.1);
        }
        if position == Position::Sticky {
            let window = view.window;
            let (shape, size) = (&style.shape, child.fragment.size);
            let down = |edge: &Option<Length>| edge.as_ref().map(|edge| edge.at(window.size.1));
            let origin = (at.0 - child.at.0, at.1 - child.at.1);
            let end = origin.1 + parent.size.1 - parent.border[2] - parent.padding[2] - size.1;
            if let Some(bottom) = down(&shape.bottom) {
                let most = window.at.1 + window.size.1 - bottom - size.1;
                at.1 =
                    at.1.min(most.max(origin.1 + parent.border[0] + parent.padding[0]));
            }
            if let Some(top) = down(&shape.top) {
                at.1 = at.1.max((window.at.1 + top).min(end));
            }
        }
        at
    }

    fn stays(&self, fragment: &Fragment, parent: &Fragment) -> bool {
        if matches!(fragment.piece, Piece::Words(_)) {
            return false;
        }
        let position = self.of(fragment).style.shape.position;
        position == Position::Fixed && parent.id == self.tree.root
            || position == Position::Sticky
            || fragment
                .children
                .iter()
                .any(|child| self.stays(&child.fragment, fragment))
    }

    fn base(&mut self, root: &Fragment, at: Point, view: &View) -> usize {
        let mut later = Vec::new();
        self.collect(root, at, view, &mut later);
        later.sort_by_key(|later| (later.level, self.tree.order[later.fragment.id]));
        let (below, above) = later.split_at(later.partition_point(|later| later.level < 0));
        let mut split = None;
        for later in below {
            self.stacked(later);
        }
        self.phases(root, at, view);
        for later in above {
            if split.is_none() && self.stays(later.fragment, root) {
                split = Some(self.pen.marks.len());
            }
            self.stacked(later);
        }
        split.unwrap_or(self.pen.marks.len())
    }

    fn contents(&mut self, fragment: &Fragment, at: Point, view: &View) {
        let mut later = Vec::new();
        self.collect(fragment, at, view, &mut later);
        later.sort_by_key(|later| (later.level, self.tree.order[later.fragment.id]));
        self.decorate(fragment, at, view);
        let split = later.partition_point(|later| later.level < 0);
        let (below, above) = later.split_at(split);
        for later in below {
            self.stacked(later);
        }
        self.phases(fragment, at, view);
        for later in above {
            self.stacked(later);
        }
    }

    fn stacked(&mut self, later: &Later<'_>) {
        let style = &self.of(later.fragment).style;
        if is_context(style) || style.shape.z_index.is_some() {
            self.context(later.fragment, later.at, &later.view);
        } else {
            self.decorate(later.fragment, later.at, &later.view);
            self.phases(later.fragment, later.at, &later.view);
        }
    }

    fn phases(&mut self, fragment: &Fragment, at: Point, view: &View) {
        if fragment.children.is_empty() {
            self.rim(fragment, at, view);
            return;
        }
        for phase in [Phase::Blocks, Phase::Floats, Phase::Lines] {
            self.phase(fragment, at, view, phase);
        }
        self.rim(fragment, at, view);
    }

    fn whole(&mut self, fragment: &Fragment, at: Point, view: &View) {
        let Some(depth) = self.depth.checked_sub(1) else {
            return;
        };
        self.depth = depth;
        let view = View {
            rules: if matches!(fragment.piece, Piece::Box) {
                Rc::default()
            } else {
                Rc::clone(&view.rules)
            },
            ..view.clone()
        };
        self.decorate(fragment, at, &view);
        self.phases(fragment, at, &view);
        self.depth = depth + 1;
    }

    fn phase(&mut self, fragment: &Fragment, at: Point, view: &View, phase: Phase) {
        let Some(depth) = self.depth.checked_sub(1) else {
            return;
        };
        self.depth = depth;
        let view = self.inside(fragment, at, view);
        let is_arranged =
            arranges(self.of(fragment).style.shape.display) && matches!(fragment.piece, Piece::Box);
        for child in &fragment.children {
            let inner = &*child.fragment;
            let at = self.placed(fragment, at, child, &view);
            if self.is_later(inner, fragment).is_some() {
                continue;
            }
            let found = self.of(inner);
            match &inner.piece {
                Piece::Words(words) => {
                    if phase == Phase::Lines {
                        self.words(inner, words, at, &view);
                    }
                }
                Piece::Inline { .. } => {
                    if phase == Phase::Lines {
                        self.decorate(inner, at, &view);
                        self.phase(inner, at, &view, phase);
                        self.rim(inner, at, &view);
                    }
                }
                Piece::Box | Piece::Wrapper => {
                    if found.is_floating() && !is_arranged {
                        if phase == Phase::Floats {
                            self.whole(inner, at, &view);
                        }
                    } else if is_arranged || found.is_inline() && inner.id != fragment.id {
                        if phase == Phase::Lines {
                            self.whole(inner, at, &view);
                        }
                    } else {
                        if phase == Phase::Blocks {
                            self.decorate(inner, at, &view);
                        }
                        self.phase(inner, at, &view, phase);
                        if phase == Phase::Lines {
                            self.rim(inner, at, &view);
                        }
                    }
                }
            }
        }
        self.depth = depth + 1;
    }

    fn decorate(&mut self, fragment: &Fragment, at: Point, view: &View) {
        let found = self.of(fragment);
        let style = &found.style;
        if matches!(fragment.piece, Piece::Words(_) | Piece::Wrapper)
            || style.text.visibility != Visibility::Visible
            || fragment.id == self.tree.root
        {
            return;
        }
        let area = Area {
            at,
            size: fragment.size,
        };
        if area.size.0 <= 0.0 && area.size.1 <= 0.0 {
            return;
        }
        self.hit(fragment.id, style, &area, view);
        let corners = borders::corners(style, &area);
        let is_cell = style.shape.display == Display::Cell;
        let collapses =
            is_cell && style.text.border_collapse == crate::css::kinds::BorderCollapse::Collapse;
        self.shadows(style, &area, &corners, view);
        if self.ground != Some(fragment.id) {
            let padding = area.inset(fragment.border);
            let content = padding.inset(fragment.padding);
            self.grounds(style, [area, padding, content], &corners, view, false);
        }
        self.inner_shadows(
            style,
            &area.inset(fragment.border),
            &borders::inner(&corners, fragment.border),
            view,
        );
        if !collapses {
            self.borders(fragment, style, &area, &corners, view);
        }
        if let Kind::Replaced(replaced) = &found.kind {
            let content = area.inset(fragment.border).inset(fragment.padding);
            self.replaced(replaced, style, &content, found, view);
        }
    }

    fn hit(&mut self, id: BoxId, style: &Style, area: &Area, view: &View) {
        if style.text.pointer_events == PointerEvents::None {
            return;
        }
        let (left, top) = area.at;
        let (right, bottom) = (left + area.size.0, top + area.size.1);
        self.hits.push(Hit {
            id,
            corners: [(left, top), (right, top), (right, bottom), (left, bottom)],
            limit: view.limit.area,
        });
    }

    fn rim(&mut self, fragment: &Fragment, at: Point, view: &View) {
        for line in &fragment.lines {
            self.table_line(line, at, view);
        }
        let style = Rc::clone(&self.of(fragment).style);
        if style.text.visibility == Visibility::Visible
            && matches!(fragment.piece, Piece::Box | Piece::Inline { .. })
        {
            let area = Area {
                at,
                size: fragment.size,
            };
            self.outline(&style, &area, view);
        }
    }

    fn replaced(
        &mut self,
        replaced: &Replaced,
        style: &Style,
        content: &Area,
        found: &LayoutBox,
        view: &View,
    ) {
        match replaced {
            Replaced::Picture(address) => {
                let Some(picture) = (self.pictures)(address) else {
                    return;
                };
                let corners = borders::corners(style, content);
                let limit = self.pen.limited(view.limit, content, &corners);
                let natural = grounds::whole_size(&found.natural, content.size);
                let size = grounds::fitted(style.paint.object_fit, natural, content.size);
                let place = &style.paint.object_position;
                let at = (
                    content.at.0 + place.0.at(content.size.0 - size.0),
                    content.at.1 + place.1.at(content.size.1 - size.1),
                );
                self.shown(&picture, &Area { at, size }, limit);
            }
            Replaced::Drawing(drawing) => {
                let limit = if style.shape.overflow_x == Overflow::Visible {
                    view.limit
                } else {
                    let corners = borders::corners(style, content);
                    self.pen.limited(view.limit, content, &corners)
                };
                self.drawing(drawing, content, limit);
            }
            _ => self.control(replaced, style, content, found, view),
        }
    }

    fn layer(&mut self, fragment: &Fragment, style: &Style, at: Point, view: &View) {
        let effects = &style.effects;
        let area = Area {
            at,
            size: fragment.size,
        };
        let bend = if transforms(style) {
            let Some(bend) = shades::matrix(style, &area, self.pen.scale) else {
                return;
            };
            if effects.backface == Backface::Hidden && shades::is_mirrored(&bend) {
                return;
            }
            if let Some(slide) = shades::slide(&bend, self.pen.scale)
                && is_bare(style)
            {
                let at = (at.0 + slide.0, at.1 + slide.1);
                self.contents(fragment, at, view);
                return;
            }
            Some(bend)
        } else {
            None
        };
        let mut inner = view.clone();
        if bend.is_some() {
            inner.limit = Limit {
                area: EVERYWHERE,
                round: None,
            };
        }
        let passes = shades::passes(&effects.filter, self.pen.scale);
        let spread = passes.iter().map(|pass| pass.blur).fold(0.0, f32::max);
        if spread > 0.0 && bend.is_none() {
            let more = self.pen.whole(spread * 3.0 / self.pen.scale);
            inner.limit = Limit {
                area: view.limit.area.shrink(-more),
                round: None,
            };
        }
        self.backdrop(style, &area, view);
        let first = self.hits.len();
        let count = passes.len().max(1);
        let opened: Vec<usize> = (0..count).map(|_| self.pen.open()).collect();
        self.contents(fragment, at, &inner);
        if let Some(forward) = bend.as_ref().and_then(Matrix::inverse) {
            let scale = self.pen.scale;
            for hit in self.hits.iter_mut().skip(first) {
                hit.bend(&forward, scale, view.limit.area);
            }
        }
        self.cut(style, &area);
        for (index, start) in opened.iter().rev().enumerate() {
            let is_last = index + 1 == count;
            let finish = Finish {
                effects: passes
                    .get(index)
                    .copied()
                    .unwrap_or(choscormobile_ui::Effects::NONE),
                blending: if is_last {
                    shades::blending(effects.mix_blend)
                } else {
                    Blending::Normal
                },
                bend: bend.filter(|_| is_last).map(Into::into),
            };
            let limit = if is_last { view.limit } else { inner.limit };
            let opacity = if is_last {
                style.paint.opacity * shades::strength(&effects.filter)
            } else {
                1.0
            };
            self.pen.close(*start, finish, limit, opacity);
        }
    }

    fn words(&mut self, fragment: &Fragment, words: &Words, at: Point, view: &View) {
        let style = if let Some((_, style)) = &self.of(fragment).marker {
            Rc::clone(style)
        } else {
            Rc::clone(&self.of(fragment).style)
        };
        if style.text.visibility != Visibility::Visible {
            return;
        }
        let area = Area {
            at,
            size: fragment.size,
        };
        self.hit(fragment.id, &style, &area, view);
        let baseline = at.1 + words.choice.ascent;
        let color = style.text.text_fill.unwrap_or(style.text.color);
        for shadow in style.text.text_shadow.iter().rev() {
            self.word_shadow(words, (at.0, baseline), shadow, view);
        }
        for rule in view.rules.iter() {
            self.rule(rule, &area, baseline, words, view, false);
        }
        self.letters(words, (at.0, baseline), color, view.limit);
        for rule in view.rules.iter() {
            self.rule(rule, &area, baseline, words, view, true);
        }
    }
}

pub type Marks = Vec<Mark>;
