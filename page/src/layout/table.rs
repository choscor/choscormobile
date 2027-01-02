use alloc::rc::Rc;
use alloc::vec::Vec;

use super::tree::BoxId;
use super::{Fragment, Frame, Layouter, Line, Piece, Point, Room, Widths, is_right_to_left};
use crate::css::kinds::{
    BorderCollapse, BoxSizing, CaptionSide, Display, LineStyle, TableLayout, VerticalAlign,
};
use crate::css::properties::Style;
use crate::css::values::{Extent, Length};
use choscormobile_ui::Rgba;

const MOST_COLUMNS: usize = 1000;

struct Cell {
    id: BoxId,
    row: usize,
    column: usize,
    rows: usize,
    columns: usize,
}

struct Group {
    id: BoxId,
    rows: core::ops::Range<usize>,
}

struct Plan {
    captions: Vec<BoxId>,
    lanes: Vec<Option<BoxId>>,
    groups: Vec<Group>,
    rows: Vec<BoxId>,
    cells: Vec<Cell>,
    columns: usize,
    collapses: bool,
    gaps: (f32, f32),
}

#[derive(Clone, Copy, Default)]
struct Lane {
    least: f32,
    most: f32,
    length: Option<f32>,
    share: Option<f32>,
}

#[derive(Clone, Copy)]
struct Edge {
    width: f32,
    style: LineStyle,
    color: Rgba,
}

struct Edges {
    across: Vec<Vec<Edge>>,
    down: Vec<Vec<Edge>>,
}

fn edge(style: &Style, side: usize) -> Edge {
    let (shape, paint) = (&style.shape, &style.paint);
    let (width, line, color) = match side {
        0 => (
            shape.border_top_width,
            shape.border_top_style,
            paint.border_top_color,
        ),
        1 => (
            shape.border_right_width,
            shape.border_right_style,
            paint.border_right_color,
        ),
        2 => (
            shape.border_bottom_width,
            shape.border_bottom_style,
            paint.border_bottom_color,
        ),
        _ => (
            shape.border_left_width,
            shape.border_left_style,
            paint.border_left_color,
        ),
    };
    Edge {
        width,
        style: line,
        color: color.unwrap_or(style.text.color),
    }
}

const fn rank(style: LineStyle) -> u8 {
    match style {
        LineStyle::None => 0,
        LineStyle::Inset => 1,
        LineStyle::Groove => 2,
        LineStyle::Outset => 3,
        LineStyle::Ridge => 4,
        LineStyle::Dotted => 5,
        LineStyle::Dashed => 6,
        LineStyle::Solid => 7,
        LineStyle::Double => 8,
        LineStyle::Hidden => 9,
    }
}

impl Edge {
    const NONE: Self = Self {
        width: 0.0,
        style: LineStyle::None,
        color: Rgba::from_hex(0),
    };

    fn meet(&mut self, other: Self) {
        let wins = match (self.style, other.style) {
            (LineStyle::Hidden, _) => false,
            (_, LineStyle::Hidden) => true,
            _ => {
                other.width > self.width
                    || other.width == self.width && rank(other.style) > rank(self.style)
            }
        };
        if wins {
            *self = other;
        }
    }
}

impl Plan {
    fn starts_row(&self, row: usize, column: usize) -> bool {
        !self.cells.iter().any(|cell| {
            cell.row < row
                && row < cell.row + cell.rows
                && (cell.column..cell.column + cell.columns).contains(&column)
        })
    }

    fn starts_column(&self, row: usize, column: usize) -> bool {
        !self.cells.iter().any(|cell| {
            cell.column < column
                && column < cell.column + cell.columns
                && (cell.row..cell.row + cell.rows).contains(&row)
        })
    }
}

impl Layouter<'_> {
    fn table_plan(&self, id: BoxId) -> Plan {
        let style = self.style(id);
        let collapses = style.text.border_collapse == BorderCollapse::Collapse;
        let mut plan = Plan {
            captions: Vec::new(),
            lanes: Vec::new(),
            groups: Vec::new(),
            rows: Vec::new(),
            cells: Vec::new(),
            columns: 0,
            collapses,
            gaps: if collapses {
                (0.0, 0.0)
            } else {
                style.text.border_spacing
            },
        };
        let mut sections: [Vec<BoxId>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for child in &self.of(id).children {
            let found = self.of(*child);
            let span = usize::from(found.spans.0);
            match found.style.shape.display {
                Display::Caption => plan.captions.push(*child),
                Display::HeaderGroup if sections[0].is_empty() => sections[0].push(*child),
                Display::FooterGroup if sections[2].is_empty() => sections[2].push(*child),
                Display::RowGroup | Display::HeaderGroup | Display::FooterGroup => {
                    sections[1].push(*child);
                }
                Display::Column => {
                    plan.lanes.extend(core::iter::repeat_n(Some(*child), span));
                }
                Display::ColumnGroup => {
                    let before = plan.lanes.len();
                    for inner in &found.children {
                        let found = self.of(*inner);
                        if found.style.shape.display == Display::Column {
                            let span = usize::from(found.spans.0);
                            plan.lanes.extend(core::iter::repeat_n(Some(*inner), span));
                        }
                    }
                    if plan.lanes.len() == before {
                        plan.lanes.extend(core::iter::repeat_n(Some(*child), span));
                    }
                }
                _ => {}
            }
        }
        plan.lanes.truncate(MOST_COLUMNS);
        for group in sections.into_iter().flatten() {
            self.plan_group(group, &mut plan);
        }
        plan.columns = plan.columns.max(plan.lanes.len());
        plan.lanes.resize(plan.columns, None);
        plan
    }

    fn plan_group(&self, group: BoxId, plan: &mut Plan) {
        let first = plan.rows.len();
        let mut held: Vec<usize> = Vec::new();
        for row in &self.of(group).children {
            if self.style(*row).shape.display != Display::Row {
                continue;
            }
            let index = plan.rows.len();
            plan.rows.push(*row);
            let mut column = 0;
            for id in &self.of(*row).children {
                let found = self.of(*id);
                if found.style.shape.display != Display::Cell || found.is_out() {
                    continue;
                }
                while held.get(column).is_some_and(|until| *until > index) {
                    column += 1;
                }
                let columns = usize::from(found.spans.0).min(MOST_COLUMNS);
                let rows = usize::from(found.spans.1);
                if column + columns > MOST_COLUMNS {
                    break;
                }
                if held.len() < column + columns {
                    held.resize(column + columns, 0);
                }
                for until in held.iter_mut().skip(column).take(columns) {
                    *until = index + rows;
                }
                plan.cells.push(Cell {
                    id: *id,
                    row: index,
                    column,
                    rows,
                    columns,
                });
                column += columns;
                plan.columns = plan.columns.max(column);
            }
        }
        let end = plan.rows.len();
        for cell in &mut plan.cells {
            if cell.row >= first {
                cell.rows = cell.rows.min(end - cell.row);
            }
        }
        plan.groups.push(Group {
            id: group,
            rows: first..end,
        });
    }

    fn table_edges(&self, id: BoxId, plan: &Plan) -> Edges {
        let (rows, columns) = (plan.rows.len(), plan.columns);
        let mut edges = Edges {
            across: alloc::vec![alloc::vec![Edge::NONE; columns]; rows + 1],
            down: alloc::vec![alloc::vec![Edge::NONE; columns + 1]; rows],
        };
        if !plan.collapses || rows == 0 || columns == 0 {
            return edges;
        }
        for cell in &plan.cells {
            let style = self.style(cell.id);
            let (bottom, right) = (cell.row + cell.rows, cell.column + cell.columns);
            for column in cell.column..right {
                edges.across[cell.row][column].meet(edge(style, 0));
                edges.across[bottom][column].meet(edge(style, 2));
            }
            for row in &mut edges.down[cell.row..bottom] {
                row[cell.column].meet(edge(style, 3));
                row[right].meet(edge(style, 1));
            }
        }
        let mut frame =
            |id: BoxId, rows: core::ops::Range<usize>, lanes: core::ops::Range<usize>| {
                let style = self.style(id);
                for column in lanes.clone() {
                    if plan.starts_row(rows.start, column) {
                        edges.across[rows.start][column].meet(edge(style, 0));
                    }
                    if rows.end == plan.rows.len() || plan.starts_row(rows.end, column) {
                        edges.across[rows.end][column].meet(edge(style, 2));
                    }
                }
                for row in rows {
                    if plan.starts_column(row, lanes.start) {
                        edges.down[row][lanes.start].meet(edge(style, 3));
                    }
                    if lanes.end == columns || plan.starts_column(row, lanes.end) {
                        edges.down[row][lanes.end].meet(edge(style, 1));
                    }
                }
            };
        for (index, row) in plan.rows.iter().enumerate() {
            frame(*row, index..index + 1, 0..columns);
        }
        for group in &plan.groups {
            if !group.rows.is_empty() {
                frame(group.id, group.rows.clone(), 0..columns);
            }
        }
        for (index, lane) in plan.lanes.iter().enumerate() {
            if let Some(lane) = lane {
                frame(*lane, 0..rows, index..index + 1);
            }
        }
        frame(id, 0..rows, 0..columns);
        edges
    }

    fn cell_frame(&self, cell: &Cell, plan: &Plan, edges: &Edges, basis: f32) -> Frame {
        let mut frame = Frame::of(self.style(cell.id), basis);
        if plan.collapses {
            let widest = |found: &mut dyn Iterator<Item = f32>| found.fold(0.0, f32::max) / 2.0;
            let lanes = cell.column..cell.column + cell.columns;
            let rows = cell.row..cell.row + cell.rows;
            let across =
                |row: usize| widest(&mut lanes.clone().map(|lane| edges.across[row][lane].width));
            let down =
                |lane: usize| widest(&mut rows.clone().map(|row| edges.down[row][lane].width));
            frame.border = [
                across(rows.start),
                down(lanes.end),
                across(rows.end),
                down(lanes.start),
            ];
        }
        frame
    }

    fn table_frame(frame: &Frame, plan: &Plan, edges: &Edges) -> Frame {
        if !plan.collapses {
            return *frame;
        }
        let widest = |found: &mut dyn Iterator<Item = f32>| found.fold(0.0, f32::max) / 2.0;
        let across = |row: usize| widest(&mut edges.across[row].iter().map(|edge| edge.width));
        let down = |lane: usize| widest(&mut edges.down.iter().map(|row| row[lane].width));
        Frame {
            margin: frame.margin,
            border: [
                across(0),
                down(plan.columns),
                across(plan.rows.len()),
                down(0),
            ],
            padding: [0.0; 4],
        }
    }

    fn lanes(&self, plan: &Plan, edges: &Edges, is_fixed: bool) -> Vec<Lane> {
        let mut lanes = alloc::vec![Lane::default(); plan.columns];
        let read = |width: &Extent<Length>, added: f32| match width {
            Extent::Length(length) if !length.has_share() => {
                (Some(length.at(0.0).max(0.0) + added), None)
            }
            Extent::Length(length) => (None, Some(length.at(100.0).max(0.0) / 100.0)),
            _ => (None, None),
        };
        for (lane, found) in lanes.iter_mut().zip(&plan.lanes) {
            if let Some(found) = found {
                (lane.length, lane.share) = read(&self.style(*found).shape.width, 0.0);
                lane.least = lane.length.unwrap_or(0.0);
                lane.most = lane.least;
            }
        }
        let mut order: Vec<&Cell> = plan.cells.iter().collect();
        if is_fixed {
            order.retain(|cell| cell.row == 0);
        }
        order.sort_by_key(|cell| cell.columns);
        for cell in order {
            let style = self.style(cell.id);
            let frame = self.cell_frame(cell, plan, edges, 0.0);
            let edges = frame.across();
            let added = if style.shape.box_sizing == BoxSizing::Border {
                0.0
            } else {
                edges
            };
            let (length, share) = read(&style.shape.width, added);
            let own = Frame::of(style, 0.0);
            let mut widths = if is_fixed {
                Widths::default()
            } else {
                let found = self.stated_widths(cell.id, &own);
                let change = edges - own.across();
                Widths {
                    least: found.least + change,
                    most: found.most + change,
                }
            };
            if let Some(length) = length {
                widths.most = length.max(widths.least);
                if is_fixed {
                    widths.least = length;
                }
            }
            let range = cell.column..cell.column + cell.columns;
            let gaps = plan.gaps.0 * super::to_f32(cell.columns - 1);
            if cell.columns == 1 {
                let lane = &mut lanes[cell.column];
                lane.least = lane.least.max(widths.least);
                lane.most = lane.most.max(widths.most);
                if let (Some(length), false) = (length, is_fixed && lane.length.is_some()) {
                    lane.length = Some(lane.length.unwrap_or(0.0).max(length));
                }
                if let Some(share) = share {
                    lane.share = Some(lane.share.unwrap_or(0.0).max(share));
                }
                continue;
            }
            if let (Some(length), true) = (length, is_fixed) {
                for lane in &mut lanes[range] {
                    lane.length
                        .get_or_insert((length - gaps) / super::to_f32(cell.columns));
                }
                continue;
            }
            widen(&mut lanes[range.clone()], widths.least - gaps, |lane| {
                &mut lane.least
            });
            widen(&mut lanes[range.clone()], widths.most - gaps, |lane| {
                &mut lane.most
            });
            if let Some(share) = share {
                let taken: f32 = lanes[range.clone()]
                    .iter()
                    .filter_map(|lane| lane.share)
                    .sum();
                let open = lanes[range.clone()]
                    .iter()
                    .filter(|lane| lane.share.is_none())
                    .count();
                if open > 0 && share > taken {
                    let part = (share - taken) / super::to_f32(open);
                    for lane in &mut lanes[range] {
                        lane.share.get_or_insert(part);
                    }
                }
            }
        }
        for lane in &mut lanes {
            lane.most = lane.most.max(lane.least);
        }
        lanes
    }

    pub(super) fn table_widths(&self, id: BoxId, frame: &Frame) -> Widths {
        let plan = self.table_plan(id);
        let edges = self.table_edges(id, &plan);
        let frame = Self::table_frame(frame, &plan, &edges);
        let lanes = self.lanes(&plan, &edges, false);
        let gaps = plan.gaps.0 * super::to_f32(plan.columns + 1) + frame.across();
        let mut widths = Widths {
            least: lanes.iter().map(|lane| lane.least).sum::<f32>() + gaps,
            most: lanes.iter().map(|lane| lane.most).sum::<f32>() + gaps,
        };
        let mut left = 1.0_f32;
        let mut rest = 0.0;
        for lane in &lanes {
            if let Some(share) = lane.share.filter(|share| *share > 0.0) {
                left -= share;
                widths.most = widths.most.max(lane.most / share + gaps);
            } else {
                rest += lane.most;
            }
        }
        if left < 1.0 && rest > 0.0 {
            widths.most = widths.most.max(rest / left.max(0.01) + gaps);
        }
        for caption in &plan.captions {
            widths.least = widths.least.max(self.margin_widths(*caption).least);
        }
        widths.most = widths.most.max(widths.least);
        widths
    }

    pub(super) fn table(&self, id: BoxId, room: &Room, frame: &Frame) -> Fragment {
        let style = self.style(id);
        let plan = self.table_plan(id);
        let edges = self.table_edges(id, &plan);
        let frame = Self::table_frame(frame, &plan, &edges);
        let stated = room.fixed.0.or_else(|| self.table_width(id, &frame, room));
        let is_fixed = style.shape.table_layout == TableLayout::Fixed && stated.is_some();
        let widths = if is_fixed {
            Widths::default()
        } else {
            self.widths(id)
        };
        let width = stated.unwrap_or_else(|| {
            let stretch = room.width - frame.margins_across();
            self.limit_width(id, &frame, room, widths.most.min(stretch))
        });
        let width = width.max(widths.least);
        let lanes = self.lanes(&plan, &edges, is_fixed);
        let gaps = plan.gaps.0 * super::to_f32(plan.columns + 1);
        let inner = (width - frame.across() - gaps).max(0.0);
        let columns = divide(&lanes, inner, is_fixed);
        let whole = columns.iter().sum::<f32>() + if plan.columns == 0 { 0.0 } else { gaps };
        let width = width.max(whole + frame.across());
        let mut lefts = Vec::new();
        let mut x = frame.start().0 + plan.gaps.0;
        for column in &columns {
            lefts.push((x, x + column));
            x += column + plan.gaps.0;
        }
        if is_right_to_left(style) {
            for (left, right) in &mut lefts {
                (*left, *right) = (width - *right, width - *left);
            }
        }
        let mut table = self.table_rows(id, room, &frame, (&plan, &edges), &lefts, width);
        if plan.captions.is_empty() {
            return table;
        }
        let mut wrapper = Fragment::plain(id, (width, 0.0));
        wrapper.piece = Piece::Wrapper;
        let mut y = 0.0;
        y = self.captions(&plan, CaptionSide::Top, y, &mut wrapper);
        let table_y = y;
        y += table.size.1;
        super::reach(&mut table, self.tree);
        wrapper.baselines = table
            .baselines
            .map(|(first, last)| (first + table_y, last + table_y));
        wrapper.place((0.0, table_y), Rc::new(table));
        y = self.captions(&plan, CaptionSide::Bottom, y, &mut wrapper);
        wrapper.size.1 = y;
        wrapper
    }

    fn table_width(&self, id: BoxId, frame: &Frame, room: &Room) -> Option<f32> {
        let shape = &self.style(id).shape;
        let width = self.sized(id, &shape.width, frame, room)?;
        Some(self.limit_width(id, frame, room, width))
    }

    fn captions(&self, plan: &Plan, side: CaptionSide, y: f32, wrapper: &mut Fragment) -> f32 {
        let mut y = y;
        let width = wrapper.size.0;
        for caption in &plan.captions {
            let style = self.style(*caption);
            if style.text.caption_side != side {
                continue;
            }
            let frame = Frame::of(style, width);
            let room = Room {
                basis: width,
                width,
                ..Room::default()
            };
            let fragment = self.place(*caption, &room);
            y += frame.margin(0);
            let height = fragment.size.1;
            wrapper.place((frame.margin(3), y), fragment);
            y += height + frame.margin(2);
        }
        y
    }

    fn cell(&self, cell: &Cell, width: f32, frame: &Frame) -> Fragment {
        let inner = self.style(cell.id);
        let room = Room {
            basis: width,
            width,
            fixed: (Some(width), None),
            ..Room::default()
        };
        let plain = Frame::of(inner, width);
        if plain.border == frame.border {
            return Fragment::clone(&self.place(cell.id, &room));
        }
        let mut fragment = self.block_root(cell.id, &room, frame);
        self.hold(&mut fragment);
        fragment
    }

    fn row_heights(
        &self,
        plan: &Plan,
        cells: &[(Fragment, f32)],
        lines: &[f32],
        heights: &mut [f32],
    ) {
        for (cell, (fragment, line)) in plan.cells.iter().zip(cells) {
            if cell.rows == 1 {
                let moved = if sits_on_line(self.style(cell.id)) {
                    lines[cell.row] - line
                } else {
                    0.0
                };
                let height = &mut heights[cell.row];
                *height = height.max(fragment.size.1 + moved);
            }
        }
        for (cell, (fragment, _)) in plan.cells.iter().zip(cells) {
            if cell.rows > 1 {
                let rows = cell.row..cell.row + cell.rows;
                let gaps = plan.gaps.1 * super::to_f32(cell.rows - 1);
                let missing = fragment.size.1 - gaps - heights[rows.clone()].iter().sum::<f32>();
                if missing > 0.0 {
                    let whole: f32 = heights[rows.clone()].iter().sum();
                    for row in rows {
                        heights[row] += if whole > 0.0 {
                            missing * heights[row] / whole
                        } else {
                            missing / super::to_f32(cell.rows)
                        };
                    }
                }
            }
        }
    }

    fn table_rows(
        &self,
        id: BoxId,
        room: &Room,
        frame: &Frame,
        (plan, edges): (&Plan, &Edges),
        lefts: &[(f32, f32)],
        width: f32,
    ) -> Fragment {
        let style = self.style(id);
        let count = plan.rows.len();
        let mut heights = alloc::vec![0.0_f32; count];
        let mut lines = alloc::vec![0.0_f32; count];
        let mut is_stated = alloc::vec![false; count];
        for (index, row) in plan.rows.iter().enumerate() {
            let shape = &self.style(*row).shape;
            if let Some(height) = shape.height.at_known(room.height) {
                heights[index] = height;
                is_stated[index] = true;
            }
        }
        let area = |cell: &Cell| {
            let (first, last) = (lefts[cell.column], lefts[cell.column + cell.columns - 1]);
            (first.0.min(last.0), first.1.max(last.1))
        };
        let mut cells: Vec<(Fragment, f32)> = Vec::new();
        for cell in &plan.cells {
            let (left, right) = area(cell);
            let frame = self.cell_frame(cell, plan, edges, right - left);
            let fragment = self.cell(cell, right - left, &frame);
            let line = fragment.baselines.map_or_else(
                || fragment.size.1 - frame.border[2] - frame.padding[2],
                |(first, _)| first,
            );
            if sits_on_line(self.style(cell.id)) {
                lines[cell.row] = lines[cell.row].max(line);
            }
            cells.push((fragment, line));
        }
        self.row_heights(plan, &cells, &lines, &mut heights);
        let gaps = if count == 0 {
            0.0
        } else {
            plan.gaps.1 * super::to_f32(count + 1)
        };
        let content = heights.iter().sum::<f32>() + gaps;
        let height = self
            .outer_height(id, frame, room, width, content)
            .max(content + frame.down());
        let extra = height - frame.down() - content;
        fill_rows(&mut heights, &is_stated, extra);
        let mut tops = Vec::new();
        let mut y = frame.start().1 + plan.gaps.1;
        for height in &heights {
            tops.push((y, y + height));
            y += height + plan.gaps.1;
        }
        let mut table = Fragment::framed(id, (width, height), frame);
        self.add_lanes(&mut table, plan, lefts, &tops);
        let (left, right) = lefts
            .iter()
            .fold((f32::INFINITY, 0.0_f32), |(left, right), lane| {
                (left.min(lane.0), right.max(lane.1))
            });
        let mut cells = plan.cells.iter().zip(cells).peekable();
        let mut first_line = None;
        for group in &plan.groups {
            if group.rows.is_empty() {
                continue;
            }
            let top = tops[group.rows.start].0;
            let size = (right - left, tops[group.rows.end - 1].1 - top);
            let mut whole = Fragment::plain(group.id, size);
            for index in group.rows.clone() {
                let (from, to) = tops[index];
                let mut row = Fragment::plain(plan.rows[index], (right - left, to - from));
                while let Some((cell, (fragment, line))) =
                    cells.next_if(|(cell, _)| cell.row == index)
                {
                    let bottom = tops[cell.row + cell.rows - 1].1;
                    let fragment =
                        self.settle_cell(cell.id, fragment, bottom - from, lines[index] - line);
                    if let (None, Some((line, _))) = (first_line, fragment.baselines) {
                        first_line = Some(from + line);
                    }
                    row.place((area(cell).0 - left, 0.0), Rc::new(fragment));
                }
                self.hold(&mut row);
                super::reach(&mut row, self.tree);
                let shift = self.shift(row.id, (width, None));
                whole.place((shift.0, from - top + shift.1), Rc::new(row));
            }
            self.hold(&mut whole);
            super::reach(&mut whole, self.tree);
            let shift = self.shift(whole.id, (width, None));
            table.place((left + shift.0, top + shift.1), Rc::new(whole));
        }
        table.baselines = first_line.map(|line| (line, line));
        if plan.collapses {
            table.lines = collapsed(edges, lefts, &tops, is_right_to_left(style));
        }
        table
    }

    fn add_lanes(
        &self,
        table: &mut Fragment,
        plan: &Plan,
        lefts: &[(f32, f32)],
        tops: &[(f32, f32)],
    ) {
        let (Some(first), Some(last)) = (tops.first(), tops.last()) else {
            return;
        };
        for (lane, (left, right)) in plan.lanes.iter().zip(lefts) {
            if let Some(lane) = lane
                && self.style(*lane).paint.background_color.alpha > 0
            {
                let fragment = Fragment::plain(*lane, (right - left, last.1 - first.0));
                table.place((*left, first.0), Rc::new(fragment));
            }
        }
    }

    fn settle_cell(&self, id: BoxId, mut fragment: Fragment, height: f32, line: f32) -> Fragment {
        let style = self.style(id);
        let free = (height - fragment.size.1).max(0.0);
        let moved = match style.shape.vertical_align {
            VerticalAlign::Top => 0.0,
            VerticalAlign::Middle => free / 2.0,
            VerticalAlign::Bottom => free,
            _ => line.clamp(0.0, free),
        };
        fragment.size.1 = height;
        if moved > 0.0 {
            for child in &mut fragment.children {
                child.at.1 += moved;
            }
            for waiting in &mut fragment.waiting {
                waiting.at.1 += moved;
            }
            if let Some((first, last)) = &mut fragment.baselines {
                *first += moved;
                *last += moved;
            }
        }
        super::reach(&mut fragment, self.tree);
        fragment
    }
}

fn sits_on_line(style: &Style) -> bool {
    !matches!(
        style.shape.vertical_align,
        VerticalAlign::Top | VerticalAlign::Middle | VerticalAlign::Bottom
    )
}

fn widen(lanes: &mut [Lane], wanted: f32, pick: fn(&mut Lane) -> &mut f32) {
    let used: f32 = lanes.iter_mut().map(|lane| *pick(lane)).sum();
    let extra = wanted - used;
    if extra <= 0.0 {
        return;
    }
    let is_open = |lane: &Lane| lane.length.is_none() && lane.share.is_none();
    let has_open = lanes.iter().any(is_open);
    let takes = |lane: &Lane| !has_open || is_open(lane);
    let whole: f32 = lanes
        .iter()
        .filter(|lane| takes(lane))
        .map(|lane| lane.most)
        .sum();
    let count = super::to_f32(lanes.iter().filter(|lane| takes(lane)).count());
    for lane in lanes.iter_mut().filter(|lane| takes(lane)) {
        let part = if whole > 0.0 {
            lane.most / whole
        } else {
            1.0 / count
        };
        *pick(lane) += extra * part;
    }
}

fn divide(lanes: &[Lane], width: f32, is_fixed: bool) -> Vec<f32> {
    if is_fixed {
        let mut sizes: Vec<Option<f32>> = lanes
            .iter()
            .map(|lane| lane.length.or_else(|| Some(lane.share? * width)))
            .collect();
        let used: f32 = sizes.iter().flatten().sum();
        let open = sizes.iter().filter(|size| size.is_none()).count();
        let free = (width - used).max(0.0);
        if open == 0 && used > 0.0 && used < width {
            for size in sizes.iter_mut().flatten() {
                *size *= width / used;
            }
        }
        let part = free / super::to_f32(open.max(1));
        return sizes.into_iter().map(|size| size.unwrap_or(part)).collect();
    }
    let least = |lane: &Lane| lane.least;
    let by_share = |lane: &Lane| {
        lane.share
            .map_or(lane.least, |share| (share * width).max(lane.least))
    };
    let by_length = |lane: &Lane| match (lane.share, lane.length) {
        (None, Some(_)) => lane.most,
        _ => by_share(lane),
    };
    let most = |lane: &Lane| match lane.share {
        None => lane.most,
        Some(_) => by_share(lane),
    };
    let steps: [&dyn Fn(&Lane) -> f32; 4] = [&least, &by_share, &by_length, &most];
    let mut before: Vec<f32> = lanes.iter().map(least).collect();
    for step in steps {
        let after: Vec<f32> = lanes.iter().map(step).collect();
        let (low, high): (f32, f32) = (before.iter().sum(), after.iter().sum());
        if high >= width {
            let part = if high > low {
                ((width - low) / (high - low)).max(0.0)
            } else {
                1.0
            };
            return before
                .iter()
                .zip(&after)
                .map(|(before, after)| before + (after - before) * part)
                .collect();
        }
        before = after;
    }
    let extra = width - before.iter().sum::<f32>();
    let is_plain = |lane: &Lane| lane.share.is_none() && lane.length.is_none();
    let is_length = |lane: &Lane| lane.share.is_none();
    let any = |_: &Lane| true;
    let kinds: [&dyn Fn(&Lane) -> bool; 3] = [&is_plain, &is_length, &any];
    for takes in kinds {
        let count = lanes.iter().filter(|lane| takes(lane)).count();
        if count == 0 {
            continue;
        }
        let whole: f32 = lanes
            .iter()
            .zip(&before)
            .filter(|(lane, _)| takes(lane))
            .map(|(_, size)| size)
            .sum();
        for (lane, size) in lanes.iter().zip(&mut before) {
            if takes(lane) {
                *size += if whole > 0.0 {
                    extra * *size / whole
                } else {
                    extra / super::to_f32(count)
                };
            }
        }
        break;
    }
    before
}

fn collapsed(
    edges: &Edges,
    lefts: &[(f32, f32)],
    tops: &[(f32, f32)],
    mirrored: bool,
) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut add = |edge: &Edge, at: Point, size: (f32, f32), is_across: bool| {
        if edge.width > 0.0 && !matches!(edge.style, LineStyle::None | LineStyle::Hidden) {
            lines.push(Line {
                at,
                size,
                style: edge.style,
                color: edge.color,
                is_across,
            });
        }
    };
    let corner = |row: usize, lane: usize| {
        let mut width = 0.0_f32;
        for row in row.saturating_sub(1)..=row {
            if let Some(edge) = edges.down.get(row).and_then(|row| row.get(lane)) {
                width = width.max(edge.width);
            }
        }
        width / 2.0
    };
    for (row, across) in edges.across.iter().enumerate() {
        let y = tops.get(row).map_or_else(
            || tops.last().map_or(0.0, |(_, bottom)| *bottom),
            |(top, _)| *top,
        );
        for (lane, edge) in across.iter().enumerate() {
            let (left, right) = lefts[lane];
            let (before, after) = if mirrored {
                (corner(row, lane + 1), corner(row, lane))
            } else {
                (corner(row, lane), corner(row, lane + 1))
            };
            let at = (left - before, y - edge.width / 2.0);
            add(edge, at, (right - left + before + after, edge.width), true);
        }
    }
    for (row, down) in edges.down.iter().enumerate() {
        let (top, bottom) = tops[row];
        for (lane, edge) in down.iter().enumerate() {
            let x = match (lefts.get(lane), mirrored) {
                (Some((left, _)), false) => *left,
                (Some((_, right)), true) => *right,
                (None, false) => lefts.last().map_or(0.0, |(_, right)| *right),
                (None, true) => lefts.last().map_or(0.0, |(left, _)| *left),
            };
            let at = (x - edge.width / 2.0, top);
            add(edge, at, (edge.width, bottom - top), false);
        }
    }
    lines
}

fn fill_rows(heights: &mut [f32], is_stated: &[bool], extra: f32) {
    let count = heights.len();
    if extra > 0.01 && count > 0 {
        let open: Vec<usize> = (0..count).filter(|row| !is_stated[*row]).collect();
        let takers = if open.is_empty() {
            (0..count).collect()
        } else {
            open
        };
        let whole: f32 = takers.iter().map(|row| heights[*row]).sum();
        for row in &takers {
            heights[*row] += if whole > 0.0 {
                extra * heights[*row] / whole
            } else {
                extra / super::to_f32(takers.len())
            };
        }
    }
}
