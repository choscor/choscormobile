use alloc::vec;
use alloc::vec::Vec;

use crate::geometry::{PixelRect, Point, Rect, Size};
use crate::num::{ceil, count_to_f32, coverage, floor, index, square_root, to_f32};

const CURVE_STEPS: usize = 10;
const CIRCLE_HANDLE: f32 = 0.552_284_8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    contours: Vec<Vec<Point>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mask {
    pub bounds: PixelRect,
    pub coverage: Vec<u8>,
}

fn between(from: Point, to: Point, amount: f32) -> Point {
    Point {
        x: from.x + (to.x - from.x) * amount,
        y: from.y + (to.y - from.y) * amount,
    }
}

impl Path {
    pub fn move_to(&mut self, point: Point) {
        self.contours.push(vec![point]);
    }

    pub fn line_to(&mut self, point: Point) {
        if let Some(contour) = self.contours.last_mut() {
            contour.push(point);
        }
    }

    pub fn quad_to(&mut self, control: Point, end: Point) {
        let start = self.current();
        for step in 1..=CURVE_STEPS {
            let amount = count_to_f32(step) / count_to_f32(CURVE_STEPS);
            self.line_to(between(
                between(start, control, amount),
                between(control, end, amount),
                amount,
            ));
        }
    }

    pub fn curve_to(&mut self, first: Point, second: Point, end: Point) {
        let start = self.current();
        let steps = CURVE_STEPS * 3;
        for step in 1..=steps {
            let amount = count_to_f32(step) / count_to_f32(steps);
            let middle = between(first, second, amount);
            let early = between(between(start, first, amount), middle, amount);
            let late = between(middle, between(second, end, amount), amount);
            self.line_to(between(early, late, amount));
        }
    }

    pub fn circle(&mut self, center: Point, radius: f32) {
        let handle = radius * CIRCLE_HANDLE;
        let at = |x: f32, y: f32| Point {
            x: center.x + x,
            y: center.y + y,
        };
        self.move_to(at(radius, 0.0));
        self.curve_to(at(radius, handle), at(handle, radius), at(0.0, radius));
        self.curve_to(at(-handle, radius), at(-radius, handle), at(-radius, 0.0));
        self.curve_to(at(-radius, -handle), at(-handle, -radius), at(0.0, -radius));
        self.curve_to(at(handle, -radius), at(radius, -handle), at(radius, 0.0));
    }

    pub fn stroke(&self, half_width: f32) -> Self {
        let mut outline = Self::default();
        for contour in &self.contours {
            for (&from, &to) in contour.iter().zip(contour.iter().skip(1)) {
                outline.capsule(from, to, half_width);
            }
        }
        outline
    }

    fn capsule(&mut self, from: Point, to: Point, half_width: f32) {
        self.circle(from, half_width);
        self.circle(to, half_width);
        let (x, y) = (to.x - from.x, to.y - from.y);
        let length = square_root(x * x + y * y);
        if length <= 0.0 {
            return;
        }
        let side = Point {
            x: -y / length * half_width,
            y: x / length * half_width,
        };
        self.move_to(Point {
            x: from.x + side.x,
            y: from.y + side.y,
        });
        self.line_to(Point {
            x: from.x - side.x,
            y: from.y - side.y,
        });
        self.line_to(Point {
            x: to.x - side.x,
            y: to.y - side.y,
        });
        self.line_to(Point {
            x: to.x + side.x,
            y: to.y + side.y,
        });
    }

    pub fn close(&mut self) {
        if let Some(&first) = self.contours.last().and_then(|contour| contour.first()) {
            self.line_to(first);
            self.move_to(first);
        }
    }

    pub fn rounded(area: Rect, corner: f32) -> Self {
        let size = area.size;
        let corner = corner.clamp(0.0, size.width.min(size.height) * 0.5);
        Self::with_corners(
            area,
            Size {
                width: corner,
                height: corner,
            },
        )
    }

    pub fn ellipse(area: Rect) -> Self {
        let size = Size {
            width: area.size.width * 0.5,
            height: area.size.height * 0.5,
        };
        Self::with_corners(area, size)
    }

    fn with_corners(area: Rect, corner: Size) -> Self {
        let origin = area.origin;
        let (width, height) = (area.size.width, area.size.height);
        let (across, down) = (corner.width, corner.height);
        let (inner_across, inner_down) =
            (across * (1.0 - CIRCLE_HANDLE), down * (1.0 - CIRCLE_HANDLE));
        let at = |x: f32, y: f32| Point {
            x: origin.x + x,
            y: origin.y + y,
        };
        let mut path = Self::default();
        path.move_to(at(across, 0.0));
        path.line_to(at(width - across, 0.0));
        path.turn_to(
            at(width - inner_across, 0.0),
            at(width, inner_down),
            at(width, down),
        );
        path.line_to(at(width, height - down));
        path.turn_to(
            at(width, height - inner_down),
            at(width - inner_across, height),
            at(width - across, height),
        );
        path.line_to(at(across, height));
        path.turn_to(
            at(inner_across, height),
            at(0.0, height - inner_down),
            at(0.0, height - down),
        );
        path.line_to(at(0.0, down));
        path.turn_to(at(0.0, inner_down), at(inner_across, 0.0), at(across, 0.0));
        path
    }

    fn turn_to(&mut self, first: Point, second: Point, end: Point) {
        if self.current() != end {
            self.curve_to(first, second, end);
        }
    }

    pub fn map(&self, place: impl Fn(Point) -> Point) -> Self {
        let mut mapped = Self::default();
        mapped.append(self, place);
        mapped
    }

    pub fn trim(&self, from: f32, to: f32) -> Self {
        let length = |from: &Point, to: &Point| {
            let (x, y) = (to.x - from.x, to.y - from.y);
            square_root(x * x + y * y)
        };
        let pairs = |contour: &[Point]| {
            let next = contour.iter().skip(1).copied();
            contour.iter().copied().zip(next).collect::<Vec<_>>()
        };
        let lines: Vec<_> = self.contours.iter().map(|contour| pairs(contour)).collect();
        let total: f32 = lines
            .iter()
            .flatten()
            .map(|(from, to)| length(from, to))
            .sum();
        let (start, end) = (total * from, total * to);
        let mut trimmed = Self::default();
        let mut at = 0.0;
        for line in &lines {
            let mut drawing = false;
            for (from, to) in line {
                let step = length(from, to);
                let (first, last) = ((start - at).max(0.0), (end - at).min(step));
                if step > 0.0 && first < last {
                    if !drawing {
                        trimmed.move_to(between(*from, *to, first / step));
                        drawing = true;
                    }
                    trimmed.line_to(between(*from, *to, last / step));
                }
                at += step;
            }
        }
        trimmed
    }

    pub fn bounds(&self) -> PixelRect {
        bounds_of(&self.contours)
    }

    pub fn append(&mut self, other: &Self, place: impl Fn(Point) -> Point) {
        for contour in &other.contours {
            self.contours
                .push(contour.iter().map(|&point| place(point)).collect());
        }
    }

    pub fn top_leading_corner(radius: f32) -> Self {
        let inner = radius * (1.0 - CIRCLE_HANDLE);
        let mut path = Self::default();
        path.move_to(Point { x: 0.0, y: radius });
        path.curve_to(
            Point { x: 0.0, y: inner },
            Point { x: inner, y: 0.0 },
            Point { x: radius, y: 0.0 },
        );
        path.line_to(Point {
            x: radius,
            y: radius,
        });
        path
    }

    pub fn rasterize(&self, place: impl Fn(Point) -> Point) -> Mask {
        let placed = self.map(place);
        placed.rasterize_within(placed.bounds())
    }

    pub fn rasterize_within(&self, bounds: PixelRect) -> Mask {
        let mut raster = Raster::new(bounds);
        for contour in &self.contours {
            let ends = contour.iter().skip(1).chain(contour.first());
            for (&from, &to) in contour.iter().zip(ends) {
                raster.edge(from, to);
            }
        }
        raster.finish()
    }

    fn current(&self) -> Point {
        self.contours
            .last()
            .and_then(|contour| contour.last())
            .copied()
            .unwrap_or_default()
    }
}

fn bounds_of(contours: &[Vec<Point>]) -> PixelRect {
    let mut points = contours.iter().flatten();
    let Some(&first) = points.next() else {
        return PixelRect::default();
    };
    let (mut low, mut high) = (first, first);
    for point in points {
        low = Point {
            x: low.x.min(point.x),
            y: low.y.min(point.y),
        };
        high = Point {
            x: high.x.max(point.x),
            y: high.y.max(point.y),
        };
    }
    PixelRect {
        left: floor(low.x),
        top: floor(low.y),
        right: ceil(high.x).saturating_add(1),
        bottom: ceil(high.y),
    }
}

struct Raster {
    bounds: PixelRect,
    width: usize,
    change: Vec<f32>,
}

impl Raster {
    fn new(bounds: PixelRect) -> Self {
        let width = index(bounds.width()) + 1;
        Self {
            bounds,
            width,
            change: vec![0.0; width * index(bounds.height())],
        }
    }

    fn add(&mut self, row: i32, column: i32, amount: f32) {
        let position = index(row) * self.width + index(column).min(self.width - 1);
        if let Some(cell) = self.change.get_mut(position) {
            *cell += amount;
        }
    }

    fn edge(&mut self, from: Point, to: Point) {
        let origin = Point {
            x: to_f32(self.bounds.left),
            y: to_f32(self.bounds.top),
        };
        let (upper, lower, direction) = if from.y < to.y {
            (from, to, 1.0)
        } else {
            (to, from, -1.0)
        };
        let (top, bottom) = (upper.y - origin.y, lower.y - origin.y);
        if top >= bottom {
            return;
        }
        let slope = (lower.x - upper.x) / (bottom - top);
        let rows = floor(top).max(0)..ceil(bottom).min(self.bounds.height());
        for row in rows {
            let (start, end) = (top.max(to_f32(row)), bottom.min(to_f32(row) + 1.0));
            let x = upper.x - origin.x + slope * (start - top);
            let next = x + slope * (end - start);
            self.cut(row, x.min(next), x.max(next), (end - start) * direction);
        }
    }

    fn cut(&mut self, row: i32, left: f32, right: f32, amount: f32) {
        let edge = count_to_f32(self.width - 1);
        if right <= 0.0 {
            self.add(row, 0, amount);
        } else if left < 0.0 {
            let outside = -left / (right - left);
            self.add(row, 0, amount * outside);
            self.cut(row, 0.0, right, amount * (1.0 - outside));
        } else if right > edge {
            if left >= edge {
                return;
            }
            let inside = (edge - left) / (right - left);
            self.span(row, left, edge, amount * inside);
        } else {
            self.span(row, left, right, amount);
        }
    }

    fn span(&mut self, row: i32, left: f32, right: f32, amount: f32) {
        let first = floor(left);
        let last = ceil(right).max(first + 1);
        let (mut area, mut covered) = (0.0, 0.0);
        for column in first..last {
            let edge = to_f32(column) + 1.0;
            let next_area = if right <= edge {
                edge - f32::midpoint(left, right)
            } else {
                (edge - left) * (edge - left) * 0.5 / (right - left)
            };
            let next_covered = next_area - area;
            self.add(row, column, amount * (next_covered - covered));
            (area, covered) = (next_area, next_covered);
        }
        self.add(row, last, amount * (1.0 - covered));
    }

    fn finish(self) -> Mask {
        let width = self.width - 1;
        let mut output = Vec::with_capacity(width * index(self.bounds.height()));
        for row in self.change.chunks(self.width) {
            let mut total = 0.0;
            for change in row.iter().take(width) {
                total += change;
                output.push(coverage(total));
            }
        }
        Mask {
            bounds: self.bounds,
            coverage: output,
        }
    }
}
