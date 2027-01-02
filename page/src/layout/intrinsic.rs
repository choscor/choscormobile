use super::cells::{Cell, Part};
use super::tree::{BoxId, Kind};
use super::{Frame, Layouter, Room, Widths};
use crate::css::kinds::{BoxSizing, Clear, Display, FlexWrap};
use crate::css::values::{Extent, Length};

fn fixed(extent: &Extent<Length>) -> Option<f32> {
    match extent {
        Extent::Length(length) => length.at_known(None).map(|length| length.max(0.0)),
        _ => None,
    }
}

impl Layouter<'_> {
    pub(super) fn widths(&self, id: BoxId) -> Widths {
        if let Some(known) = self.widths.borrow().get(&id) {
            return *known;
        }
        let found = self.fresh_widths(id);
        self.widths.borrow_mut().insert(id, found);
        found
    }

    pub(super) fn margin_widths(&self, id: BoxId) -> Widths {
        let frame = Frame::of(self.style(id), 0.0);
        let margins = frame.margins_across();
        let widths = self.stated_widths(id, &frame);
        Widths {
            least: widths.least + margins,
            most: widths.most + margins,
        }
    }

    pub(super) fn stated_widths(&self, id: BoxId, frame: &Frame) -> Widths {
        let shape = &self.style(id).shape;
        let outer = |extent: &Extent<Length>| {
            fixed(extent).map(|width| {
                if shape.box_sizing == BoxSizing::Border {
                    width.max(frame.across())
                } else {
                    width + frame.across()
                }
            })
        };
        let mut widths = match outer(&shape.width) {
            Some(width) if shape.display != Display::Cell => Widths {
                least: width,
                most: width,
            },
            _ => {
                let mut widths = self.widths(id);
                match shape.width {
                    Extent::MinContent => widths.most = widths.least,
                    Extent::MaxContent => widths.least = widths.most,
                    _ => {}
                }
                let is_replaced = matches!(self.of(id).kind, Kind::Replaced(_));
                let shrinks = |extent: &Extent<Length>| matches!(extent, Extent::Length(length) if length.has_share());
                if is_replaced && (shrinks(&shape.width) || shrinks(&shape.max_width)) {
                    widths.least = frame.across();
                }
                widths
            }
        };
        let most = outer(&shape.max_width).unwrap_or(f32::INFINITY);
        let least = outer(&shape.min_width).unwrap_or(0.0);
        widths.least = widths.least.min(most).max(least);
        widths.most = widths.most.min(most).max(least);
        widths
    }

    fn fresh_widths(&self, id: BoxId) -> Widths {
        let found = self.of(id);
        let style = &found.style;
        let frame = Frame::of(style, 0.0);
        let edges = frame.across();
        let inner = match (&found.kind, style.shape.display) {
            (Kind::Replaced(_), _) => {
                let room = Room {
                    basis: 0.0,
                    width: 300.0,
                    height: None,
                    fixed: (None, None),
                    shrinks: true,
                    is_free: false,
                };
                let natural = Self::natural_width(self, id, &room, &frame);
                return Widths {
                    least: natural,
                    most: natural,
                };
            }
            _ if style.shape.contain.size || style.shape.contain.inline_size => Widths::default(),
            (_, Display::Flex | Display::InlineFlex) => self.flex_widths(id),
            (_, Display::OldFlex | Display::InlineOldFlex) if style.shape.line_clamp.is_none() => {
                self.flex_widths(id)
            }
            (_, Display::Grid | Display::InlineGrid) => self.grid_widths(id),
            (_, Display::Table | Display::InlineTable) => return self.table_widths(id, &frame),
            _ => self.content_widths(id),
        };
        Widths {
            least: inner.least + edges,
            most: inner.most + edges,
        }
    }

    fn natural_width(&self, id: BoxId, room: &Room, frame: &Frame) -> f32 {
        let found = self.of(id);
        let shape = &found.style.shape;
        let ratio = found.natural.ratio.or(shape.ratio.value);
        let known = fixed(&shape.height).or_else(|| {
            let most = fixed(&shape.max_height)?;
            (found.natural.height? > most).then_some(most)
        });
        if matches!(shape.width, Extent::Auto)
            && let (Some(height), Some(ratio)) = (known, ratio)
        {
            return height * ratio + frame.across();
        }
        let has_share = |extent: &Extent<Length>| {
            matches!(extent, Extent::Length(_)) && fixed(extent).is_none()
        };
        if let Some(width) = found.natural.width
            && matches!(shape.width, Extent::Auto)
            && has_share(&shape.max_width)
        {
            return width + frame.across();
        }
        if has_share(&shape.width) {
            return found.natural.width.unwrap_or(0.0) + frame.across();
        }
        self.replaced(id, room, frame).size.0
    }

    fn content_widths(&self, id: BoxId) -> Widths {
        let children = &self.of(id).children;
        if children.iter().any(|child| self.of(*child).is_inline()) {
            return self.line_widths(id);
        }
        let mut widths = Widths::default();
        let (mut left, mut right) = (0.0_f32, 0.0_f32);
        for child in children {
            let found = self.of(*child);
            if found.is_out() {
                continue;
            }
            let own = self.margin_widths(*child);
            widths.least = widths.least.max(own.least);
            let clear = found.style.shape.clear;
            if clear != Clear::None {
                widths.most = widths.most.max(left + right);
                (left, right) = (0.0, 0.0);
            }
            if found.is_floating() {
                if found.style.shape.float == crate::css::kinds::Float::Left {
                    left += own.most;
                } else {
                    right += own.most;
                }
            } else if self.is_independent(*child) {
                widths.most = widths.most.max(own.most + left + right);
                (left, right) = (0.0, 0.0);
            } else {
                widths.most = widths.most.max(own.most).max(left + right);
                (left, right) = (0.0, 0.0);
            }
        }
        widths.most = widths.most.max(left + right).max(widths.least);
        widths
    }

    fn line_widths(&self, id: BoxId) -> Widths {
        let cells = self.cells(id, None);
        let style = self.style(id);
        let indent = style.text.text_indent.at(0.0);
        let mut widths = Widths::default();
        let (mut line, mut word, mut floats) = (indent, indent, 0.0_f32);
        let (mut line_solid, mut word_solid) = (0.0_f32, 0.0_f32);
        let mut is_start = true;
        for cell in &cells {
            let Cell { part, .. } = cell;
            if cell.can_break || matches!(part, Part::Break | Part::Block) {
                widths.least = widths.least.max(word_solid);
                (word, word_solid) = (0.0, 0.0);
            }
            match part {
                Part::Break => {
                    widths.most = widths.most.max(line_solid);
                    (line, line_solid) = (0.0, 0.0);
                    is_start = true;
                    continue;
                }
                Part::Block => {
                    widths.most = widths.most.max(line_solid).max(cell.width);
                    widths.least = widths.least.max(cell.least);
                    (line, line_solid) = (0.0, 0.0);
                    is_start = true;
                    continue;
                }
                Part::Float => {
                    floats += cell.width;
                    let least = self.margin_widths(cell.id).least;
                    widths.least = widths.least.max(least);
                    continue;
                }
                Part::Out => continue,
                _ => {}
            }
            if cell.is_loose && is_start {
                continue;
            }
            line += cell.width;
            word += cell.least;
            if cell.is_solid() {
                is_start = false;
            }
            if !cell.is_loose {
                line_solid = line;
                word_solid = word;
                let splits = cell.can_split
                    && (self.style(cell.id).text.overflow_wrap
                        == crate::css::kinds::OverflowWrap::Anywhere
                        || self.style(cell.id).text.word_break
                            == crate::css::kinds::WordBreak::Word);
                if splits {
                    widths.least = widths.least.max(cell.least);
                    (word, word_solid) = (0.0, 0.0);
                }
            }
        }
        widths.least = widths.least.max(word_solid);
        widths.most = widths.most.max(line_solid) + floats;
        widths.most = widths.most.max(widths.least);
        widths
    }

    fn flex_widths(&self, id: BoxId) -> Widths {
        let found = self.of(id);
        let shape = &found.style.shape;
        let is_row = Self::is_row(&found.style);
        let wraps = shape.flex_wrap != FlexWrap::None;
        let gap = shape.column_gap.as_ref().map_or(0.0, |gap| gap.at(0.0));
        let mut widths = Widths::default();
        let mut count = 0.0_f32;
        for child in &found.children {
            if self.of(*child).is_out() {
                continue;
            }
            count += 1.0;
            let mut own = self.margin_widths(*child);
            if is_row {
                let shape = &self.style(*child).shape;
                if let Some(basis) = fixed(&shape.flex_basis)
                    && shape.flex_grow <= 0.0
                {
                    let frame = Frame::of(self.style(*child), 0.0);
                    let edges = if shape.box_sizing == BoxSizing::Border {
                        frame.margins_across()
                    } else {
                        frame.margins_across() + frame.across()
                    };
                    own.most = (basis + edges).max(own.least);
                }
                widths.most += own.most;
                if wraps {
                    widths.least = widths.least.max(own.least);
                } else {
                    widths.least += own.least;
                }
            } else {
                widths.least = widths.least.max(own.least);
                widths.most = widths.most.max(own.most);
            }
        }
        if is_row {
            let gaps = gap * (count - 1.0).max(0.0);
            widths.most += gaps;
            if !wraps {
                widths.least += gaps;
            }
        }
        widths
    }
}
