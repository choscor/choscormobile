mod align;
mod block;
mod cells;
mod counting;
mod flex;
mod floats;
mod grid;
mod inline;
mod intrinsic;
mod slots;
mod table;
mod tracks;
pub mod tree;

use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::css::kinds::{BoxSizing, Direction, Display, LineStyle, Overflow, Position};
use crate::css::properties::Style;
use crate::css::values::{Extent, Length};
use crate::fonts::{Choice, Fonts, Letter};
use choscormobile_ui::Rgba;
use tree::{BoxId, Kind, LayoutBox, Tree};

pub type Point = (f32, f32);

const MOST_KEPT: usize = 4;
const DEEPEST: u16 = 300;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Room {
    pub basis: f32,
    pub width: f32,
    pub height: Option<f32>,
    pub fixed: (Option<f32>, Option<f32>),
    pub shrinks: bool,
    pub is_free: bool,
}

#[derive(Clone, Debug)]
pub struct Words {
    pub text: String,
    pub letters: Vec<Letter>,
    pub choice: Choice,
}

#[derive(Clone, Debug)]
pub enum Piece {
    Box,
    Inline { starts: bool, ends: bool },
    Words(Words),
    Wrapper,
}

#[derive(Clone, Copy, Debug)]
pub struct Waiting {
    pub id: BoxId,
    pub at: Point,
    pub lean: Point,
}

#[derive(Clone, Debug)]
pub struct Placed {
    pub at: Point,
    pub fragment: Rc<Fragment>,
}

#[derive(Clone, Debug)]
pub struct Fragment {
    pub id: BoxId,
    pub size: (f32, f32),
    pub border: [f32; 4],
    pub padding: [f32; 4],
    pub piece: Piece,
    pub children: Vec<Placed>,
    pub baselines: Option<(f32, f32)>,
    pub waiting: Vec<Waiting>,
    pub reach: (f32, f32),
    pub lines: Vec<Line>,
}

#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub at: Point,
    pub size: (f32, f32),
    pub style: LineStyle,
    pub color: Rgba,
    pub is_across: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Widths {
    pub least: f32,
    pub most: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub margin: [Option<f32>; 4],
    pub border: [f32; 4],
    pub padding: [f32; 4],
}

type Kept = BTreeMap<BoxId, Vec<(Room, Rc<Fragment>)>>;

pub struct Layouter<'l> {
    pub tree: &'l Tree,
    pub fonts: &'l Fonts,
    pub view: (f32, f32),
    kept: RefCell<Kept>,
    widths: RefCell<BTreeMap<BoxId, Widths>>,
    depth: RefCell<u16>,
}

impl Frame {
    #[must_use]
    pub fn of(style: &Style, basis: f32) -> Self {
        let shape = &style.shape;
        let margin = |margin: &Option<Length>| margin.as_ref().map(|length| length.at(basis));
        let padding = |padding: &Length| padding.at(basis).max(0.0);
        Self {
            margin: [
                margin(&shape.margin_top),
                margin(&shape.margin_right),
                margin(&shape.margin_bottom),
                margin(&shape.margin_left),
            ],
            border: [
                shape.border_top_width,
                shape.border_right_width,
                shape.border_bottom_width,
                shape.border_left_width,
            ],
            padding: [
                padding(&shape.padding_top),
                padding(&shape.padding_right),
                padding(&shape.padding_bottom),
                padding(&shape.padding_left),
            ],
        }
    }

    #[must_use]
    pub fn margin(&self, side: usize) -> f32 {
        self.margin[side].unwrap_or(0.0)
    }

    #[must_use]
    pub fn margins_across(&self) -> f32 {
        self.margin(1) + self.margin(3)
    }

    #[must_use]
    pub fn margins_down(&self) -> f32 {
        self.margin(0) + self.margin(2)
    }

    #[must_use]
    pub fn across(&self) -> f32 {
        self.border[1] + self.border[3] + self.padding[1] + self.padding[3]
    }

    #[must_use]
    pub fn down(&self) -> f32 {
        self.border[0] + self.border[2] + self.padding[0] + self.padding[2]
    }

    #[must_use]
    pub fn start(&self) -> Point {
        (
            self.border[3] + self.padding[3],
            self.border[0] + self.padding[0],
        )
    }
}

impl Waiting {
    const fn new(id: BoxId, at: Point) -> Self {
        Self {
            id,
            at,
            lean: (0.0, 0.0),
        }
    }

    const fn moved(mut self, by: Point) -> Self {
        self.at = (self.at.0 + by.0, self.at.1 + by.1);
        self
    }
}

impl Fragment {
    #[must_use]
    pub const fn plain(id: BoxId, size: (f32, f32)) -> Self {
        Self {
            id,
            size,
            border: [0.0; 4],
            padding: [0.0; 4],
            piece: Piece::Box,
            children: Vec::new(),
            baselines: None,
            waiting: Vec::new(),
            reach: size,
            lines: Vec::new(),
        }
    }

    #[must_use]
    pub fn framed(id: BoxId, size: (f32, f32), frame: &Frame) -> Self {
        Self {
            border: frame.border,
            padding: frame.padding,
            ..Self::plain(id, size)
        }
    }

    pub fn place(&mut self, at: Point, fragment: Rc<Fragment>) {
        self.waiting
            .extend(fragment.waiting.iter().map(|waiting| waiting.moved(at)));
        self.children.push(Placed { at, fragment });
    }
}

#[expect(clippy::cast_precision_loss)]
const fn to_f32(count: usize) -> f32 {
    count as f32
}

pub fn hides(style: &Style) -> bool {
    !matches!(style.shape.overflow_x, Overflow::Visible | Overflow::Clip)
}

pub fn holds_positioned(style: &Style) -> bool {
    style.shape.position != Position::Static || holds_fixed(style)
}

pub fn holds_fixed(style: &Style) -> bool {
    let effects = &style.effects;
    !effects.transform.is_empty()
        || effects.translate.is_some()
        || effects.scale.is_some()
        || effects.rotate != 0.0
        || !effects.filter.is_empty()
        || !effects.backdrop.is_empty()
        || effects
            .will_change
            .iter()
            .any(|name| **name == *"transform")
        || style.shape.contain.paint
        || style.shape.contain.layout
}

pub fn is_right_to_left(style: &Style) -> bool {
    style.text.direction == Direction::RightToLeft
}

impl<'l> Layouter<'l> {
    #[must_use]
    pub fn new(tree: &'l Tree, fonts: &'l Fonts, view: (f32, f32)) -> Self {
        Self {
            tree,
            fonts,
            view,
            kept: RefCell::default(),
            widths: RefCell::default(),
            depth: RefCell::new(DEEPEST),
        }
    }

    #[must_use]
    pub fn run(&self) -> Rc<Fragment> {
        let (width, height) = self.view;
        let room = Room {
            basis: width,
            width,
            height: Some(height),
            fixed: (Some(width), None),
            ..Room::default()
        };
        let mut whole = Fragment::clone(&self.place(self.tree.root, &room));
        whole.size.1 = whole.size.1.max(height);
        let waiting = core::mem::take(&mut whole.waiting);
        self.settle(&mut whole, waiting, (0.0, 0.0), self.view);
        reach(&mut whole, self.tree);
        Rc::new(whole)
    }

    fn of(&self, id: BoxId) -> &'l LayoutBox {
        &self.tree.boxes[id]
    }

    fn style(&self, id: BoxId) -> &'l Style {
        &self.tree.boxes[id].style
    }

    fn is_root_element(&self, id: BoxId) -> bool {
        self.of(self.tree.root).children.contains(&id)
    }

    pub fn place(&self, id: BoxId, room: &Room) -> Rc<Fragment> {
        if let Some(kept) = self.kept.borrow().get(&id)
            && let Some((_, fragment)) = kept.iter().find(|(known, _)| known == room)
        {
            return Rc::clone(fragment);
        }
        let Some(depth) = self.depth.borrow().checked_sub(1) else {
            return Rc::new(Fragment::plain(id, (0.0, 0.0)));
        };
        *self.depth.borrow_mut() = depth;
        let fragment = Rc::new(self.fresh(id, room));
        *self.depth.borrow_mut() = depth + 1;
        let mut kept = self.kept.borrow_mut();
        let list = kept.entry(id).or_default();
        if list.len() >= MOST_KEPT {
            list.remove(0);
        }
        list.push((*room, Rc::clone(&fragment)));
        fragment
    }

    fn fresh(&self, id: BoxId, room: &Room) -> Fragment {
        let found = self.of(id);
        let frame = Frame::of(&found.style, room.basis);
        let mut fragment = match &found.kind {
            Kind::Replaced(_) => self.replaced(id, room, &frame),
            _ => match found.style.shape.display {
                Display::Flex | Display::InlineFlex => self.flex(id, room, &frame),
                Display::OldFlex | Display::InlineOldFlex
                    if found.style.shape.line_clamp.is_none() =>
                {
                    self.flex(id, room, &frame)
                }
                Display::Grid | Display::InlineGrid => self.grid(id, room, &frame),
                Display::Table | Display::InlineTable => self.table(id, room, &frame),
                _ => self.block_root(id, room, &frame),
            },
        };
        self.hold(&mut fragment);
        reach(&mut fragment, self.tree);
        fragment
    }

    fn hold(&self, fragment: &mut Fragment) {
        let style = self.style(fragment.id);
        if fragment.waiting.is_empty() || !holds_positioned(style) {
            return;
        }
        let all = core::mem::take(&mut fragment.waiting);
        let keeps_fixed = holds_fixed(style);
        let (ours, others): (Vec<Waiting>, Vec<Waiting>) = all.into_iter().partition(|waiting| {
            keeps_fixed || self.style(waiting.id).shape.position != Position::Fixed
        });
        fragment.waiting = others;
        let [top, right, bottom, left] = fragment.border;
        let area = (
            fragment.size.0 - left - right,
            fragment.size.1 - top - bottom,
        );
        self.settle(fragment, ours, (left, top), area);
    }

    fn settle(
        &self,
        fragment: &mut Fragment,
        mut waiting: Vec<Waiting>,
        origin: Point,
        area: (f32, f32),
    ) {
        while !waiting.is_empty() {
            for waiting in core::mem::take(&mut waiting) {
                self.absolute(fragment, &waiting, origin, area);
            }
            let style = self.style(fragment.id);
            let is_root = fragment.id == self.tree.root;
            let all = core::mem::take(&mut fragment.waiting);
            let (ours, others): (Vec<Waiting>, Vec<Waiting>) =
                all.into_iter().partition(|waiting| {
                    is_root
                        || holds_fixed(style)
                        || self.style(waiting.id).shape.position != Position::Fixed
                });
            fragment.waiting = others;
            waiting = ours;
        }
    }

    fn absolute(
        &self,
        parent: &mut Fragment,
        waiting: &Waiting,
        origin: Point,
        (width, height): (f32, f32),
    ) {
        let style = self.style(waiting.id);
        let shape = &style.shape;
        let frame = Frame::of(style, width);
        let side = |length: &Option<Length>, basis| length.as_ref().map(|length| length.at(basis));
        let (left, right) = (side(&shape.left, width), side(&shape.right, width));
        let (top, bottom) = (side(&shape.top, height), side(&shape.bottom, height));
        let is_replaced = matches!(self.of(waiting.id).kind, Kind::Replaced(_));
        let is_table = matches!(shape.display, Display::Table | Display::InlineTable);
        let static_x = waiting.at.0 - origin.0;
        let static_y = waiting.at.1 - origin.1;
        let across = match (left, right) {
            (Some(left), Some(right)) => width - left - right,
            (Some(left), None) => width - left,
            (None, Some(right)) => width - right,
            (None, None) if waiting.lean.0 == 0.0 => width - static_x,
            (None, None) => width,
        };
        let stretches = !is_replaced && !is_table;
        let fits = |length: &Extent<Length>| matches!(length, Extent::Auto);
        let has_ratio = shape.ratio.value.is_some();
        let fixed_height = match (top, bottom) {
            (Some(top), Some(bottom)) if fits(&shape.height) && stretches && !has_ratio => {
                let height = height - top - bottom - frame.margins_down();
                Some(self.limit_height(style, &frame, height.max(frame.down()), Some(height)))
            }
            _ => None,
        };
        let room = Room {
            basis: width,
            width: across.max(0.0),
            height: Some(height),
            fixed: (None, fixed_height),
            shrinks: !stretches || left.is_none() || right.is_none(),
            is_free: false,
        };
        let fragment = self.place(waiting.id, &room);
        let (own_width, own_height) = fragment.size;
        let axis = |start: Option<f32>,
                    end: Option<f32>,
                    whole: f32,
                    own: f32,
                    margins: (Option<f32>, Option<f32>),
                    (place, lean): Point| {
            let fallback = |outer: f32| place - outer * lean;
            let (before, after) = (margins.0.unwrap_or(0.0), margins.1.unwrap_or(0.0));
            match (start, end) {
                (Some(start), Some(end)) => {
                    let free = whole - start - end - own - before - after;
                    match margins {
                        (None, None) => start + (free / 2.0).max(0.0),
                        (None, Some(_)) => start + free,
                        _ => start + before,
                    }
                }
                (Some(start), None) => start + before,
                (None, Some(end)) => whole - end - own - after,
                (None, None) => fallback(own + before + after) + before,
            }
        };
        let x = if left.is_some() && right.is_some() && is_right_to_left(style) {
            let margins = (frame.margin[1], frame.margin[3]);
            width - own_width - axis(right, left, width, own_width, margins, (0.0, 0.0))
        } else {
            let margins = (frame.margin[3], frame.margin[1]);
            axis(
                left,
                right,
                width,
                own_width,
                margins,
                (static_x, waiting.lean.0),
            )
        };
        let margins = (frame.margin[0], frame.margin[2]);
        let y = axis(
            top,
            bottom,
            height,
            own_height,
            margins,
            (static_y, waiting.lean.1),
        );
        parent.place((origin.0 + x, origin.1 + y), fragment);
    }

    fn shift(&self, id: BoxId, basis: (f32, Option<f32>)) -> Point {
        let found = self.of(id);
        let style = &found.style;
        if style.shape.position != Position::Relative || matches!(found.kind, Kind::Text(_)) {
            return (0.0, 0.0);
        }
        let across = |length: &Option<Length>| length.as_ref().map(|length| length.at(basis.0));
        let down = |length: &Option<Length>| length.as_ref()?.at_known(basis.1);
        let x = match (across(&style.shape.left), across(&style.shape.right)) {
            (Some(_), Some(right)) if is_right_to_left(style) => -right,
            (Some(left), _) => left,
            (None, Some(right)) => -right,
            _ => 0.0,
        };
        let y = match (down(&style.shape.top), down(&style.shape.bottom)) {
            (Some(top), _) => top,
            (None, Some(bottom)) => -bottom,
            _ => 0.0,
        };
        (x, y)
    }

    fn sized(&self, id: BoxId, extent: &Extent<Length>, frame: &Frame, room: &Room) -> Option<f32> {
        let edges = frame.across();
        let stretch = room.width - frame.margins_across();
        Some(match extent {
            Extent::Auto | Extent::None => return None,
            Extent::Length(length) => {
                let value = length.at(room.basis).max(0.0);
                if self.style(id).shape.box_sizing == BoxSizing::Border {
                    value.max(edges)
                } else {
                    value + edges
                }
            }
            Extent::MinContent | Extent::MaxContent | Extent::FitContent(_)
                if matches!(self.of(id).kind, Kind::Replaced(_)) =>
            {
                return None;
            }
            Extent::MinContent => self.widths(id).least,
            Extent::MaxContent => self.widths(id).most,
            Extent::FitContent(limit) => {
                let widths = self.widths(id);
                let limit = limit
                    .as_ref()
                    .map_or(stretch, |limit| limit.at(room.basis) + edges);
                widths.most.min(widths.least.max(limit))
            }
            Extent::Stretch => stretch.max(edges),
        })
    }

    fn limit_width(&self, id: BoxId, frame: &Frame, room: &Room, width: f32) -> f32 {
        let shape = &self.style(id).shape;
        let most = self.sized(id, &shape.max_width, frame, room);
        let least = self.sized(id, &shape.min_width, frame, room);
        width
            .min(most.unwrap_or(f32::INFINITY))
            .max(least.unwrap_or(0.0))
            .max(frame.across())
    }

    fn outer_width(&self, id: BoxId, frame: &Frame, room: &Room) -> f32 {
        if let Some(width) = room.fixed.0 {
            return width;
        }
        let style = self.style(id);
        let shape = &style.shape;
        let width = self
            .sized(id, &shape.width, frame, room)
            .or_else(|| self.width_from_ratio(style, frame, room));
        let width = width.unwrap_or_else(|| {
            let stretch = room.width - frame.margins_across();
            if room.shrinks {
                let widths = self.widths(id);
                widths.most.min(widths.least.max(stretch))
            } else {
                stretch
            }
        });
        self.limit_width(id, frame, room, width)
    }

    fn width_from_ratio(&self, style: &Style, frame: &Frame, room: &Room) -> Option<f32> {
        let ratio = style.shape.ratio.value?;
        let height = room
            .fixed
            .1
            .or_else(|| self.stated_height(style, frame, room.height))?;
        let _ = self;
        Some(if style.shape.box_sizing == BoxSizing::Border {
            height * ratio
        } else {
            (height - frame.down()) * ratio + frame.across()
        })
    }

    fn stated_height(&self, style: &Style, frame: &Frame, basis: Option<f32>) -> Option<f32> {
        self.height_of(&style.shape.height, style, frame, basis)
    }

    fn height_of(
        &self,
        extent: &Extent<Length>,
        style: &Style,
        frame: &Frame,
        basis: Option<f32>,
    ) -> Option<f32> {
        let _ = self;
        let value = match extent {
            Extent::Length(length) => length.at_known(basis)?.max(0.0),
            Extent::Stretch => return Some((basis? - frame.margins_down()).max(frame.down())),
            _ => return None,
        };
        Some(if style.shape.box_sizing == BoxSizing::Border {
            value.max(frame.down())
        } else {
            value + frame.down()
        })
    }

    fn limit_height(&self, style: &Style, frame: &Frame, height: f32, basis: Option<f32>) -> f32 {
        let shape = &style.shape;
        let most = self.height_of(&shape.max_height, style, frame, basis);
        let least = self.height_of(&shape.min_height, style, frame, basis);
        height
            .min(most.unwrap_or(f32::INFINITY))
            .max(least.unwrap_or(0.0))
            .max(frame.down())
    }

    fn known_height(&self, id: BoxId, frame: &Frame, room: &Room, width: f32) -> Option<f32> {
        if let Some(height) = room.fixed.1 {
            return Some(height);
        }
        let style = self.style(id);
        if room.is_free {
            return None;
        }
        let height = self
            .stated_height(style, frame, room.height)
            .or_else(|| ratio_height(style, frame, width))?;
        Some(self.limit_height(style, frame, height, room.height))
    }

    fn outer_height(&self, id: BoxId, frame: &Frame, room: &Room, width: f32, content: f32) -> f32 {
        if let Some(height) = room.fixed.1 {
            return height;
        }
        let style = self.style(id);
        let natural = content + frame.down();
        if room.is_free {
            return natural;
        }
        let stated = self.stated_height(style, frame, room.height);
        let height = match (stated, ratio_height(style, frame, width)) {
            (Some(stated), _) if style.shape.display == Display::Cell => stated.max(natural),
            (Some(stated), _) => stated,
            (None, Some(ratio)) if hides(style) => ratio,
            (None, Some(ratio)) => ratio.max(natural),
            (None, None) => natural,
        };
        self.limit_height(style, frame, height, room.height)
    }

    fn replaced(&self, id: BoxId, room: &Room, frame: &Frame) -> Fragment {
        let found = self.of(id);
        let style = &found.style;
        let shape = &style.shape;
        let natural = found.natural;
        let stated = shape.ratio;
        let ratio = if stated.is_auto {
            natural.ratio.or(stated.value)
        } else {
            stated.value.or(natural.ratio)
        };
        let (across, down) = (frame.across(), frame.down());
        let width = room
            .fixed
            .0
            .or_else(|| self.sized(id, &shape.width, frame, room));
        let height = room
            .fixed
            .1
            .or_else(|| self.stated_height(style, frame, room.height));
        let most = self.sized(id, &shape.max_width, frame, room);
        let least = self.sized(id, &shape.min_width, frame, room);
        let clamp = |width: f32| {
            width
                .min(most.unwrap_or(f32::INFINITY))
                .max(least.unwrap_or(0.0))
                .max(across)
        };
        let tall = |height: f32| self.limit_height(style, frame, height, room.height);
        let plain_width = natural
            .width
            .or_else(|| Some(natural.height? * ratio?))
            .unwrap_or_else(|| {
                if ratio.is_some() {
                    (room.width - frame.margins_across() - across).max(0.0)
                } else {
                    300.0_f32.min(room.width)
                }
            });
        let size = match (width, height) {
            (Some(width), Some(height)) => {
                let width = if room.fixed.0.is_some() {
                    width
                } else {
                    clamp(width)
                };
                let height = if room.fixed.1.is_some() {
                    height
                } else {
                    tall(height)
                };
                (width, height)
            }
            (Some(width), None) => {
                let width = if room.fixed.0.is_some() {
                    width
                } else {
                    clamp(width)
                };
                let height = match ratio {
                    Some(ratio) => (width - across) / ratio,
                    None => natural.height.unwrap_or(150.0),
                };
                (width, tall(height + down))
            }
            (None, Some(height)) => {
                let height = if room.fixed.1.is_some() {
                    height
                } else {
                    tall(height)
                };
                let width = ratio.map_or(plain_width, |ratio| (height - down) * ratio);
                (clamp(width + across), height)
            }
            (None, None) => {
                let first = plain_width + across;
                let width = clamp(first);
                let height = ratio
                    .map(|ratio| (width - across) / ratio)
                    .or(natural.height)
                    .unwrap_or(150.0);
                let height = height + down;
                let limited = tall(height);
                match ratio {
                    Some(ratio) if limited != height && width == first => {
                        (clamp((limited - down) * ratio + across), limited)
                    }
                    _ => (width, limited),
                }
            }
        };
        Fragment::framed(id, size, frame)
    }
}

fn ratio_height(style: &Style, frame: &Frame, width: f32) -> Option<f32> {
    let ratio = style.shape.ratio.value?;
    Some(if style.shape.box_sizing == BoxSizing::Border {
        width / ratio
    } else {
        (width - frame.across()) / ratio + frame.down()
    })
}

fn reach(fragment: &mut Fragment, tree: &Tree) {
    let mut reach = fragment.size;
    for child in &fragment.children {
        let inner = &child.fragment;
        let style = &tree.boxes[inner.id].style;
        let own = if matches!(inner.piece, Piece::Box) && hides(style) {
            inner.size
        } else {
            inner.reach
        };
        reach.0 = reach.0.max(child.at.0 + own.0);
        reach.1 = reach.1.max(child.at.1 + own.1);
    }
    fragment.reach = reach;
}
