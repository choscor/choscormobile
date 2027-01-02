use alloc::rc::Rc;
use alloc::vec::Vec;

use super::floats::Floats;
use super::tree::{BoxId, Kind};
use super::{
    Fragment, Frame, Layouter, Piece, Placed, Point, Room, Waiting, Words, hides, is_right_to_left,
};
use crate::css::kinds::{Clear, Display, Float, LineHeight, Overflow, TextAlign};

const MARKER_GAP: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default)]
struct Strut {
    most: f32,
    least: f32,
}

#[derive(Default)]
pub struct Flow {
    pub floats: Floats,
    pub y: f32,
    strut: Strut,
    first: Option<f32>,
    pub children: Vec<Placed>,
    pub waiting: Vec<Waiting>,
    pub baselines: Option<(f32, f32)>,
    pub lines_left: Option<i32>,
}

impl Strut {
    const fn add(&mut self, margin: f32) {
        self.most = self.most.max(margin);
        self.least = self.least.min(margin);
    }

    fn sum(self) -> f32 {
        self.most + self.least
    }
}

impl Flow {
    pub fn commit(&mut self) -> f32 {
        self.y += self.strut.sum();
        self.strut = Strut::default();
        self.first.get_or_insert(self.y);
        self.y
    }

    pub fn soon(&self) -> f32 {
        self.y + self.strut.sum()
    }

    pub fn note(&mut self, first: f32, last: f32) {
        self.baselines = Some((self.baselines.map_or(first, |(first, _)| first), last));
    }

    pub fn place(&mut self, at: Point, fragment: Rc<Fragment>) {
        for waiting in &fragment.waiting {
            self.waiting.push(waiting.moved(at));
        }
        self.children.push(Placed { at, fragment });
    }

    fn hand_over(&mut self, fragment: &mut Fragment, origin: Point) {
        for child in self.children.drain(..) {
            fragment.children.push(Placed {
                at: (child.at.0 - origin.0, child.at.1 - origin.1),
                fragment: child.fragment,
            });
        }
        for waiting in self.waiting.drain(..) {
            fragment.waiting.push(waiting.moved((-origin.0, -origin.1)));
        }
        fragment.baselines = self
            .baselines
            .map(|(first, last)| (first - origin.1, last - origin.1));
    }
}

#[derive(Clone, Copy)]
pub struct Column {
    pub x: f32,
    pub width: f32,
    pub height: Option<f32>,
}

impl Layouter<'_> {
    pub(super) fn is_independent(&self, id: BoxId) -> bool {
        let found = self.of(id);
        let shape = &found.style.shape;
        matches!(found.kind, Kind::Replaced(_))
            || !matches!(
                shape.display,
                Display::Block | Display::ListItem | Display::Inline
            )
            || shape.overflow_x != Overflow::Visible && shape.overflow_x != Overflow::Clip
            || shape.contain.layout
            || shape.contain.paint
            || shape.contain.size
            || shape.contain.inline_size
            || shape.container_kind != crate::css::kinds::ContainerKind::Normal
            || shape.column_count.is_some()
            || shape.column_width.is_some()
    }

    pub(super) fn block_root(&self, id: BoxId, room: &Room, frame: &Frame) -> Fragment {
        let width = self.outer_width(id, frame, room);
        let (x, y) = frame.start();
        let inner = (width - frame.across()).max(0.0);
        let height = self.known_height(id, frame, room, width);
        let mut flow = Flow {
            y,
            lines_left: self.style(id).shape.line_clamp,
            ..Flow::default()
        };
        let column = Column {
            x,
            width: inner,
            height: height.map(|height| (height - frame.down()).max(0.0)),
        };
        let content = if self.style(id).shape.contain.size {
            0.0
        } else {
            self.contents(id, &column, &mut flow);
            self.add_marker(id, &column, y, &mut flow);
            let end = flow.soon().max(y);
            flow.floats.clear(Clear::Both).unwrap_or(end).max(end) - y
        };
        let height = self.outer_height(id, frame, room, width, content);
        let mut fragment = Fragment::framed(id, (width, height), frame);
        flow.hand_over(&mut fragment, (0.0, 0.0));
        fragment
    }

    fn contents(&self, id: BoxId, column: &Column, flow: &mut Flow) {
        let children = &self.of(id).children;
        let is_inline = children.iter().any(|child| self.of(*child).is_inline());
        if is_inline {
            self.lines(id, column, flow);
            return;
        }
        for child in children {
            let found = self.of(*child);
            if found.is_out() {
                flow.waiting
                    .push(Waiting::new(*child, (column.x, flow.soon())));
            } else if found.is_floating() {
                let y = flow.soon();
                self.float(*child, y, column, flow);
            } else {
                self.child(*child, column, flow, id);
            }
        }
    }

    pub(super) fn child(&self, id: BoxId, column: &Column, flow: &mut Flow, parent: BoxId) {
        if flow.lines_left == Some(0) {
            return;
        }
        if self.is_independent(id) {
            self.beside(id, column, flow, parent);
        } else {
            self.in_flow(id, column, flow, parent);
        }
    }

    pub(super) const fn float_room(column: &Column) -> Room {
        Room {
            basis: column.width,
            width: column.width,
            height: column.height,
            fixed: (None, None),
            shrinks: true,
            is_free: false,
        }
    }

    pub(super) fn float(&self, id: BoxId, y: f32, column: &Column, flow: &mut Flow) {
        let style = self.style(id);
        let fragment = self.place(id, &Self::float_room(column));
        let frame = Frame::of(style, column.width);
        let size = (
            fragment.size.0 + frame.margins_across(),
            fragment.size.1 + frame.margins_down(),
        );
        let y = flow.floats.clear(style.shape.clear).unwrap_or(y).max(y);
        let is_left = style.shape.float == Float::Left;
        let right = column.x + column.width;
        let (x, y) = flow.floats.add(y, size, column.x, right, is_left);
        let shift = self.shift(id, (column.width, column.height));
        let at = (x + frame.margin(3) + shift.0, y + frame.margin(0) + shift.1);
        flow.place(at, fragment);
    }

    fn across(
        &self,
        id: BoxId,
        parent: BoxId,
        frame: &Frame,
        width: f32,
        (left, right): (f32, f32),
    ) -> f32 {
        let free = right - left - width - frame.margins_across();
        let parent = self.style(parent);
        match (frame.margin[3], frame.margin[1]) {
            (None, None) => left + (free / 2.0).max(0.0),
            (None, Some(_)) => left + free.max(0.0),
            (Some(margin), None) => left + margin,
            (Some(margin), Some(_)) => {
                let is_nameless = self.of(id).source.is_none();
                let align = parent.text.text_align;
                match align {
                    TextAlign::WebkitCenter if !is_nameless => {
                        left + margin + (free / 2.0).max(0.0)
                    }
                    _ if is_right_to_left(parent) => left + margin + free,
                    _ => left + margin,
                }
            }
        }
    }

    fn beside(&self, id: BoxId, column: &Column, flow: &mut Flow, parent: BoxId) {
        let style = self.style(id);
        let frame = Frame::of(style, column.width);
        flow.strut.add(frame.margin(0));
        if let Some(clear) = flow.floats.clear(style.shape.clear)
            && clear > flow.soon()
        {
            flow.y = clear;
            flow.strut = Strut::default();
        }
        let y = flow.commit();
        let is_table = matches!(style.shape.display, Display::Table);
        let (left, right) = (column.x, column.x + column.width);
        let mut room = Room {
            basis: column.width,
            width: column.width,
            height: column.height,
            fixed: (None, None),
            shrinks: is_table,
            is_free: false,
        };
        let mut top = y;
        let mut band = (left, right);
        if !flow.floats.is_empty() {
            loop {
                band = flow.floats.band(top, 1.0, left, right);
                let margins = (
                    (band.0 - left - frame.margin(3)).max(0.0),
                    (right - band.1 - frame.margin(1)).max(0.0),
                );
                room.width = column.width - margins.0 - margins.1;
                band = (left + margins.0, right - margins.1);
                let fragment = self.place(id, &room);
                let needed = fragment.size.0 + frame.margins_across();
                let wide = flow.floats.band(top, fragment.size.1, left, right);
                let fits = needed <= room.width + 0.01
                    && needed <= wide.1 - wide.0 + frame.margins_across().abs() + 0.01;
                if fits || margins == (0.0, 0.0) {
                    break;
                }
                let Some(next) = flow.floats.next_edge(top) else {
                    break;
                };
                top = next;
            }
        }
        let fragment = self.place(id, &room);
        let x = self.across(id, parent, &frame, fragment.size.0, band);
        flow.y = top + fragment.size.1;
        flow.strut.add(frame.margin(2));
        if let Some((first, last)) = fragment.baselines {
            flow.note(top + first, top + last);
        }
        let shift = self.shift(id, (column.width, column.height));
        flow.place((x + shift.0, top + shift.1), fragment);
    }

    fn in_flow(&self, id: BoxId, column: &Column, flow: &mut Flow, parent: BoxId) {
        let style = self.style(id);
        let frame = Frame::of(style, column.width);
        let room = Room {
            basis: column.width,
            width: column.width,
            height: column.height,
            fixed: (None, None),
            ..Room::default()
        };
        let width = self.outer_width(id, &frame, &room);
        let x = self.across(
            id,
            parent,
            &frame,
            width,
            (column.x, column.x + column.width),
        );
        flow.strut.add(frame.margin(0));
        if let Some(clear) = flow.floats.clear(style.shape.clear)
            && clear > flow.soon()
        {
            flow.y = clear;
            flow.strut = Strut::default();
            flow.commit();
        }
        let known = self.known_height(id, &frame, &room, width);
        let (before, after) = (
            frame.border[0] + frame.padding[0],
            frame.border[2] + frame.padding[2],
        );
        let outer_first = flow.first.take();
        let mut top = None;
        if before > 0.0 || self.is_root_element(id) {
            top = Some(flow.commit());
            flow.y += before;
        }
        let inner = Column {
            x: x + frame.border[3] + frame.padding[3],
            width: (width - frame.across()).max(0.0),
            height: known.map(|height| (height - frame.down()).max(0.0)),
        };
        let children = core::mem::take(&mut flow.children);
        let waiting = core::mem::take(&mut flow.waiting);
        let baselines = flow.baselines.take();
        self.contents(id, &inner, flow);
        let own_top = top.or(flow.first).unwrap_or_else(|| flow.soon());
        self.add_marker(id, &inner, own_top + before, flow);
        let top = top.or(flow.first);
        let has_height = known.is_some_and(|height| height > 0.0)
            || self.limit_height(style, &frame, 0.0, room.height) > 0.0;
        let passes = known.is_none() && after <= 0.0;
        let (top, height, is_through) = if let Some(top) = top {
            let end = if passes { flow.y } else { flow.soon() };
            let content = (end - top - before).max(0.0);
            let height = self.outer_height(id, &frame, &room, width, content);
            let passes = passes && (height - content - frame.down()).abs() < 0.01;
            (top, height, passes)
        } else if has_height || after > 0.0 {
            let top = flow.commit();
            let height = self.outer_height(id, &frame, &room, width, 0.0);
            (top, height, false)
        } else {
            (flow.soon(), 0.0, true)
        };
        let is_gone = flow.first.is_none();
        if !is_gone {
            flow.y = top + height;
            if !is_through {
                flow.strut = Strut::default();
            }
        }
        flow.strut.add(frame.margin(2));
        let mut fragment = Fragment::framed(id, (width, height), &frame);
        flow.hand_over(&mut fragment, (x, top));
        flow.children = children;
        flow.waiting = waiting;
        flow.baselines = baselines;
        if let Some((first, last)) = fragment.baselines {
            flow.note(top + first, top + last);
        }
        flow.first = outer_first.or(flow.first);
        self.hold(&mut fragment);
        super::reach(&mut fragment, self.tree);
        let shift = self.shift(id, (column.width, column.height));
        flow.place((x + shift.0, top + shift.1), Rc::new(fragment));
    }

    fn add_marker(&self, id: BoxId, column: &Column, top: f32, flow: &mut Flow) {
        let Some((text, style)) = &self.of(id).marker else {
            return;
        };
        let choice = self.fonts.choose(style);
        let letters: Vec<_> = text
            .chars()
            .map(|letter| self.fonts.letter(&choice, letter))
            .collect();
        let width: f32 = letters.iter().map(|letter| letter.advance).sum();
        let (ascent, descent) = (choice.ascent, choice.descent);
        let baseline = if let Some((first, _)) = flow.baselines {
            first
        } else {
            let line = match style.text.line_height {
                LineHeight::Normal => ascent + descent,
                LineHeight::Times(times) => times * choice.size,
                LineHeight::Length(length) => length,
            };
            let y = flow.commit().max(top);
            flow.y = y + line;
            y + (line - ascent - descent) / 2.0 + ascent
        };
        let x = if is_right_to_left(style) {
            column.x + column.width + MARKER_GAP
        } else {
            column.x - width - MARKER_GAP
        };
        let mut fragment = Fragment::plain(id, (width, ascent + descent));
        fragment.piece = Piece::Words(Words {
            text: text.as_ref().into(),
            letters,
            choice,
        });
        flow.place((x, baseline - ascent), Rc::new(fragment));
    }

    pub(super) fn cuts_words(&self, id: BoxId) -> bool {
        let style = self.style(id);
        (hides(style) || style.shape.overflow_x == Overflow::Clip)
            && style.paint.text_overflow == crate::css::kinds::TextOverflow::Ellipsis
    }
}
