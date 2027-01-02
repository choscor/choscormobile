use alloc::vec;
use alloc::vec::Vec;

use crate::drawing::{Cap, Join, Stroke};
use crate::geometry::{PixelRect, Point, Rect, Size};
use crate::num::{ceil, count_to_f32, coverage, floor, index, square_root, to_f32};

const CURVE_STEPS: usize = 10;
const CIRCLE_HANDLE: f32 = 0.552_284_8;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    contours: Vec<Vec<Point>>,
    is_even: bool,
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

const LONGEST_CURVE: f32 = 10_000.0;
const SHORTEST_DASH: f32 = 0.1;
const MOST_PIECES: u32 = 10_000;

fn distance(from: Point, to: Point) -> f32 {
    let (x, y) = (to.x - from.x, to.y - from.y);
    square_root(x * x + y * y)
}

fn finer(long: f32) -> usize {
    index(floor(square_root(long.min(LONGEST_CURVE)) * 0.5))
}

fn side(from: Point, to: Point, half: f32) -> Point {
    let length = distance(from, to).max(f32::MIN_POSITIVE);
    Point {
        x: (from.y - to.y) / length * half,
        y: (to.x - from.x) / length * half,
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
        let steps = CURVE_STEPS.max(finer(distance(start, control) + distance(control, end)));
        for step in 1..=steps {
            let amount = count_to_f32(step) / count_to_f32(steps);
            self.line_to(between(
                between(start, control, amount),
                between(control, end, amount),
                amount,
            ));
        }
    }

    pub fn curve_to(&mut self, first: Point, second: Point, end: Point) {
        let start = self.current();
        let long = distance(start, first) + distance(first, second) + distance(second, end);
        let steps = (CURVE_STEPS * 3).max(finer(long));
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

    #[must_use]
    pub fn stroke(&self, stroke: &Stroke) -> Self {
        let half = stroke.width * 0.5;
        let mut outline = Self::default();
        for contour in &self.contours {
            let mut points = contour.clone();
            points.dedup();
            let is_closed = points.len() > 2 && points.first() == points.last();
            for (&from, &to) in points.iter().zip(points.iter().skip(1)) {
                outline.bar(from, to, half);
            }
            for corner in points.windows(3) {
                if let &[before, at, after] = corner {
                    outline.join(before, at, after, stroke);
                }
            }
            match *points.as_slice() {
                [first, second, _] if is_closed => {
                    outline.join(second, first, second, stroke);
                }
                [first, second, .., before, _] if is_closed => {
                    outline.join(before, first, second, stroke);
                }
                [only] => outline.cap(only, only, stroke),
                [first, second, ..] => {
                    outline.cap(second, first, stroke);
                    if let [.., before, last] = *points.as_slice() {
                        outline.cap(before, last, stroke);
                    }
                }
                [] => {}
            }
        }
        outline
    }

    #[must_use]
    pub fn lines(mut self) -> Self {
        self.contours
            .retain(|contour| contour.iter().any(|point| Some(point) != contour.first()));
        self
    }

    fn bar(&mut self, from: Point, to: Point, half: f32) {
        let side = side(from, to, half);
        self.polygon(&[
            from.plus(side),
            from.minus(side),
            to.minus(side),
            to.plus(side),
        ]);
    }

    fn cap(&mut self, from: Point, end: Point, stroke: &Stroke) {
        let half = stroke.width * 0.5;
        match stroke.cap {
            Cap::Round => self.circle(end, half),
            Cap::Butt => {}
            Cap::Square => {
                let side = side(from, end, half);
                let ahead = Point {
                    x: side.y,
                    y: -side.x,
                };
                self.bar(end, end.plus(ahead), half);
            }
        }
    }

    fn join(&mut self, before: Point, at: Point, after: Point, stroke: &Stroke) {
        let half = stroke.width * 0.5;
        let (first, second) = (side(before, at, half), side(at, after, half));
        let square = half * half;
        let along = (first.x * second.x + first.y * second.y) / square.max(f32::MIN_POSITIVE);
        if stroke.join == Join::Round {
            self.circle(at, half);
            return;
        }
        let turn = first.x * second.y - first.y * second.x;
        let (first, second) = if turn > 0.0 {
            (at.minus(first), at.minus(second))
        } else {
            (at.plus(second), at.plus(first))
        };
        let reach = 2.0 / (1.0 + along).max(f32::MIN_POSITIVE);
        if stroke.join == Join::Miter && reach <= stroke.miter * stroke.miter {
            let middle = between(first, second, 0.5).minus(at);
            let tip = Point {
                x: at.x + middle.x * reach,
                y: at.y + middle.y * reach,
            };
            self.polygon(&[at, first, tip, second]);
        } else {
            self.polygon(&[at, first, second]);
        }
    }

    fn polygon(&mut self, points: &[Point]) {
        for (place, &point) in points.iter().enumerate() {
            if place == 0 {
                self.move_to(point);
            } else {
                self.line_to(point);
            }
        }
    }

    #[must_use]
    pub fn dashed(&self, dashes: &[f32], phase: f32) -> Self {
        let whole: f32 = dashes.iter().sum();
        let mut cut = Self::default();
        let mut pieces = 0;
        if whole < SHORTEST_DASH {
            return cut;
        }
        for contour in &self.contours {
            let turns = to_f32(floor(phase / whole));
            let mut left = phase - turns * whole;
            let mut dash = dashes.iter().copied().cycle();
            let mut room = dash.next().unwrap_or(whole);
            let mut is_drawn = true;
            while left >= room {
                left -= room;
                room = dash.next().unwrap_or(whole);
                is_drawn = !is_drawn;
            }
            room -= left;
            let mut is_open = false;
            for (&from, &to) in contour.iter().zip(contour.iter().skip(1)) {
                let length = distance(from, to);
                let mut at = 0.0;
                while at < length && pieces < MOST_PIECES {
                    pieces += 1;
                    let end = (at + room).min(length);
                    if is_drawn {
                        if !is_open {
                            cut.move_to(between(from, to, at / length));
                            is_open = true;
                        }
                        cut.line_to(between(from, to, end / length));
                    }
                    room -= end - at;
                    at = end;
                    if room <= SHORTEST_DASH * 0.5 {
                        room = dash.next().unwrap_or(whole).max(SHORTEST_DASH);
                        is_drawn = !is_drawn;
                        is_open = false;
                    }
                }
            }
        }
        cut
    }

    pub fn close(&mut self) {
        if let Some(&first) = self.contours.last().and_then(|contour| contour.first()) {
            self.line_to(first);
            self.move_to(first);
        }
    }

    pub fn rounded(area: Rect, corner: f32) -> Self {
        Self::uneven(area, [corner; 4])
    }

    pub fn uneven(area: Rect, corners: [f32; 4]) -> Self {
        let most = area.size.width.min(area.size.height) * 0.5;
        Self::with_corners(
            area,
            corners.map(|corner| {
                let corner = corner.clamp(0.0, most.max(0.0));
                Size {
                    width: corner,
                    height: corner,
                }
            }),
        )
    }

    pub fn ellipse(area: Rect) -> Self {
        let size = Size {
            width: area.size.width * 0.5,
            height: area.size.height * 0.5,
        };
        Self::with_corners(area, [size; 4])
    }

    pub fn with_corners(area: Rect, corners: [Size; 4]) -> Self {
        let (width, height) = (area.size.width, area.size.height);
        let place = |x: f32, y: f32| Point {
            x: area.origin.x + x,
            y: area.origin.y + y,
        };
        let flips: [&dyn Fn(f32, f32) -> Point; 4] = [
            &|x, y| place(x, y),
            &|x, y| place(width - x, y),
            &|x, y| place(width - x, height - y),
            &|x, y| place(x, height - y),
        ];
        let mut path = Self::default();
        path.move_to(place(corners[0].width, 0.0));
        for (number, (corner, at)) in corners
            .iter()
            .zip(flips)
            .enumerate()
            .cycle()
            .skip(1)
            .take(4)
        {
            let (across, down) = (corner.width, corner.height);
            let inner = 1.0 - CIRCLE_HANDLE;
            let side = (at(0.0, down), at(0.0, down * inner));
            let level = (at(across, 0.0), at(across * inner, 0.0));
            let ((start, first), (end, second)) = if number % 2 == 0 {
                (side, level)
            } else {
                (level, side)
            };
            path.line_to(start);
            path.turn_to(first, second, end);
        }
        path
    }

    fn turn_to(&mut self, first: Point, second: Point, end: Point) {
        if self.current() != end {
            self.curve_to(first, second, end);
        }
    }

    #[must_use]
    pub const fn even(mut self, is_even: bool) -> Self {
        self.is_even = is_even;
        self
    }

    #[must_use]
    pub fn reversed(mut self) -> Self {
        for contour in &mut self.contours {
            contour.reverse();
        }
        self
    }

    #[must_use]
    pub fn map(&self, place: impl Fn(Point) -> Point) -> Self {
        let mut mapped = Self::default().even(self.is_even);
        mapped.append(self, place);
        mapped
    }

    #[must_use]
    pub fn trim(&self, from: f32, to: f32) -> Self {
        let length = |from: &Point, to: &Point| distance(*from, *to);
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
        raster.finish(self.is_even)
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

fn folded(total: f32) -> f32 {
    let half = total.abs() * 0.5;
    let rest = (half - to_f32(floor(half))) * 2.0;
    if rest > 1.0 { 2.0 - rest } else { rest }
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

    fn finish(self, is_even: bool) -> Mask {
        let width = self.width - 1;
        let mut output = Vec::with_capacity(width * index(self.bounds.height()));
        for row in self.change.chunks(self.width) {
            let mut total = 0.0;
            for change in row.iter().take(width) {
                total += change;
                output.push(coverage(if is_even { folded(total) } else { total }));
            }
        }
        Mask {
            bounds: self.bounds,
            coverage: output,
        }
    }
}
