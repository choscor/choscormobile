use alloc::vec::Vec;

use choscormobile_math as math;
use choscormobile_ui::{Matrix, Point, Step};

const MOST_STEPS: usize = 50_000;
const SAMPLES: u8 = 8;

pub struct Numbers<'n> {
    rest: &'n str,
}

impl<'n> Numbers<'n> {
    pub const fn new(rest: &'n str) -> Self {
        Self { rest }
    }

    fn skip(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|letter: char| letter.is_ascii_whitespace() || letter == ',');
    }

    fn cut(&mut self, count: usize) -> &'n str {
        let (taken, rest) = self.rest.split_at_checked(count).unwrap_or((self.rest, ""));
        self.rest = rest;
        taken
    }

    fn letter(&mut self) -> Option<char> {
        self.skip();
        let first = self.rest.chars().next()?;
        first.is_ascii_alphabetic().then(|| {
            self.cut(1);
            first
        })
    }

    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let found = match self.rest.as_bytes().first()? {
            b'0' => false,
            b'1' => true,
            _ => return None,
        };
        self.cut(1);
        Some(found)
    }

    fn pair(&mut self) -> Option<Point> {
        Some(Point {
            x: self.next()?,
            y: self.next()?,
        })
    }
}

impl Iterator for Numbers<'_> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        self.skip();
        let bytes = self.rest.as_bytes();
        let digits = |mut at: usize| {
            while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            at
        };
        let sign = |at: usize| at + usize::from(matches!(bytes.get(at), Some(b'+' | b'-')));
        let mut end = digits(sign(0));
        if bytes.get(end) == Some(&b'.') {
            end = digits(end + 1);
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let start = sign(end + 1);
            let after = digits(start);
            if after > start {
                end = after;
            }
        }
        let found: f32 = self.rest.get(..end)?.parse().ok()?;
        self.cut(end);
        found.is_finite().then_some(found)
    }
}

fn between(one: Point, two: Point, share: f32) -> Point {
    Point {
        x: one.x + (two.x - one.x) * share,
        y: one.y + (two.y - one.y) * share,
    }
}

fn mirrored(about: Point, other: Option<Point>) -> Point {
    other.map_or(about, |other| Point {
        x: about.x * 2.0 - other.x,
        y: about.y * 2.0 - other.y,
    })
}

#[derive(Default)]
struct Walk {
    steps: Vec<Step>,
    at: Point,
    start: Point,
    cubic: Option<Point>,
    quad: Option<Point>,
}

impl Walk {
    fn go(&mut self, command: char, numbers: &mut Numbers<'_>) -> Option<()> {
        let from = self.at;
        let base = if command.is_ascii_lowercase() {
            from
        } else {
            Point::default()
        };
        let place = |point: Point| point.plus(base);
        let (cubic, quad) = (self.cubic.take(), self.quad.take());
        match command.to_ascii_lowercase() {
            'm' => {
                self.at = place(numbers.pair()?);
                self.start = self.at;
                self.steps.push(Step::Move(self.at));
            }
            'l' => self.line(place(numbers.pair()?)),
            'h' => {
                let x = numbers.next()? + base.x;
                self.line(Point { x, y: from.y });
            }
            'v' => {
                let y = numbers.next()? + base.y;
                self.line(Point { x: from.x, y });
            }
            'c' | 's' => {
                let first = if command.eq_ignore_ascii_case(&'c') {
                    place(numbers.pair()?)
                } else {
                    mirrored(from, cubic)
                };
                let second = place(numbers.pair()?);
                self.at = place(numbers.pair()?);
                self.cubic = Some(second);
                self.steps.push(Step::Curve(first, second, self.at));
            }
            'q' | 't' => {
                let by = if command.eq_ignore_ascii_case(&'q') {
                    place(numbers.pair()?)
                } else {
                    mirrored(from, quad)
                };
                self.at = place(numbers.pair()?);
                self.quad = Some(by);
                self.steps.push(Step::Quad(by, self.at));
            }
            'a' => {
                let radii = numbers.pair()?;
                let turn = numbers.next()?;
                let (is_large, is_forward) = (numbers.flag()?, numbers.flag()?);
                let to = place(numbers.pair()?);
                self.arc(radii, turn, is_large, is_forward, to);
            }
            _ => return None,
        }
        Some(())
    }

    fn line(&mut self, to: Point) {
        self.at = to;
        self.steps.push(Step::Line(to));
    }

    #[expect(clippy::cast_possible_truncation)]
    fn arc(&mut self, radii: Point, turn: f32, is_large: bool, is_forward: bool, to: Point) {
        let from = self.at;
        let (mut across, mut down) = (f64::from(radii.x).abs(), f64::from(radii.y).abs());
        if across <= 0.0 || down <= 0.0 || from == to {
            self.line(to);
            return;
        }
        let turn = f64::from(turn).to_radians();
        let (sine, cosine) = (math::sine(turn), math::cosine(turn));
        let half_x = f64::from(from.x - to.x) / 2.0;
        let half_y = f64::from(from.y - to.y) / 2.0;
        let x = cosine * half_x + sine * half_y;
        let y = cosine * half_y - sine * half_x;
        let need = (x / across) * (x / across) + (y / down) * (y / down);
        if need > 1.0 {
            across *= math::square_root(need);
            down *= math::square_root(need);
        }
        let share = (1.0 / need - 1.0).max(0.0);
        let share = math::square_root(share) * if is_large == is_forward { -1.0 } else { 1.0 };
        let center = (share * across * y / down, -share * down * x / across);
        let first = math::arc_tangent_of((y - center.1) / down, (x - center.0) / across);
        let last = math::arc_tangent_of((-y - center.1) / down, (-x - center.0) / across);
        let whole = core::f64::consts::TAU;
        let mut sweep = last - first;
        if is_forward && sweep < 0.0 {
            sweep += whole;
        } else if !is_forward && sweep > 0.0 {
            sweep -= whole;
        }
        let middle = (
            f64::from(from.x + to.x) / 2.0,
            f64::from(from.y + to.y) / 2.0,
        );
        let spot = |x: f64, y: f64| {
            let (x, y) = (center.0 + x * across, center.1 + y * down);
            Point {
                x: (middle.0 + cosine * x - sine * y) as f32,
                y: (middle.1 + sine * x + cosine * y) as f32,
            }
        };
        let count = math::ceil(sweep.abs() / core::f64::consts::FRAC_PI_2 - 0.001).clamp(1.0, 4.0);
        let step = sweep / count;
        let handle = 4.0 / 3.0 * math::tangent(step / 4.0);
        let mut angle = first;
        let pieces = (1..=4_u8).take_while(|piece| f64::from(*piece) <= count);
        for piece in pieces {
            let next = angle + step;
            let (sine, cosine) = (math::sine(angle), math::cosine(angle));
            let (next_sine, next_cosine) = (math::sine(next), math::cosine(next));
            let end = if f64::from(piece) >= count {
                to
            } else {
                spot(next_cosine, next_sine)
            };
            self.steps.push(Step::Curve(
                spot(cosine - handle * sine, sine + handle * cosine),
                spot(
                    next_cosine + handle * next_sine,
                    next_sine - handle * next_cosine,
                ),
                end,
            ));
            angle = next;
        }
        self.at = to;
    }
}

pub fn path(data: &str) -> Vec<Step> {
    let mut numbers = Numbers::new(data);
    let mut walk = Walk::default();
    let mut command = None;
    while walk.steps.len() < MOST_STEPS {
        if let Some(letter) = numbers.letter() {
            if letter.eq_ignore_ascii_case(&'z') {
                walk.steps.push(Step::Close);
                walk.at = walk.start;
                command = None;
                continue;
            }
            command = Some(letter);
        }
        let Some(current) = command else {
            break;
        };
        if walk.steps.is_empty() && !current.eq_ignore_ascii_case(&'m') {
            break;
        }
        if matches!(walk.steps.last(), Some(Step::Close)) && !current.eq_ignore_ascii_case(&'m') {
            walk.steps.push(Step::Move(walk.at));
        }
        if walk.go(current, &mut numbers).is_none() {
            break;
        }
        command = match current {
            'm' => Some('l'),
            'M' => Some('L'),
            other => Some(other),
        };
    }
    walk.steps
}

pub fn points(data: &str, is_closed: bool) -> Vec<Step> {
    let mut numbers = Numbers::new(data);
    let mut steps = Vec::new();
    while let Some(point) = numbers.pair()
        && steps.len() < MOST_STEPS
    {
        steps.push(if steps.is_empty() {
            Step::Move(point)
        } else {
            Step::Line(point)
        });
    }
    if is_closed && !steps.is_empty() {
        steps.push(Step::Close);
    }
    steps
}

pub fn oval(center: Point, across: f32, down: f32) -> Vec<Step> {
    if across <= 0.0 || down <= 0.0 {
        return Vec::new();
    }
    let side = |x: f32| Point {
        x: center.x + x,
        y: center.y,
    };
    let mut walk = Walk {
        at: side(across),
        ..Walk::default()
    };
    walk.steps.push(Step::Move(walk.at));
    let radii = Point { x: across, y: down };
    walk.arc(radii, 0.0, false, true, side(-across));
    walk.arc(radii, 0.0, false, true, side(across));
    walk.steps.push(Step::Close);
    walk.steps
}

pub fn rectangle(at: Point, width: f32, height: f32, radii: (f32, f32)) -> Vec<Step> {
    if width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    let (x, y) = (radii.0.min(width / 2.0), radii.1.min(height / 2.0));
    let (right, bottom) = (at.x + width, at.y + height);
    let dot = |x: f32, y: f32| Point { x, y };
    let corner = Point { x, y };
    let mut walk = Walk::default();
    walk.steps.push(Step::Move(dot(at.x + x, at.y)));
    for (to, end) in [
        (dot(right - x, at.y), dot(right, at.y + y)),
        (dot(right, bottom - y), dot(right - x, bottom)),
        (dot(at.x + x, bottom), dot(at.x, bottom - y)),
        (dot(at.x, at.y + y), dot(at.x + x, at.y)),
    ] {
        walk.line(to);
        if x > 0.0 && y > 0.0 {
            walk.arc(corner, 0.0, false, true, end);
        }
    }
    walk.steps.push(Step::Close);
    walk.steps
}

const SAME: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

pub const fn flat(parts: [f32; 6]) -> Matrix {
    Matrix([
        [parts[0], parts[2], parts[4]],
        [parts[1], parts[3], parts[5]],
        [0.0, 0.0, 1.0],
    ])
}

pub const fn shift(x: f32, y: f32) -> Matrix {
    flat([1.0, 0.0, 0.0, 1.0, x, y])
}

pub const fn stretch(x: f32, y: f32) -> Matrix {
    flat([x, 0.0, 0.0, y, 0.0, 0.0])
}

#[expect(clippy::cast_possible_truncation)]
fn turn(degrees: f32) -> Matrix {
    let radians = f64::from(degrees).to_radians();
    let (sine, cosine) = (math::sine(radians) as f32, math::cosine(radians) as f32);
    flat([cosine, sine, -sine, cosine, 0.0, 0.0])
}

#[expect(clippy::cast_possible_truncation)]
pub fn transform(text: &str) -> Matrix {
    let mut whole = Matrix::SAME;
    for part in text.split(')') {
        let Some((name, inside)) = part.split_once('(') else {
            continue;
        };
        let mut numbers = Numbers::new(inside);
        let found: Vec<f32> = numbers.by_ref().take(6).collect();
        if !numbers.rest.trim_start().is_empty() {
            return Matrix::SAME;
        }
        let slope = |degrees: f32| math::tangent(f64::from(degrees).to_radians()) as f32;
        let name = name.trim_matches(|letter: char| letter.is_ascii_whitespace() || letter == ',');
        let next = match (name, found.as_slice()) {
            ("matrix", found) => flat(found.try_into().unwrap_or(SAME)),
            ("translate", &[x]) => shift(x, 0.0),
            ("translate", &[x, y]) => shift(x, y),
            ("scale", &[both]) => stretch(both, both),
            ("scale", &[x, y]) => stretch(x, y),
            ("rotate", &[degrees]) => turn(degrees),
            ("rotate", &[degrees, x, y]) => shift(x, y).after(&turn(degrees)).after(&shift(-x, -y)),
            ("skewX", &[degrees]) => flat([1.0, 0.0, slope(degrees), 1.0, 0.0, 0.0]),
            ("skewY", &[degrees]) => flat([1.0, slope(degrees), 0.0, 1.0, 0.0, 0.0]),
            _ => return Matrix::SAME,
        };
        whole = whole.after(&next);
    }
    whole
}

pub fn bounds(steps: &[Step]) -> [f32; 4] {
    let mut found = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    let mut hold = |point: Point| {
        found = [
            found[0].min(point.x),
            found[1].min(point.y),
            found[2].max(point.x),
            found[3].max(point.y),
        ];
    };
    let mut at = Point::default();
    for step in steps {
        let (first, second, end) = match *step {
            Step::Move(to) | Step::Line(to) => {
                hold(to);
                at = to;
                continue;
            }
            Step::Close => continue,
            Step::Quad(by, to) => (between(at, by, 2.0 / 3.0), between(to, by, 2.0 / 3.0), to),
            Step::Curve(first, second, to) => (first, second, to),
        };
        for index in 1..=SAMPLES {
            let share = f32::from(index) / f32::from(SAMPLES);
            let middle = between(first, second, share);
            let early = between(between(at, first, share), middle, share);
            let late = between(middle, between(second, end, share), share);
            hold(between(early, late, share));
        }
        at = end;
    }
    if found[0] > found[2] {
        return [0.0; 4];
    }
    [found[0], found[1], found[2] - found[0], found[3] - found[1]]
}

#[cfg(test)]
mod tests {
    use super::{bounds, path, transform};
    use choscormobile_ui::{Point, Step};

    #[test]
    fn packed_path_data_is_read_like_browsers_do() {
        let tight = path("M1.5.5-2-3a1 1 0 01.5.5z");
        let loose = path("M 1.5 .5 L -2 -3 a 1 1 0 0 1 0.5 0.5 Z");
        assert_eq!(tight, loose);
        assert_eq!(tight[1], Step::Line(Point { x: -2.0, y: -3.0 }));
    }

    #[test]
    fn a_broken_path_keeps_what_came_before() {
        assert_eq!(path("M0 0L5 5L oops").len(), 2);
        assert_eq!(path("L5 5"), []);
    }

    #[test]
    fn two_half_circles_fill_their_square() {
        let found = bounds(&path("M0 5a5 5 0 1 0 10 0a5 5 0 1 0-10 0"));
        for (one, two) in found.iter().zip([0.0, 0.0, 10.0, 10.0]) {
            assert!((one - two).abs() < 0.01, "{found:?}");
        }
    }

    #[test]
    fn transforms_apply_from_the_right() {
        let point = transform("translate(10) scale(2, 3)").point(Point { x: 1.0, y: 1.0 });
        assert_eq!(point, Some(Point { x: 12.0, y: 3.0 }));
    }
}
