use alloc::vec::Vec;

use choscormobile_ui::{Blending, Effects, Finish, Path, PixelRect, Rgba, Shape};

use super::pen::{Area, Corners, Limit, Pen, to_f32, whole};
use super::{Painter, View};
use crate::css::kinds::LineStyle;
use crate::css::properties::Style;
use crate::layout::{Fragment, Line, Piece, Point};

#[derive(Clone, Copy, PartialEq)]
struct Side {
    width: f32,
    style: LineStyle,
    color: Rgba,
}

pub fn corners(style: &Style, area: &Area) -> Corners {
    let paint = &style.paint;
    let (width, height) = area.size;
    let mut corners = [
        &paint.top_left_radius,
        &paint.top_right_radius,
        &paint.bottom_right_radius,
        &paint.bottom_left_radius,
    ]
    .map(|(across, down)| (across.at(width).max(0.0), down.at(height).max(0.0)));
    let mut share = 1.0_f32;
    for (one, two, length) in [
        (corners[0].0, corners[1].0, width),
        (corners[3].0, corners[2].0, width),
        (corners[0].1, corners[3].1, height),
        (corners[1].1, corners[2].1, height),
    ] {
        if one + two > length && one + two > 0.0 {
            share = share.min(length / (one + two));
        }
    }
    for corner in &mut corners {
        if corner.0 <= 0.0 || corner.1 <= 0.0 {
            *corner = (0.0, 0.0);
        }
        *corner = (corner.0 * share, corner.1 * share);
    }
    corners
}

pub fn inner(corners: &Corners, [top, right, bottom, left]: [f32; 4]) -> Corners {
    let less = |corner: (f32, f32), across: f32, down: f32| {
        let (width, height) = (corner.0 - across, corner.1 - down);
        if width <= 0.0 || height <= 0.0 {
            (0.0, 0.0)
        } else {
            (width, height)
        }
    };
    [
        less(corners[0], left, top),
        less(corners[1], right, top),
        less(corners[2], right, bottom),
        less(corners[3], left, bottom),
    ]
}

pub fn outer(corners: &Corners, by: f32) -> Corners {
    corners.map(|(width, height)| {
        if width > 0.0 {
            ((width + by).max(0.0), (height + by).max(0.0))
        } else {
            (0.0, 0.0)
        }
    })
}

fn shaded(color: Rgba, darker: bool) -> Rgba {
    let change = |part: u8| {
        let part = f32::from(part);
        let part = if darker { part * 0.6 } else { part };
        u8::try_from(whole(part)).unwrap_or(u8::MAX)
    };
    Rgba {
        red: change(color.red),
        green: change(color.green),
        blue: change(color.blue),
        alpha: color.alpha,
    }
}

fn polygon(points: &[Point], pen: &Pen) -> Path {
    let mut path = Path::default();
    for (index, point) in points.iter().enumerate() {
        let dot = pen.dot(*point);
        if index == 0 {
            path.move_to(dot);
        } else {
            path.line_to(dot);
        }
    }
    path.close();
    path
}

fn ring(pen: &Pen, outside: &Area, outer: &Corners, hole: &Area, inner: &Corners) -> Path {
    let mut path = pen.rounded(outside, outer);
    if hole.size.0 > 0.0 && hole.size.1 > 0.0 {
        path.append(&pen.rounded(hole, inner).reversed(), |point| point);
    }
    path
}

impl Painter<'_> {
    pub(super) fn borders(
        &mut self,
        fragment: &Fragment,
        style: &Style,
        area: &Area,
        corners: &Corners,
        view: &View,
    ) {
        let widths = fragment.border;
        if widths.iter().all(|width| *width <= 0.0) {
            return;
        }
        let (shape, paint) = (&style.shape, &style.paint);
        let current = style.text.color;
        let side = |index: usize, line: LineStyle, color: Option<Rgba>| Side {
            width: widths[index],
            style: line,
            color: color.unwrap_or(current),
        };
        let mut sides = [
            side(0, shape.border_top_style, paint.border_top_color),
            side(1, shape.border_right_style, paint.border_right_color),
            side(2, shape.border_bottom_style, paint.border_bottom_color),
            side(3, shape.border_left_style, paint.border_left_color),
        ];
        if let Piece::Inline { starts, ends } = fragment.piece {
            if !starts {
                sides[3].width = 0.0;
            }
            if !ends {
                sides[1].width = 0.0;
            }
        }
        self.sides(&sides, area, corners, view.limit);
    }

    fn sides(&mut self, sides: &[Side; 4], area: &Area, corners: &Corners, limit: Limit) {
        let is_round = corners.iter().any(|corner| corner.0 > 0.0);
        let widths = sides.map(|side| side.width);
        let shown: Vec<&Side> = sides.iter().filter(|side| side.width > 0.0).collect();
        let Some(first) = shown.first() else {
            return;
        };
        let is_even = shown
            .iter()
            .all(|side| side.color == first.color && side.style == first.style);
        let hole = area.inset(widths);
        if is_even && matches!(first.style, LineStyle::Solid) {
            if is_round {
                let path = ring(&self.pen, area, corners, &hole, &inner(corners, widths));
                self.pen.path(path, first.color, limit);
            } else {
                self.frame(area, &hole, first.color, limit);
            }
            return;
        }
        if is_even && first.style == LineStyle::Double {
            let third = widths.map(|width| width / 3.0);
            let (near, far) = (
                area.inset(third),
                area.inset(third.map(|width| width * 2.0)),
            );
            let path = ring(&self.pen, area, corners, &near, &inner(corners, third));
            self.pen.path(path, first.color, limit);
            let twice = inner(corners, third.map(|width| width * 2.0));
            let path = ring(&self.pen, &far, &twice, &hole, &inner(corners, widths));
            self.pen.path(path, first.color, limit);
            return;
        }
        let start = is_round.then(|| self.pen.open());
        for (index, side) in sides.iter().enumerate() {
            if side.width > 0.0 && side.color.alpha > 0 {
                self.side(
                    index,
                    side,
                    area,
                    &hole,
                    if start.is_some() {
                        Limit {
                            round: None,
                            ..limit
                        }
                    } else {
                        limit
                    },
                );
            }
        }
        if let Some(start) = start {
            self.pen.cut();
            let path = ring(&self.pen, area, corners, &hole, &inner(corners, widths));
            self.pen.path(path, Rgba::from_hex(0xFF00_0000), limit);
            let finish = Finish {
                effects: Effects::NONE,
                blending: Blending::Normal,
                bend: None,
            };
            self.pen.close(start, finish, limit, 1.0);
        }
    }

    fn frame(&mut self, area: &Area, hole: &Area, color: Rgba, limit: Limit) {
        let (outer, inner) = (self.pen.snap(area), self.pen.snap(hole));
        let bars = [
            PixelRect {
                bottom: inner.top,
                ..outer
            },
            PixelRect {
                top: inner.bottom,
                ..outer
            },
            PixelRect {
                right: inner.left,
                top: inner.top,
                bottom: inner.bottom,
                ..outer
            },
            PixelRect {
                left: inner.right,
                top: inner.top,
                bottom: inner.bottom,
                ..outer
            },
        ];
        for bar in bars {
            self.pen
                .add(Shape::Fill { corner: 0 }, bar, color, None, limit);
        }
    }

    fn side(&mut self, index: usize, side: &Side, area: &Area, hole: &Area, limit: Limit) {
        let outer = self.pen.snap(area);
        let inner = self.pen.snap(hole);
        let scale = self.pen.scale;
        let corners = |rect: PixelRect| {
            let (left, top) = (to_f32(rect.left) / scale, to_f32(rect.top) / scale);
            let (right, bottom) = (to_f32(rect.right) / scale, to_f32(rect.bottom) / scale);
            [(left, top), (right, top), (right, bottom), (left, bottom)]
        };
        let (far, near) = (corners(outer), corners(inner));
        let next = (index + 1) % 4;
        let band = |from: f32, to: f32| {
            let between = |place: usize, share: f32| {
                (
                    far[place].0 + (near[place].0 - far[place].0) * share,
                    far[place].1 + (near[place].1 - far[place].1) * share,
                )
            };
            [
                between(index, from),
                between(next, from),
                between(next, to),
                between(index, to),
            ]
        };
        let is_low = index == 1 || index == 2;
        let bands: &[(f32, f32, bool)] = match side.style {
            LineStyle::None | LineStyle::Hidden => return,
            LineStyle::Dotted | LineStyle::Dashed => {
                self.dashes(index, side, area, limit);
                return;
            }
            LineStyle::Solid => &[(0.0, 1.0, false)],
            LineStyle::Double => &[(0.0, 1.0 / 3.0, false), (2.0 / 3.0, 1.0, false)],
            LineStyle::Inset => &[(0.0, 1.0, !is_low)],
            LineStyle::Outset => &[(0.0, 1.0, is_low)],
            LineStyle::Groove => &[(0.0, 0.5, !is_low), (0.5, 1.0, is_low)],
            LineStyle::Ridge => &[(0.0, 0.5, is_low), (0.5, 1.0, !is_low)],
        };
        for (from, to, is_dark) in bands {
            let points = band(*from, *to);
            let color = shaded(side.color, *is_dark);
            let is_flat = if index.is_multiple_of(2) {
                points[0].0 == points[3].0 && points[1].0 == points[2].0
            } else {
                points[0].1 == points[3].1 && points[1].1 == points[2].1
            };
            if is_flat {
                let (left, right) = (points[0].0.min(points[2].0), points[0].0.max(points[2].0));
                let (top, bottom) = (points[0].1.min(points[2].1), points[0].1.max(points[2].1));
                let area = Area {
                    at: (left, top),
                    size: (right - left, bottom - top),
                };
                self.pen.fill(&area, color, limit);
            } else {
                let path = polygon(&points, &self.pen);
                self.pen.path(path, color, limit);
            }
        }
    }

    fn dashes(&mut self, index: usize, side: &Side, area: &Area, limit: Limit) {
        let (x, y) = area.at;
        let (width, height) = area.size;
        let thick = side.width;
        let (at, length) = match index {
            0 => ((x, y), width),
            1 => ((x + width - thick, y), height),
            2 => ((x, y + height - thick), width),
            _ => ((x, y), height),
        };
        self.dashed(
            at,
            length,
            thick,
            index.is_multiple_of(2),
            side.style == LineStyle::Dotted,
            side.color,
            limit,
        );
    }

    #[expect(clippy::too_many_arguments)]
    pub(super) fn dashed(
        &mut self,
        at: Point,
        length: f32,
        thick: f32,
        is_across: bool,
        is_dotted: bool,
        color: Rgba,
        limit: Limit,
    ) {
        let dash = if is_dotted { thick } else { thick * 2.0 };
        let room = (length - dash).max(0.0);
        let steps = whole(room / (dash + if is_dotted { thick } else { dash })).clamp(1, 4000);
        let step = room / to_f32(steps);
        for index in 0..=steps {
            let along = step * to_f32(index);
            let area = Area {
                at: if is_across {
                    (at.0 + along, at.1)
                } else {
                    (at.0, at.1 + along)
                },
                size: if is_across {
                    (dash.min(length), thick)
                } else {
                    (thick, dash.min(length))
                },
            };
            if is_dotted && thick * self.pen.scale > 2.0 {
                let path = self.pen.rounded(&area, &[(thick / 2.0, thick / 2.0); 4]);
                self.pen.path(path, color, limit);
            } else {
                self.pen.fill(&area, color, limit);
            }
        }
    }

    pub(super) fn table_line(&mut self, line: &Line, at: Point, view: &View) {
        let area = Area {
            at: (at.0 + line.at.0, at.1 + line.at.1),
            size: line.size,
        };
        let (length, thick) = if line.is_across {
            line.size
        } else {
            (line.size.1, line.size.0)
        };
        match line.style {
            LineStyle::Dashed | LineStyle::Dotted => {
                let is_dotted = line.style == LineStyle::Dotted;
                self.dashed(
                    area.at,
                    length,
                    thick,
                    line.is_across,
                    is_dotted,
                    line.color,
                    view.limit,
                );
            }
            LineStyle::Double => {
                let third = thick / 3.0;
                let bars = if line.is_across {
                    [[0.0, 0.0, third * 2.0, 0.0], [third * 2.0, 0.0, 0.0, 0.0]]
                } else {
                    [[0.0, third * 2.0, 0.0, 0.0], [0.0, 0.0, 0.0, third * 2.0]]
                };
                for bar in bars {
                    self.pen.fill(&area.inset(bar), line.color, view.limit);
                }
            }
            _ => self.pen.fill(&area, line.color, view.limit),
        }
    }

    pub(super) fn outline(&mut self, style: &Style, area: &Area, view: &View) {
        let paint = &style.paint;
        if paint.outline_width <= 0.0
            || matches!(paint.outline_style, LineStyle::None | LineStyle::Hidden)
        {
            return;
        }
        let by = paint.outline_offset + paint.outline_width;
        let side = Side {
            width: paint.outline_width,
            style: paint.outline_style,
            color: paint.outline_color.unwrap_or(style.text.color),
        };
        let rounds = outer(&corners(style, area), by);
        self.sides(&[side; 4], &area.grown(by), &rounds, view.limit);
    }
}
