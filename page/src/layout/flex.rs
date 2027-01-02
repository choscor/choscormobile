use alloc::rc::Rc;
use alloc::vec::Vec;

use super::align::{chosen, flipped, lean, spread};
use super::tree::{BoxId, Kind};
use super::{Fragment, Frame, Layouter, Room, Waiting, hides, is_right_to_left};
use crate::css::kinds::{Align, BoxOrient, BoxSizing, Display, FlexDirection, FlexWrap};
use crate::css::properties::{Shape, Style};
use crate::css::values::{Extent, Length};

#[derive(Clone, Copy)]
#[expect(clippy::struct_excessive_bools)]
struct Axes {
    is_row: bool,
    is_flipped: bool,
    is_cross_flipped: bool,
    wraps: bool,
}

struct Holder<'h> {
    id: BoxId,
    axes: Axes,
    room: Room,
    main: Option<f32>,
    cross: Option<f32>,
    style: &'h Style,
}

struct Item {
    id: BoxId,
    frame: Frame,
    base: f32,
    size: f32,
    least: f32,
    most: f32,
    align: Align,
    is_frozen: bool,
    cross: f32,
    baseline: f32,
    fragment: Option<Rc<Fragment>>,
}

struct Row {
    items: Vec<Item>,
    cross: f32,
    baseline: f32,
}

impl Axes {
    fn of(style: &Style) -> Self {
        let shape = &style.shape;
        let is_old = matches!(shape.display, Display::OldFlex | Display::InlineOldFlex);
        let direction = if is_old && shape.box_orient == BoxOrient::Down {
            FlexDirection::Column
        } else {
            shape.flex_direction
        };
        let is_row = matches!(direction, FlexDirection::Row | FlexDirection::RowReverse);
        let is_reversed = matches!(
            direction,
            FlexDirection::RowReverse | FlexDirection::ColumnReverse
        );
        let backwards = is_right_to_left(style);
        Self {
            is_row,
            is_flipped: is_reversed != (is_row && backwards),
            is_cross_flipped: (shape.flex_wrap == FlexWrap::Reverse) != (!is_row && backwards),
            wraps: shape.flex_wrap != FlexWrap::None,
        }
    }

    const fn pair(self, main: f32, cross: f32) -> (f32, f32) {
        if self.is_row {
            (main, cross)
        } else {
            (cross, main)
        }
    }

    const fn main(self, size: (f32, f32)) -> f32 {
        if self.is_row { size.0 } else { size.1 }
    }

    const fn cross(self, size: (f32, f32)) -> f32 {
        if self.is_row { size.1 } else { size.0 }
    }

    const fn main_sides(self) -> (usize, usize) {
        match (self.is_row, self.is_flipped) {
            (true, false) => (3, 1),
            (true, true) => (1, 3),
            (false, false) => (0, 2),
            (false, true) => (2, 0),
        }
    }

    const fn cross_sides(self) -> (usize, usize) {
        match (self.is_row, self.is_cross_flipped) {
            (true, false) => (0, 2),
            (true, true) => (2, 0),
            (false, false) => (3, 1),
            (false, true) => (1, 3),
        }
    }

    const fn cross_extent(self, shape: &Shape) -> &Extent<Length> {
        if self.is_row {
            &shape.height
        } else {
            &shape.width
        }
    }
}

impl Item {
    fn main_margins(&self, axes: Axes) -> f32 {
        let (start, end) = axes.main_sides();
        self.frame.margin(start) + self.frame.margin(end)
    }

    fn cross_margins(&self, axes: Axes) -> f32 {
        let (start, end) = axes.cross_sides();
        self.frame.margin(start) + self.frame.margin(end)
    }

    fn edges(&self, axes: Axes) -> f32 {
        if axes.is_row {
            self.frame.across()
        } else {
            self.frame.down()
        }
    }

    const fn has_auto_cross(&self, axes: Axes) -> bool {
        let (start, end) = axes.cross_sides();
        self.frame.margin[start].is_none() || self.frame.margin[end].is_none()
    }
}

impl Layouter<'_> {
    pub(super) fn is_row(style: &Style) -> bool {
        Axes::of(style).is_row
    }

    pub(super) fn flex(&self, id: BoxId, room: &Room, frame: &Frame) -> Fragment {
        let style = self.style(id);
        let shape = &style.shape;
        let axes = Axes::of(style);
        let width = self.outer_width(id, frame, room);
        let known = self.known_height(id, frame, room, width);
        let inner = (
            (width - frame.across()).max(0.0),
            known.map(|height| (height - frame.down()).max(0.0)),
        );
        let (main, cross) = if axes.is_row {
            (Some(inner.0), inner.1)
        } else {
            (inner.1, Some(inner.0))
        };
        let holder = Holder {
            id,
            axes,
            room: Room {
                basis: inner.0,
                width: inner.0,
                height: inner.1,
                shrinks: true,
                ..Room::default()
            },
            main,
            cross,
            style,
        };
        let row_gap = shape.row_gap.at(inner.1.unwrap_or(0.0));
        let column_gap = shape.column_gap.as_ref().map_or(0.0, |gap| gap.at(inner.0));
        let (gap, line_gap) = if axes.is_row {
            (column_gap, row_gap)
        } else {
            (row_gap, column_gap)
        };
        let items = self.items(&holder);
        let limit = main.or_else(|| {
            let most = self.height_of(&shape.max_height, style, frame, room.height)?;
            Some((most - frame.down()).max(0.0))
        });
        let mut rows = split(items, axes, limit, gap);
        let main = main.unwrap_or_else(|| {
            let longest = rows
                .iter()
                .map(|row| taken(row, axes, gap))
                .fold(0.0, f32::max);
            self.outer_height(id, frame, room, width, longest) - frame.down()
        });
        for row in &mut rows {
            self.stretch_items(row, axes, main, gap);
            self.measure_cross(row, &holder, main);
        }
        let inner_cross = self.line_sizes(&mut rows, &holder, (frame, room, width), line_gap);
        let size = if axes.is_row {
            let height = known.unwrap_or(inner_cross + frame.down());
            (width, height)
        } else {
            (width, main + frame.down())
        };
        let mut fragment = Fragment::framed(id, size, frame);
        self.place_rows(
            &mut fragment,
            &mut rows,
            &holder,
            (main, inner_cross),
            (gap, line_gap),
        );
        self.leave_out(&mut fragment, &holder, (main, inner_cross));
        fragment
    }

    fn items(&self, holder: &Holder<'_>) -> Vec<Item> {
        let mut children: Vec<BoxId> = self
            .of(holder.id)
            .children
            .iter()
            .copied()
            .filter(|child| !self.of(*child).is_out())
            .collect();
        children.sort_by_key(|child| self.style(*child).shape.order);
        children
            .into_iter()
            .map(|child| self.item(child, holder))
            .collect()
    }

    fn fills_cross(&self, id: BoxId, frame: &Frame, holder: &Holder<'_>) -> Option<f32> {
        let shape = &self.style(id).shape;
        let axes = holder.axes;
        let (start, end) = axes.cross_sides();
        let align = chosen(shape.align_self, holder.style.shape.align_items);
        let fills = align == Align::Stretch
            && !axes.wraps
            && matches!(axes.cross_extent(shape), Extent::Auto)
            && frame.margin[start].is_some()
            && frame.margin[end].is_some();
        if !fills {
            return None;
        }
        let size = holder.cross? - frame.margin(start) - frame.margin(end);
        Some(self.limit_cross(id, frame, holder, size))
    }

    fn limit_cross(&self, id: BoxId, frame: &Frame, holder: &Holder<'_>, size: f32) -> f32 {
        if holder.axes.is_row {
            self.limit_height(self.style(id), frame, size, holder.room.height)
        } else {
            self.limit_width(id, frame, &holder.room, size)
        }
    }

    fn natural_main(&self, id: BoxId, frame: &Frame, holder: &Holder<'_>) -> f32 {
        let cross = self.fills_cross(id, frame, holder);
        let style = self.style(id);
        if holder.axes.is_row {
            let room = Room {
                fixed: (None, cross),
                ..holder.room
            };
            if matches!(self.of(id).kind, Kind::Replaced(_)) {
                return self.replaced(id, &room, frame).size.0;
            }
            return self
                .width_from_ratio(style, frame, &room)
                .unwrap_or_else(|| self.widths(id).most);
        }
        let room = Room {
            fixed: (cross, None),
            is_free: true,
            ..holder.room
        };
        self.place(id, &room).size.1
    }

    fn item(&self, id: BoxId, holder: &Holder<'_>) -> Item {
        let axes = holder.axes;
        let style = self.style(id);
        let shape = &style.shape;
        let frame = Frame::of(style, holder.room.basis);
        let edges = if axes.is_row {
            frame.across()
        } else {
            frame.down()
        };
        let outer = |value: f32| {
            if shape.box_sizing == BoxSizing::Border {
                value.max(edges)
            } else {
                value.max(0.0) + edges
            }
        };
        let stated = |extent: &Extent<Length>| {
            if axes.is_row {
                self.sized(id, extent, &frame, &holder.room)
            } else {
                self.height_of(extent, style, &frame, holder.main)
            }
        };
        let (own, least, most) = if axes.is_row {
            (&shape.width, &shape.min_width, &shape.max_width)
        } else {
            (&shape.height, &shape.min_height, &shape.max_height)
        };
        let base = match &shape.flex_basis {
            Extent::Auto => stated(own),
            Extent::Length(length) => length.at_known(holder.main).map(outer),
            Extent::MinContent if axes.is_row => Some(self.widths(id).least),
            _ => None,
        };
        let base = base.unwrap_or_else(|| self.natural_main(id, &frame, holder));
        let most = stated(most).unwrap_or(f32::INFINITY);
        let least = match least {
            Extent::Auto if hides(style) => edges,
            Extent::Auto => {
                let content = if axes.is_row {
                    self.widths(id).least
                } else if shape.flex_shrink == 0.0 {
                    0.0
                } else {
                    self.natural_main(id, &frame, holder)
                };
                let stated = stated(own).unwrap_or(f32::INFINITY);
                content.min(stated).min(most)
            }
            extent => stated(extent).unwrap_or(0.0),
        };
        let least = least.max(edges);
        Item {
            id,
            frame,
            base,
            size: base.min(most).max(least),
            least,
            most,
            align: chosen(shape.align_self, holder.style.shape.align_items),
            is_frozen: false,
            cross: 0.0,
            baseline: 0.0,
            fragment: None,
        }
    }

    fn stretch_items(&self, row: &mut Row, axes: Axes, main: f32, gap: f32) {
        let fixed: f32 = row.items.iter().map(|item| item.main_margins(axes)).sum();
        let gaps = gap * super::to_f32(row.items.len().saturating_sub(1));
        let room = main - fixed - gaps;
        let grows = row.items.iter().map(|item| item.size).sum::<f32>() < room;
        let part = |item: &Item| {
            let shape = &self.style(item.id).shape;
            if grows {
                shape.flex_grow
            } else {
                shape.flex_shrink
            }
        };
        for item in &mut row.items {
            let keeps = if grows {
                item.base > item.size
            } else {
                item.base < item.size
            };
            item.is_frozen = part(item) == 0.0 || keeps;
        }
        let used = |items: &[Item]| -> f32 {
            items
                .iter()
                .map(|item| if item.is_frozen { item.size } else { item.base })
                .sum()
        };
        let first = room - used(&row.items);
        loop {
            let open = || row.items.iter().filter(|item| !item.is_frozen);
            if open().next().is_none() {
                return;
            }
            let parts: f32 = open().map(part).sum();
            let weights: f32 = open()
                .map(|item| part(item) * (item.base - item.edges(axes)))
                .sum();
            let mut free = room - used(&row.items);
            if parts < 1.0 && (first * parts).abs() < free.abs() {
                free = first * parts;
            }
            let mut broken = 0.0;
            let mut wanted = Vec::new();
            for item in &row.items {
                if item.is_frozen {
                    wanted.push((item.size, 0.0));
                    continue;
                }
                let share = if grows {
                    part(item) / parts
                } else if weights > 0.0 {
                    part(item) * (item.base - item.edges(axes)) / weights
                } else {
                    0.0
                };
                let size = item.base + free * share;
                let held = size.min(item.most).max(item.least);
                broken += held - size;
                wanted.push((held, held - size));
            }
            for (item, (size, change)) in row.items.iter_mut().zip(wanted) {
                item.size = size;
                item.is_frozen |= broken.abs() < 0.001
                    || broken > 0.0 && change > 0.0
                    || broken < 0.0 && change < 0.0;
            }
        }
    }

    fn measure_cross(&self, row: &mut Row, holder: &Holder<'_>, main: f32) {
        let axes = holder.axes;
        for item in &mut row.items {
            let cross = self.fills_cross(item.id, &item.frame, holder);
            let fixed = if axes.is_row {
                (Some(item.size), cross)
            } else {
                (cross, Some(item.size))
            };
            let mut room = Room {
                fixed,
                ..holder.room
            };
            if !axes.is_row {
                room.height = Some(main);
            }
            let fragment = self.place(item.id, &room);
            item.cross = axes.cross(fragment.size);
            item.baseline = baseline(&fragment, &item.frame);
            item.fragment = Some(fragment);
        }
    }

    fn line_sizes(
        &self,
        rows: &mut [Row],
        holder: &Holder<'_>,
        (frame, room, width): (&Frame, &Room, f32),
        line_gap: f32,
    ) -> f32 {
        let axes = holder.axes;
        for row in &mut *rows {
            let (mut above, mut below, mut plain) = (0.0_f32, 0.0_f32, 0.0_f32);
            for item in &row.items {
                let outer = item.cross + item.cross_margins(axes);
                if axes.is_row && item.align == Align::Baseline && !item.has_auto_cross(axes) {
                    above = above.max(item.baseline);
                    below = below.max(outer - item.baseline);
                } else {
                    plain = plain.max(outer);
                }
            }
            row.baseline = above;
            row.cross = plain.max(above + below);
        }
        let gaps = line_gap * super::to_f32(rows.len().saturating_sub(1));
        let natural: f32 = rows.iter().map(|row| row.cross).sum::<f32>() + gaps;
        let cross = holder.cross.unwrap_or_else(|| {
            self.outer_height(holder.id, frame, room, width, natural) - frame.down()
        });
        if !axes.wraps {
            if let Some(row) = rows.first_mut() {
                row.cross = cross;
            }
        } else if matches!(
            holder.style.shape.align_content,
            Align::Normal | Align::Stretch
        ) {
            let extra = (cross - natural).max(0.0) / super::to_f32(rows.len().max(1));
            for row in rows {
                row.cross += extra;
            }
        }
        cross
    }

    fn finish(&self, item: &mut Item, row: Band, holder: &Holder<'_>, main: f32) {
        let axes = holder.axes;
        let shape = &self.style(item.id).shape;
        let stretches = item.align == Align::Stretch
            && matches!(axes.cross_extent(shape), Extent::Auto)
            && !item.has_auto_cross(axes);
        if !stretches {
            return;
        }
        let cross = row.cross - item.cross_margins(axes);
        let cross = self.limit_cross(item.id, &item.frame, holder, cross);
        let fixed = if axes.is_row {
            (Some(item.size), Some(cross))
        } else {
            (Some(cross), Some(item.size))
        };
        let mut room = Room {
            fixed,
            ..holder.room
        };
        if !axes.is_row {
            room.height = Some(main);
        }
        item.cross = cross;
        item.fragment = Some(self.place(item.id, &room));
    }

    fn place_rows(
        &self,
        fragment: &mut Fragment,
        rows: &mut [Row],
        holder: &Holder<'_>,
        (main, cross): (f32, f32),
        (gap, line_gap): (f32, f32),
    ) {
        let axes = holder.axes;
        let shape = &holder.style.shape;
        let gaps = line_gap * super::to_f32(rows.len().saturating_sub(1));
        let used: f32 = rows.iter().map(|row| row.cross).sum::<f32>() + gaps;
        let mut align = shape.align_content;
        if axes.is_cross_flipped {
            align = flipped(align);
        }
        let (start, between) = if axes.wraps {
            spread(align, cross - used, rows.len())
        } else {
            (0.0, 0.0)
        };
        let mut down = start;
        let origin = (
            fragment.border[3] + fragment.padding[3],
            fragment.border[0] + fragment.padding[0],
        );
        let count = rows.len();
        for (index, row) in rows.iter_mut().enumerate() {
            let place = Band {
                cross: row.cross,
                baseline: row.baseline,
            };
            for item in &mut row.items {
                self.finish(item, place, holder, main);
            }
            let free = main - taken(row, axes, gap);
            let (mut along, between_items) = self.along(row, holder, free);
            let mut line: Option<(f32, bool)> = None;
            for item in &row.items {
                let Some(child) = &item.fragment else {
                    continue;
                };
                let (before, after) = axes.main_sides();
                let autos = automatic(row, axes);
                let auto = if autos > 0 && free > 0.0 {
                    free / super::to_f32(autos)
                } else {
                    0.0
                };
                along += item.frame.margin[before].unwrap_or(auto);
                let edge = across(item, axes, place);
                let mut at = axes.pair(along, down + edge);
                let size = child.size;
                let whole = axes.pair(main, cross);
                let (flips_x, flips_y) = if axes.is_row {
                    (axes.is_flipped, axes.is_cross_flipped)
                } else {
                    (axes.is_cross_flipped, axes.is_flipped)
                };
                if flips_x {
                    at.0 = whole.0 - at.0 - size.0;
                }
                if flips_y {
                    at.1 = whole.1 - at.1 - size.1;
                }
                let shift = self.shift(item.id, (holder.room.basis, holder.room.height));
                let y = origin.1 + at.1;
                let own = y + baseline(child, &item.frame) - item.frame.margin(0);
                if line.is_none()
                    || item.align == Align::Baseline && line.is_some_and(|(_, is)| !is)
                {
                    line = Some((own, item.align == Align::Baseline));
                }
                fragment.place((origin.0 + at.0 + shift.0, y + shift.1), Rc::clone(child));
                along += axes.main(size)
                    + item.frame.margin[after].unwrap_or(auto)
                    + gap
                    + between_items;
            }
            if let Some((own, _)) = line {
                let first = fragment.baselines.map_or(own, |(first, _)| first);
                if index == 0 || index + 1 == count {
                    fragment.baselines = Some((first, own));
                }
            }
            down += row.cross + line_gap + between;
        }
    }

    fn along(&self, row: &Row, holder: &Holder<'_>, free: f32) -> (f32, f32) {
        let _ = self;
        let axes = holder.axes;
        if automatic(row, axes) > 0 && free > 0.0 {
            return (0.0, 0.0);
        }
        let mut align = holder.style.shape.justify_content;
        let is_physical = matches!(align, Align::Left | Align::Right);
        let is_reversed = axes.is_flipped != (axes.is_row && is_right_to_left(holder.style));
        if is_reversed && !is_physical || is_physical && axes.is_flipped {
            align = flipped(align);
        }
        spread(align, free, row.items.len())
    }

    fn leave_out(&self, fragment: &mut Fragment, holder: &Holder<'_>, sizes: (f32, f32)) {
        let axes = holder.axes;
        let whole = axes.pair(sizes.0, sizes.1);
        for child in &self.of(holder.id).children {
            if !self.of(*child).is_out() {
                continue;
            }
            let shape = &self.style(*child).shape;
            let align = match shape.align_self {
                Align::Auto => holder.style.shape.align_items,
                align => align,
            };
            let mut along = lean(holder.style.shape.justify_content);
            let mut across = lean(align);
            if axes.is_flipped {
                along = 1.0 - along;
            }
            if axes.is_cross_flipped {
                across = 1.0 - across;
            }
            let lean = axes.pair(along, across);
            let origin = (
                fragment.border[3] + fragment.padding[3],
                fragment.border[0] + fragment.padding[0],
            );
            fragment.waiting.push(Waiting {
                id: *child,
                at: (origin.0 + whole.0 * lean.0, origin.1 + whole.1 * lean.1),
                lean,
            });
        }
    }
}

#[derive(Clone, Copy)]
struct Band {
    cross: f32,
    baseline: f32,
}

fn baseline(fragment: &Fragment, frame: &Frame) -> f32 {
    frame.margin(0)
        + fragment
            .baselines
            .map_or(fragment.size.1, |(first, _)| first)
}

fn automatic(row: &Row, axes: Axes) -> usize {
    let (before, after) = axes.main_sides();
    row.items
        .iter()
        .map(|item| {
            usize::from(item.frame.margin[before].is_none())
                + usize::from(item.frame.margin[after].is_none())
        })
        .sum()
}

fn across(item: &Item, axes: Axes, row: Band) -> f32 {
    let (before, after) = axes.cross_sides();
    let free = row.cross - item.cross - item.cross_margins(axes);
    let margin = item.frame.margin(before);
    match (item.frame.margin[before], item.frame.margin[after]) {
        (None, None) => (free / 2.0).max(0.0),
        (None, Some(_)) => free.max(0.0),
        (Some(margin), None) => margin,
        _ => {
            let is_reversed = axes.is_cross_flipped;
            let align = if is_reversed {
                flipped(item.align)
            } else {
                item.align
            };
            match align {
                Align::Baseline if axes.is_row && !is_reversed => {
                    margin + row.baseline - item.baseline
                }
                _ => margin + lean(align) * free,
            }
        }
    }
}

fn taken(row: &Row, axes: Axes, gap: f32) -> f32 {
    let sizes: f32 = row
        .items
        .iter()
        .map(|item| item.size + item.main_margins(axes))
        .sum();
    sizes + gap * super::to_f32(row.items.len().saturating_sub(1))
}

fn split(items: Vec<Item>, axes: Axes, limit: Option<f32>, gap: f32) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut row: Vec<Item> = Vec::new();
    let mut used = 0.0;
    for item in items {
        let outer = item.size + item.main_margins(axes);
        let is_full = limit.is_some_and(|limit| used + outer > limit + 0.01);
        if axes.wraps && is_full && !row.is_empty() {
            rows.push(Row {
                items: core::mem::take(&mut row),
                cross: 0.0,
                baseline: 0.0,
            });
            used = 0.0;
        }
        used += outer + gap;
        row.push(item);
    }
    if !row.is_empty() {
        rows.push(Row {
            items: row,
            cross: 0.0,
            baseline: 0.0,
        });
    }
    rows
}
