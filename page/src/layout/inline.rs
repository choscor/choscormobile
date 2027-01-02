use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::block::{Column, Flow};
use super::cells::{Cell, Part, SOFT_HYPHEN};
use super::tree::BoxId;
use super::{Fragment, Frame, Layouter, Piece, Point, Waiting, Words, is_right_to_left};
use crate::css::kinds::{LineHeight, Overflow, TextAlign, VerticalAlign};
use crate::css::properties::Style;
use crate::fonts::{Choice, Letter};

const X_HEIGHT: f32 = 0.53;
const CLOSE: f32 = 0.01;

#[derive(Clone)]
struct Level {
    id: BoxId,
    choice: Choice,
    shift: f32,
    hangs: Option<bool>,
}

#[derive(Clone, Copy, Default)]
struct Extents {
    above: f32,
    below: f32,
    top_hung: f32,
    bottom_hung: f32,
}

struct Open {
    id: BoxId,
    x: f32,
    starts: bool,
    fragment: Fragment,
}

struct Line {
    end: usize,
    width: f32,
    is_forced: bool,
}

impl Open {
    const fn new(id: BoxId, x: f32, starts: bool) -> Self {
        Self {
            id,
            x,
            starts,
            fragment: Fragment::plain(id, (0.0, 0.0)),
        }
    }
}

impl Extents {
    fn hold(&mut self, shift: f32, above: f32, below: f32) {
        self.above = self.above.max(above - shift);
        self.below = self.below.max(below + shift);
    }

    fn settled(mut self) -> Self {
        self.below = self.below.max(self.top_hung - self.above);
        self.above = self.above.max(self.bottom_hung - self.below);
        self
    }
}

fn line_height(style: &Style, choice: &Choice) -> f32 {
    match style.text.line_height {
        LineHeight::Normal => choice.ascent + choice.descent,
        LineHeight::Times(times) => times * choice.size,
        LineHeight::Length(length) => length,
    }
}

fn leaded(style: &Style, choice: &Choice) -> (f32, f32) {
    let extra = line_height(style, choice) - choice.ascent - choice.descent;
    (choice.ascent + extra / 2.0, choice.descent + extra / 2.0)
}

impl Layouter<'_> {
    pub(super) fn lines(&self, id: BoxId, column: &Column, flow: &mut Flow) {
        if flow.lines_left == Some(0) {
            return;
        }
        let mut cells = self.cells(id, Some(column));
        let style = self.style(id);
        let root = Level {
            id,
            choice: self.fonts.choose(style),
            shift: 0.0,
            hangs: None,
        };
        let mut levels = Vec::from([root]);
        let mut at = 0;
        let mut is_first = true;
        while at < cells.len() {
            let end = empty_run(&cells, at);
            if end > at {
                for cell in &cells[at..end] {
                    self.quiet(cell, column, flow, &mut levels);
                }
                at = end;
                continue;
            }
            if let Part::Block = cells[at].part {
                self.child(cells[at].id, column, flow, id);
                at += 1;
                is_first = false;
                continue;
            }
            let indent = if is_first {
                style.text.text_indent.at(column.width)
            } else {
                0.0
            };
            at = self.line(&mut cells, at, column, flow, &mut levels, indent);
            is_first = false;
            if let Some(left) = &mut flow.lines_left {
                *left -= 1;
                if *left <= 0 {
                    return;
                }
            }
        }
    }

    fn quiet(&self, cell: &Cell, column: &Column, flow: &mut Flow, levels: &mut Vec<Level>) {
        let y = flow.soon();
        match cell.part {
            Part::Float => self.float(cell.id, y, column, flow),
            Part::Out => flow.waiting.push(Waiting::new(cell.id, (column.x, y))),
            Part::Open => {
                let level = self.level(cell.id, &levels[levels.len() - 1]);
                levels.push(level);
            }
            Part::Close if levels.len() > 1 => {
                levels.pop();
            }
            _ => {}
        }
    }

    fn line(
        &self,
        cells: &mut [Cell],
        start: usize,
        column: &Column,
        flow: &mut Flow,
        levels: &mut Vec<Level>,
        indent: f32,
    ) -> usize {
        let id = levels[0].id;
        let style = self.style(id);
        let (above, below) = leaded(style, &levels[0].choice);
        let height = (above + below).max(0.0);
        let (line, late) = self.fill(cells, start, column, flow, (height, indent));
        let end = line.end;
        let is_last = line.is_forced || end >= cells.len();
        let (left, right) = flow
            .floats
            .band(flow.y, height, column.x, column.x + column.width);
        let room = right - left - indent;
        let is_clamped = flow.lines_left == Some(1)
            && cells
                .get(end..)
                .is_some_and(|rest| rest.iter().any(Cell::is_solid));
        let mut own: Vec<Cell> = cells.get(start..end).unwrap_or_default().to_vec();
        let mut width = line.width;
        if is_clamped || self.cuts_words(id) && width > room + CLOSE {
            width = self.shorten(&mut own, levels, room);
        }
        if let Some(Part::Letter(SOFT_HYPHEN, _)) = own.last().map(|cell| &cell.part)
            && !is_last
            && let Some(cell) = own.last().cloned()
        {
            let hyphen = self.hyphen(cell.id);
            width += hyphen.width;
            own.push(hyphen);
        }
        trim_spaces(&mut own);
        let extents = self.measure(&own, levels);
        let mut align = style.text.text_align;
        let backwards = is_right_to_left(style);
        let free = room - width;
        let spaces = own
            .iter()
            .filter(|cell| matches!(cell.part, Part::Letter(' ', _)))
            .count();
        let mut extra = 0.0;
        if align == TextAlign::Justify {
            if !is_last && spaces > 0 && free > 0.0 {
                extra = free / super::to_f32(spaces);
            }
            align = TextAlign::Start;
        }
        let offset = match align {
            TextAlign::Center | TextAlign::WebkitCenter => (free / 2.0).max(0.0),
            TextAlign::Right => free.max(0.0),
            TextAlign::End if !backwards => free.max(0.0),
            TextAlign::Start if backwards && extra == 0.0 => free,
            _ => 0.0,
        };
        let baseline = flow.y + extents.above;
        let x = left + indent + offset;
        self.build(&own, levels, (x, baseline), extents, extra, column, flow);
        flow.note(baseline, baseline);
        flow.y += (extents.above + extents.below).max(0.0);
        for id in late {
            let y = flow.y;
            self.float(id, y, column, flow);
        }
        end
    }

    fn hyphen(&self, id: BoxId) -> Cell {
        let choice = self.fonts.choose(self.style(id));
        let letter = self.fonts.letter(&choice, '-');
        plain_cell(id, '-', letter)
    }

    fn shorten(&self, own: &mut Vec<Cell>, levels: &[Level], room: f32) -> f32 {
        let owner = own
            .iter()
            .find(|cell| matches!(cell.part, Part::Letter(..)))
            .map_or(levels[0].id, |cell| cell.id);
        let choice = self.fonts.choose(self.style(owner));
        let dots = plain_cell(owner, '…', self.fonts.letter(&choice, '…'));
        let room = room - dots.width;
        let mut used = 0.0;
        let mut kept = 0;
        for cell in own.iter() {
            if used + cell.width > room + CLOSE {
                break;
            }
            used += cell.width;
            kept += 1;
        }
        let closing: Vec<Cell> = own.drain(kept..).collect();
        while let Some(last) = own.last().filter(|cell| cell.is_loose) {
            used -= last.width;
            own.pop();
        }
        used += dots.width;
        own.push(dots);
        let mut depth = 0;
        for cell in closing {
            match cell.part {
                Part::Open => depth += 1,
                Part::Close if depth > 0 => depth -= 1,
                Part::Close => own.push(cell),
                _ => {}
            }
        }
        used
    }

    fn fill(
        &self,
        cells: &mut [Cell],
        start: usize,
        column: &Column,
        flow: &mut Flow,
        (height, indent): (f32, f32),
    ) -> (Line, Vec<BoxId>) {
        let y = flow.commit();
        let stop = |end: usize, width: f32, is_forced: bool| Line {
            end,
            width: width - indent,
            is_forced,
        };
        let edges = (column.x, column.x + column.width);
        let (mut left, mut right) = flow.floats.band(y, height, edges.0, edges.1);
        let mut used = indent;
        let mut solid = indent;
        let mut is_empty = true;
        let mut late = Vec::new();
        let mut last_break: Option<(usize, f32)> = None;
        let mut index = start;
        while index < cells.len() {
            let cell = &mut cells[index];
            if cell.can_break && !is_empty {
                last_break = Some((index, solid));
            }
            match cell.part {
                Part::Float => {
                    let id = cell.id;
                    let fragment = self.place(id, &Self::float_room(column));
                    let frame = Frame::of(self.style(id), column.width);
                    let needed = fragment.size.0 + frame.margins_across();
                    if late.is_empty() && (is_empty || solid + needed <= right - left + CLOSE) {
                        self.float(id, flow.y, column, flow);
                        (left, right) = flow.floats.band(flow.y, height, edges.0, edges.1);
                    } else {
                        late.push(id);
                    }
                    index += 1;
                    continue;
                }
                Part::Out => {
                    index += 1;
                    continue;
                }
                Part::Break => {
                    return (stop(index + 1, solid, true), late);
                }
                Part::Block => {
                    return (stop(index, solid, true), late);
                }
                Part::Letter('\t', _) if cell.width > 0.0 && !cell.is_loose => {
                    let stop = cell.least.max(1.0);
                    let past = (used - indent) % stop;
                    cell.width = stop - past;
                }
                _ => {}
            }
            if cell.is_loose && is_empty {
                cell.width = 0.0;
                index += 1;
                continue;
            }
            let width = cell.width;
            let splits = cell.can_split;
            let hangs = cell.is_loose;
            if !hangs && used + width > right - left + CLOSE {
                if let Some((place, width)) = last_break {
                    return (stop(place, width, false), late);
                }
                if is_empty
                    && (left > edges.0 || right < edges.1)
                    && let Some(next) = flow.floats.next_edge(flow.y)
                {
                    flow.y = next;
                    (left, right) = flow.floats.band(next, height, edges.0, edges.1);
                    continue;
                }
                if let Some(next) = flow.floats.next_edge(flow.y)
                    && !splits
                    && (left > edges.0 || right < edges.1)
                    && late.is_empty()
                {
                    flow.y = next;
                    (left, right) = flow.floats.band(next, height, edges.0, edges.1);
                    continue;
                }
                if splits && !is_empty {
                    return (stop(index, solid, false), late);
                }
            }
            used += width;
            if !hangs {
                solid = used;
            }
            if cells[index].is_solid() {
                is_empty = false;
            }
            index += 1;
        }
        (stop(index, solid, false), late)
    }

    fn level(&self, id: BoxId, parent: &Level) -> Level {
        let style = self.style(id);
        let choice = self.fonts.choose(style);
        let (above, below) = leaded(style, &choice);
        let (shift, hangs) = self.raised(id, parent, above, below);
        Level {
            id,
            choice,
            shift,
            hangs,
        }
    }

    fn raised(&self, id: BoxId, parent: &Level, above: f32, below: f32) -> (f32, Option<bool>) {
        let style = self.style(id);
        let size = parent.choice.size;
        let own = match &style.shape.vertical_align {
            VerticalAlign::Baseline => 0.0,
            VerticalAlign::Sub => size * 0.2,
            VerticalAlign::Super => -size / 3.0,
            VerticalAlign::Middle => (above - below) / 2.0 - size * X_HEIGHT / 2.0,
            VerticalAlign::TextTop => above - parent.choice.ascent,
            VerticalAlign::TextBottom => parent.choice.descent - below,
            VerticalAlign::Raise(by) => -by.at(line_height(style, &self.fonts.choose(style))),
            VerticalAlign::Top => return (0.0, Some(true)),
            VerticalAlign::Bottom => return (0.0, Some(false)),
        };
        (parent.shift + own, parent.hangs)
    }

    fn atom_extents(&self, id: BoxId, fragment: &Fragment, basis: f32) -> (f32, f32) {
        let style = self.style(id);
        let frame = Frame::of(style, basis);
        let whole = fragment.size.1 + frame.margins_down();
        let baseline = fragment
            .baselines
            .filter(|_| style.shape.overflow_y == Overflow::Visible || is_field(self, id))
            .map(|(first, last)| {
                let display = style.shape.display;
                if display == crate::css::kinds::Display::InlineBlock {
                    last
                } else {
                    first
                }
            });
        match baseline {
            Some(baseline) => {
                let above = frame.margin(0) + baseline;
                (above, whole - above)
            }
            None => (whole, 0.0),
        }
    }

    fn measure(&self, own: &[Cell], levels: &[Level]) -> Extents {
        let mut extents = Extents::default();
        let mut levels = levels.to_vec();
        for level in &levels {
            self.hold_level(level, &mut extents);
        }
        for cell in own {
            match &cell.part {
                Part::Open => {
                    let parent = &levels[levels.len() - 1];
                    let level = self.level(cell.id, parent);
                    self.hold_level(&level, &mut extents);
                    levels.push(level);
                }
                Part::Close if levels.len() > 1 => {
                    levels.pop();
                }
                Part::Atom(Some(fragment)) => {
                    let parent = &levels[levels.len() - 1];
                    let (above, below) = self.atom_extents(cell.id, fragment, 0.0);
                    match self.raised(cell.id, parent, above, below) {
                        (_, Some(true)) => {
                            extents.top_hung = extents.top_hung.max(above + below);
                        }
                        (_, Some(false)) => {
                            extents.bottom_hung = extents.bottom_hung.max(above + below);
                        }
                        (shift, None) => extents.hold(shift, above, below),
                    }
                }
                _ => {}
            }
        }
        extents.settled()
    }

    fn hold_level(&self, level: &Level, extents: &mut Extents) {
        let (above, below) = leaded(self.style(level.id), &level.choice);
        match level.hangs {
            Some(true) => extents.top_hung = extents.top_hung.max(above + below),
            Some(false) => extents.bottom_hung = extents.bottom_hung.max(above + below),
            None => {
                if extents.above == 0.0 && extents.below == 0.0 {
                    extents.above = above - level.shift;
                    extents.below = below + level.shift;
                } else {
                    extents.hold(level.shift, above, below);
                }
            }
        }
    }

    fn hung(&self, level: &Level, extents: Extents) -> f32 {
        let (above, below) = leaded(self.style(level.id), &level.choice);
        match level.hangs {
            Some(true) => above - extents.above,
            Some(false) => extents.below - below,
            None => level.shift,
        }
    }

    #[expect(clippy::too_many_arguments)]
    fn build(
        &self,
        own: &[Cell],
        levels: &mut Vec<Level>,
        (start, baseline): Point,
        extents: Extents,
        extra: f32,
        column: &Column,
        flow: &mut Flow,
    ) {
        let mut x = start;
        let mut opens: Vec<Open> = levels
            .iter()
            .map(|level| Open::new(level.id, x, false))
            .collect();
        let mut words: Option<(BoxId, f32, String, Vec<Letter>)> = None;
        let line_top = baseline - extents.above;
        for cell in own {
            if let Part::Letter(letter, form) = &cell.part {
                if words.as_ref().is_none_or(|(id, ..)| *id != cell.id) {
                    self.close_words(&mut words, x, &mut opens, levels, baseline, extents);
                    words = Some((cell.id, x, String::new(), Vec::new()));
                }
                let mut advance = cell.width;
                if *letter == ' ' {
                    advance += extra;
                }
                if let Some((_, _, text, letters)) = &mut words {
                    text.push(*letter);
                    letters.push(Letter { advance, ..*form });
                }
                x += advance;
                continue;
            }
            self.close_words(&mut words, x, &mut opens, levels, baseline, extents);
            match &cell.part {
                Part::Open => {
                    let parent = &levels[levels.len() - 1];
                    let level = self.level(cell.id, parent);
                    levels.push(level);
                    let margin = Frame::of(self.style(cell.id), column.width).margin(3);
                    opens.push(Open::new(cell.id, x + margin, true));
                    x += cell.width;
                }
                Part::Close if levels.len() > 1 => {
                    x += cell.width;
                    self.close(&mut opens, levels, (x, baseline), extents, true, column);
                    levels.pop();
                }
                Part::Atom(Some(fragment)) => {
                    let (above, below) = self.atom_extents(cell.id, fragment, column.width);
                    let parent = &levels[levels.len() - 1];
                    let shift = match self.raised(cell.id, parent, above, below) {
                        (_, Some(true)) => above - extents.above,
                        (_, Some(false)) => extents.below - below,
                        (shift, None) => shift,
                    };
                    let frame = Frame::of(self.style(cell.id), column.width);
                    let moved = self.shift(cell.id, (column.width, column.height));
                    let at = (
                        x + frame.margin(3) + moved.0,
                        baseline + shift - above + frame.margin(0) + moved.1,
                    );
                    if let Some(open) = opens.last_mut() {
                        open.fragment.place(at, Rc::clone(fragment));
                    }
                    x += cell.width;
                }
                Part::Out => {
                    let display = self.of(cell.id).style.shape.display;
                    let at = if display.is_inline_level() || x > start {
                        (x, line_top)
                    } else {
                        (column.x, line_top)
                    };
                    if let Some(open) = opens.last_mut() {
                        open.fragment.waiting.push(Waiting::new(cell.id, at));
                    }
                }
                _ => {}
            }
        }
        self.close_words(&mut words, x, &mut opens, levels, baseline, extents);
        while opens.len() > 1 {
            let depth = opens.len();
            self.close(
                &mut opens,
                &levels[..depth],
                (x, baseline),
                extents,
                false,
                column,
            );
        }
        if let Some(root) = opens.pop() {
            flow.children.extend(root.fragment.children);
            flow.waiting.extend(root.fragment.waiting);
        }
    }

    fn close_words(
        &self,
        words: &mut Option<(BoxId, f32, String, Vec<Letter>)>,
        x: f32,
        opens: &mut [Open],
        levels: &[Level],
        baseline: f32,
        extents: Extents,
    ) {
        let Some((id, from, text, letters)) = words.take() else {
            return;
        };
        let level = &levels[levels.len() - 1];
        let choice = level.choice.clone();
        let shift = self.hung(level, extents);
        let top = baseline + shift - choice.ascent;
        let mut fragment = Fragment::plain(id, (x - from, choice.ascent + choice.descent));
        fragment.piece = Piece::Words(Words {
            text,
            letters,
            choice,
        });
        if let Some(open) = opens.last_mut() {
            open.fragment.place((from, top), Rc::new(fragment));
        }
    }

    fn close(
        &self,
        opens: &mut Vec<Open>,
        levels: &[Level],
        (x, baseline): Point,
        extents: Extents,
        ends: bool,
        column: &Column,
    ) {
        let Some(open) = opens.pop() else {
            return;
        };
        let level = &levels[levels.len() - 1];
        let mut frame = Frame::of(self.style(open.id), column.width);
        if !open.starts {
            frame.border[3] = 0.0;
            frame.padding[3] = 0.0;
        }
        let mut right = x;
        if ends {
            right -= frame.margin(1);
        } else {
            frame.border[1] = 0.0;
            frame.padding[1] = 0.0;
        }
        let shift = self.hung(level, extents);
        let top = baseline + shift - level.choice.ascent - frame.border[0] - frame.padding[0];
        let size = (
            right - open.x,
            level.choice.ascent + level.choice.descent + frame.down(),
        );
        let mut fragment = Fragment::framed(open.id, size, &frame);
        fragment.piece = Piece::Inline {
            starts: open.starts,
            ends,
        };
        for child in open.fragment.children {
            let at = (child.at.0 - open.x, child.at.1 - top);
            fragment.children.push(super::Placed { at, ..child });
        }
        for waiting in open.fragment.waiting {
            fragment.waiting.push(waiting.moved((-open.x, -top)));
        }
        self.hold(&mut fragment);
        super::reach(&mut fragment, self.tree);
        let moved = self.shift(open.id, (column.width, column.height));
        if let Some(parent) = opens.last_mut() {
            let at = (open.x + moved.0, top + moved.1);
            parent.fragment.place(at, Rc::new(fragment));
        }
    }
}

fn empty_run(cells: &[Cell], at: usize) -> usize {
    for (index, cell) in cells.iter().enumerate().skip(at) {
        match cell.part {
            Part::Block => return index,
            Part::Break | Part::Atom(_) => return at,
            Part::Open | Part::Close if cell.width != 0.0 => return at,
            Part::Letter(..) if !cell.is_loose => return at,
            _ => {}
        }
    }
    cells.len()
}

fn is_field(layouter: &Layouter<'_>, id: BoxId) -> bool {
    layouter.style(id).paint.appearance == crate::css::kinds::Appearance::Auto
}

const fn plain_cell(id: BoxId, letter: char, form: Letter) -> Cell {
    Cell {
        part: Part::Letter(letter, form),
        id,
        width: form.advance,
        least: form.advance,
        is_loose: false,
        can_break: false,
        can_split: false,
    }
}

fn trim_spaces(own: &mut Vec<Cell>) {
    let mut index = own.len();
    while index > 0 {
        index -= 1;
        if own[index].is_loose {
            own.remove(index);
        } else if own[index].is_solid() || matches!(own[index].part, Part::Atom(_)) {
            break;
        }
    }
    own.retain(|cell| !(cell.is_loose && cell.width == 0.0));
}
