use alloc::rc::Rc;
use alloc::vec::Vec;

use super::align::{chosen, flipped, lean, spread};
use super::slots::{Lines, Slot, Slots, automatic};
use super::tracks::{Demand, sizes};
use super::tree::{BoxId, Kind};
use super::{Fragment, Frame, Layouter, Room, Waiting, Widths, hides, is_right_to_left};
use crate::css::kinds::{Align, Track};
use crate::css::values::{Extent, Length};

struct Plan {
    items: Vec<BoxId>,
    slots: Vec<Slot>,
    rows: Vec<Track<Length>>,
    columns: Vec<Track<Length>>,
    gaps: (f32, f32),
    empty_columns: Vec<usize>,
    aligns: (Align, Align),
}

fn extend(
    lines: &Lines,
    auto: &[Track<Length>],
    before: usize,
    count: usize,
) -> Vec<Track<Length>> {
    let place = |index: usize| i32::try_from(index).unwrap_or(0);
    let known = lines.tracks.len();
    (0..count)
        .map(|index| {
            if index < before {
                automatic(auto, place(index) - place(before))
            } else if let Some(track) = lines.tracks.get(index - before) {
                track.clone()
            } else {
                automatic(auto, place(index - before) - place(known))
            }
        })
        .collect()
}

fn offsets(sizes: &[f32], gap: f32, start: f32, between: f32, empty: &[usize]) -> Vec<(f32, f32)> {
    let mut at = start;
    sizes
        .iter()
        .enumerate()
        .map(|(index, size)| {
            let from = at;
            at += size;
            if !empty.contains(&index) {
                at += gap + between;
            }
            (from, from + size)
        })
        .collect()
}

impl Layouter<'_> {
    fn plan(&self, id: BoxId, inner: (Option<f32>, Option<f32>)) -> Plan {
        let style = self.style(id);
        let grid = &style.grid;
        let shape = &style.shape;
        let column_gap = shape
            .column_gap
            .as_ref()
            .map_or(0.0, |gap| gap.at(inner.0.unwrap_or(0.0)));
        let row_gap = shape.row_gap.at(inner.1.unwrap_or(0.0));
        let mut columns = Lines::read(&grid.columns, inner.0, column_gap, false);
        let mut rows = Lines::read(&grid.rows, inner.1, row_gap, false);
        columns.add_areas(&grid.areas, false, &grid.auto_columns);
        rows.add_areas(&grid.areas, true, &grid.auto_rows);
        let mut items: Vec<BoxId> = self
            .of(id)
            .children
            .iter()
            .copied()
            .filter(|child| !self.of(*child).is_out())
            .collect();
        items.sort_by_key(|child| self.style(*child).shape.order);
        let lines: Vec<_> = items
            .iter()
            .map(|child| {
                let grid = &self.style(*child).grid;
                (
                    &grid.row_start,
                    &grid.row_end,
                    &grid.column_start,
                    &grid.column_end,
                )
            })
            .collect();
        let placed = Slots::place(&lines, &rows, &columns, grid.flow);
        let mut across = extend(
            &columns,
            &grid.auto_columns,
            placed.before.1,
            placed.columns,
        );
        let mut empty_columns = Vec::new();
        for index in columns.fitted.clone() {
            let index = index + placed.before.1;
            let is_used = placed
                .items
                .iter()
                .any(|slot| slot.column <= index && index < slot.column + slot.columns);
            if !is_used {
                empty_columns.push(index);
                across[index] = Track {
                    least: crate::css::kinds::Breadth::Length(Length::ZERO),
                    most: crate::css::kinds::Breadth::Length(Length::ZERO),
                    fit: None,
                };
            }
        }
        Plan {
            rows: extend(&rows, &grid.auto_rows, placed.before.0, placed.rows),
            columns: across,
            items,
            slots: placed.items,
            gaps: (column_gap, row_gap),
            empty_columns,
            aligns: (shape.justify_items, shape.align_items),
        }
    }

    fn column_sizes(
        &self,
        plan: &Plan,
        available: Option<f32>,
        stretches: bool,
        is_least: bool,
    ) -> Vec<f32> {
        let demands: Vec<Demand> = plan
            .items
            .iter()
            .zip(&plan.slots)
            .map(|(id, slot)| {
                let widths = self.margin_widths(*id);
                let style = self.style(*id);
                let frame = Frame::of(style, 0.0);
                let auto = match &style.shape.min_width {
                    Extent::Auto if hides(style) => {
                        if matches!(style.shape.width, Extent::Auto) {
                            frame.across() + frame.margins_across()
                        } else {
                            widths.least
                        }
                    }
                    _ => widths.least,
                };
                Demand {
                    start: slot.column,
                    span: slot.columns,
                    least: widths.least,
                    most: if is_least { widths.least } else { widths.most },
                    auto,
                }
            })
            .collect();
        let gaps = plan.gaps.0 * super::to_f32(plan.empty_columns.len());
        let available = available.map(|available| available + gaps);
        sizes(&plan.columns, &demands, available, plan.gaps.0, stretches)
    }

    pub(super) fn grid_widths(&self, id: BoxId) -> Widths {
        let plan = self.plan(id, (None, None));
        let shown = plan.columns.len() - plan.empty_columns.len();
        let gaps = plan.gaps.0 * super::to_f32(shown.saturating_sub(1));
        let sum = |is_least| {
            let sizes = self.column_sizes(&plan, None, false, is_least);
            sizes.iter().sum::<f32>() + gaps
        };
        let (least, most) = (sum(true), sum(false));
        Widths {
            least,
            most: most.max(least),
        }
    }

    pub(super) fn grid(&self, id: BoxId, room: &Room, frame: &Frame) -> Fragment {
        let style = self.style(id);
        let shape = &style.shape;
        let width = self.outer_width(id, frame, room);
        let known = self.known_height(id, frame, room, width);
        let inner = (width - frame.across()).max(0.0);
        let inner_height = known.map(|height| (height - frame.down()).max(0.0));
        let plan = self.plan(id, (Some(inner), inner_height));
        let fills = |align| matches!(align, Align::Normal | Align::Stretch);
        let columns = self.column_sizes(&plan, Some(inner), fills(shape.justify_content), false);
        let backwards = is_right_to_left(style);
        let gaps = |gap: f32, count: usize| gap * super::to_f32(count.saturating_sub(1));
        let shown = columns.len() - plan.empty_columns.len();
        let free = inner - columns.iter().sum::<f32>() - gaps(plan.gaps.0, shown);
        let mut align = shape.justify_content;
        if backwards && matches!(align, Align::Left | Align::Right) {
            align = flipped(align);
        }
        let (start, between) = spread(align, free, shown);
        let across = offsets(&columns, plan.gaps.0, start, between, &plan.empty_columns);
        let demands = self.row_demands(&plan, &across);
        let stretches = fills(shape.align_content);
        let mut rows = sizes(&plan.rows, &demands, inner_height, plan.gaps.1, stretches);
        let row_gaps = gaps(plan.gaps.1, rows.len());
        let content = rows.iter().sum::<f32>() + row_gaps;
        let height = self.outer_height(id, frame, room, width, content);
        let inner_height = height - frame.down();
        if known.is_none() && inner_height > content + 0.01 {
            rows = sizes(
                &plan.rows,
                &demands,
                Some(inner_height),
                plan.gaps.1,
                stretches,
            );
        }
        let free = inner_height - rows.iter().sum::<f32>() - row_gaps;
        let (start, between) = spread(shape.align_content, free, rows.len());
        let down = offsets(&rows, plan.gaps.1, start, between, &[]);
        let mut fragment = Fragment::framed(id, (width, height), frame);
        self.place_items(
            &mut fragment,
            &plan,
            &across,
            &down,
            backwards.then_some(inner),
            frame,
        );
        for child in &self.of(id).children {
            if self.of(*child).is_out() {
                let own = &self.style(*child).shape;
                let lean = (
                    lean(chosen(own.justify_self, shape.justify_items)),
                    lean(chosen(own.align_self, shape.align_items)),
                );
                let (x, y) = frame.start();
                fragment.waiting.push(Waiting {
                    id: *child,
                    at: (x + inner * lean.0, y + inner_height * lean.1),
                    lean,
                });
            }
        }
        fragment
    }

    fn row_demands(&self, plan: &Plan, across: &[(f32, f32)]) -> Vec<Demand> {
        plan.items
            .iter()
            .zip(&plan.slots)
            .map(|(id, slot)| {
                let width = across[slot.column + slot.columns - 1].1 - across[slot.column].0;
                let (fragment, frame) = self.in_area(*id, plan.aligns, width, None);
                let height = fragment.size.1 + frame.margins_down();
                let style = self.style(*id);
                let scrolls = hides(style)
                    && matches!(style.shape.min_height, Extent::Auto)
                    && matches!(style.shape.height, Extent::Auto);
                Demand {
                    start: slot.row,
                    span: slot.rows,
                    least: height,
                    most: height,
                    auto: if scrolls {
                        frame.down() + frame.margins_down()
                    } else {
                        height
                    },
                }
            })
            .collect()
    }

    fn in_area(
        &self,
        id: BoxId,
        parent: (Align, Align),
        width: f32,
        height: Option<f32>,
    ) -> (Rc<Fragment>, Frame) {
        let found = self.of(id);
        let style = &found.style;
        let shape = &style.shape;
        let frame = Frame::of(style, width);
        let is_replaced = matches!(found.kind, Kind::Replaced(_));
        let normal = |own: Align, parent: Align| {
            let align = if own == Align::Auto { parent } else { own };
            !(is_replaced && align == Align::Normal) && chosen(own, parent) == Align::Stretch
        };
        let fills_across = normal(shape.justify_self, parent.0)
            && frame.margin[1].is_some()
            && frame.margin[3].is_some();
        let fills_down = normal(shape.align_self, parent.1)
            && frame.margin[0].is_some()
            && frame.margin[2].is_some()
            && matches!(shape.height, Extent::Auto)
            && (shape.ratio.value.is_none() || is_replaced);
        let mut room = Room {
            basis: width,
            width,
            height,
            shrinks: !fills_across,
            ..Room::default()
        };
        if fills_across && matches!(shape.width, Extent::Auto) && is_replaced {
            let wanted = width - frame.margins_across();
            room.fixed.0 = Some(self.limit_width(id, &frame, &room, wanted));
        }
        if let (true, Some(height)) = (fills_down, height) {
            let wanted = height - frame.margins_down();
            room.fixed.1 = Some(self.limit_height(style, &frame, wanted, Some(height)));
        }
        (self.place(id, &room), frame)
    }

    fn place_items(
        &self,
        fragment: &mut Fragment,
        plan: &Plan,
        across: &[(f32, f32)],
        down: &[(f32, f32)],
        mirrored: Option<f32>,
        frame: &Frame,
    ) {
        let origin = frame.start();
        let shape = &self.style(fragment.id).shape;
        let mut placed = Vec::new();
        for (id, slot) in plan.items.iter().zip(&plan.slots) {
            let (left, right) = (
                across[slot.column].0,
                across[slot.column + slot.columns - 1].1,
            );
            let (top, bottom) = (down[slot.row].0, down[slot.row + slot.rows - 1].1);
            let (child, own) = self.in_area(*id, plan.aligns, right - left, Some(bottom - top));
            let style = self.style(*id);
            let free = (
                right - left - child.size.0 - own.margins_across(),
                bottom - top - child.size.1 - own.margins_down(),
            );
            let (mut before, mut after) = (own.margin[3], own.margin[1]);
            let mut align = chosen(style.shape.justify_self, shape.justify_items);
            if mirrored.is_some() {
                (before, after) = (after, before);
                if matches!(align, Align::Left | Align::Right) {
                    align = flipped(align);
                }
            }
            let mut x = left + settle((before, after), align, free.0);
            if let Some(whole) = mirrored {
                x = whole - x - child.size.0;
            }
            let align = chosen(style.shape.align_self, shape.align_items);
            let y = top + settle((own.margin[0], own.margin[2]), align, free.1);
            let baseline = child.baselines.map_or(child.size.1, |(first, _)| first);
            placed.push((slot.row, align, (x, y), baseline, child));
        }
        let lowest = |row: usize| {
            placed
                .iter()
                .filter(|item| item.0 == row && item.1 == Align::Baseline)
                .map(|item| item.2.1 + item.3)
                .fold(0.0, f32::max)
        };
        let lows: Vec<f32> = placed.iter().map(|item| lowest(item.0)).collect();
        for ((row, align, (x, y), baseline, child), low) in placed.into_iter().zip(lows) {
            let y = if align == Align::Baseline {
                low - baseline
            } else {
                y
            };
            let shift = self.shift(child.id, (fragment.size.0, Some(fragment.size.1)));
            let line = origin.1 + y + baseline;
            let first = fragment.baselines.map_or(line, |(first, _)| first);
            if row == 0 && fragment.baselines.is_none() || row + 1 == down.len() {
                fragment.baselines = Some((first, line));
            }
            fragment.place((origin.0 + x + shift.0, origin.1 + y + shift.1), child);
        }
    }
}

fn settle(margins: (Option<f32>, Option<f32>), align: Align, free: f32) -> f32 {
    match margins {
        (None, None) => (free / 2.0).max(0.0),
        (None, Some(_)) => free.max(0.0),
        (Some(margin), None) => margin,
        (Some(margin), Some(_)) => margin + lean(align) * free,
    }
}
