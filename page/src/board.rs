use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use choscormobile_math as math;
use choscormobile_ui::{
    Blend, Blending, Canvas, Cap, Join, Mark, Matrix, Path, Pattern, Picture, PixelRect, Point,
    Rgba, Scene, Shape, Step, Stroke, Typesetter,
};

use crate::css::properties::Style;
use crate::paint::drawings::{growth, put, traced};
use crate::paint::pen::{Limit, Pen, to_f32, whole};
use crate::paint::shades::plain;
use crate::svg::steps::{flat, shift};

const MOST_STEPS: usize = 100_000;
const MOST_SAVED: usize = 512;
const MOST_CLIPS: usize = 64;
const SMALL_TILE: i32 = 64;
const MOST_TILES: i32 = 4096;
const BLACK: Rgba = Rgba::from_hex(0xFF00_0000);
const WHITE: Rgba = Rgba::from_hex(0xFFFF_FFFF);
const QUARTER: f32 = core::f32::consts::FRAC_PI_2;
const TURN: f32 = core::f32::consts::TAU;

#[derive(Clone, Debug)]
pub enum Mix {
    Join(Blending),
    Inside,
    Outside,
    KeepInside,
    KeepAtop,
    Copy,
    Clear,
    Xor,
}

#[derive(Clone, Debug)]
pub struct Tiles {
    pub picture: Picture,
    pub place: Matrix,
    pub repeats: (bool, bool),
}

#[derive(Clone, Debug)]
pub enum Ink {
    Plain(Rgba),
    Pattern(Pattern),
    Tiles(Tiles),
}

impl Ink {
    fn moved(&self, by: Point) -> Self {
        let place = |point: Point| point.plus(by);
        match self {
            Self::Plain(color) => Self::Plain(*color),
            Self::Pattern(Pattern::Picture(sampler)) => {
                Self::Pattern(Pattern::Picture(sampler.map(place, 1.0)))
            }
            Self::Pattern(Pattern::Blend(blend)) => Self::Pattern(Pattern::Blend(Blend {
                spread: blend.spread.map(place, 1.0, 0.0),
                stops: blend.stops.clone(),
            })),
            Self::Tiles(tiles) => Self::Tiles(Tiles {
                place: shift(by.x, by.y).after(&tiles.place),
                ..tiles.clone()
            }),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub steps: Vec<Step>,
    start: Point,
    at: Point,
}

#[derive(Clone, Debug)]
pub struct State<P> {
    pub matrix: Matrix,
    pub paints: [P; 2],
    pub stroke: Stroke,
    pub alpha: f32,
    pub mix: (&'static str, Mix),
    pub shade: Rgba,
    pub blur: f32,
    pub offset: Point,
    pub is_smooth: bool,
    pub font: (Rc<str>, Rc<Style>),
    pub words: [String; 9],
    limit: PixelRect,
    clips: Vec<Path>,
}

pub struct Board<P> {
    pub size: (i32, i32),
    pub state: State<P>,
    pub saved: Vec<State<P>>,
    pub track: Track,
    pub is_open: bool,
    pub is_changed: bool,
    canvas: Canvas,
}

const MIXES: &[(&str, Mix)] = &[
    ("source-over", Mix::Join(Blending::Normal)),
    ("source-atop", Mix::Join(Blending::Atop)),
    ("destination-over", Mix::Join(Blending::Under)),
    ("destination-out", Mix::Join(Blending::Erase)),
    ("lighter", Mix::Join(Blending::Lighter)),
    ("source-in", Mix::Inside),
    ("source-out", Mix::Outside),
    ("destination-in", Mix::KeepInside),
    ("destination-atop", Mix::KeepAtop),
    ("copy", Mix::Copy),
    ("clear", Mix::Clear),
    ("xor", Mix::Xor),
    ("multiply", Mix::Join(Blending::Multiply)),
    ("screen", Mix::Join(Blending::Screen)),
    ("overlay", Mix::Join(Blending::Overlay)),
    ("darken", Mix::Join(Blending::Darken)),
    ("lighten", Mix::Join(Blending::Lighten)),
    ("color-dodge", Mix::Join(Blending::Dodge)),
    ("color-burn", Mix::Join(Blending::Burn)),
    ("hard-light", Mix::Join(Blending::HardLight)),
    ("soft-light", Mix::Join(Blending::SoftLight)),
    ("difference", Mix::Join(Blending::Difference)),
    ("exclusion", Mix::Join(Blending::Exclusion)),
    ("hue", Mix::Join(Blending::Hue)),
    ("saturation", Mix::Join(Blending::Saturation)),
    ("color", Mix::Join(Blending::Color)),
    ("luminosity", Mix::Join(Blending::Luminosity)),
];

pub fn mix_named(name: &str) -> Option<(&'static str, Mix)> {
    MIXES.iter().find(|(known, _)| *known == name).cloned()
}

#[expect(clippy::cast_possible_truncation)]
fn turned(radians: f32) -> Point {
    let radians = f64::from(radians);
    Point {
        x: math::cosine(radians) as f32,
        y: math::sine(radians) as f32,
    }
}

#[expect(clippy::cast_possible_truncation)]
fn length(away: Point) -> f32 {
    math::hypotenuse(f64::from(away.x), f64::from(away.y)) as f32
}

pub fn rotation(radians: f32) -> Matrix {
    let Point { x, y } = turned(radians);
    flat([x, y, -y, x, 0.0, 0.0])
}

impl Track {
    fn add(&mut self, step: Step) {
        if self.steps.len() < MOST_STEPS {
            self.steps.push(step);
        }
    }

    pub fn move_to(&mut self, matrix: &Matrix, to: Point) {
        let to = put(matrix, to);
        self.add(Step::Move(to));
        (self.start, self.at) = (to, to);
    }

    pub fn line_to(&mut self, matrix: &Matrix, to: Point) {
        if self.steps.is_empty() {
            self.move_to(matrix, to);
            return;
        }
        self.open(matrix, to);
        self.at = put(matrix, to);
        self.add(Step::Line(self.at));
    }

    fn open(&mut self, matrix: &Matrix, at: Point) {
        if self.steps.is_empty() {
            self.move_to(matrix, at);
        } else if matches!(self.steps.last(), Some(Step::Close)) {
            self.add(Step::Move(self.start));
        }
    }

    pub fn quad_to(&mut self, matrix: &Matrix, by: Point, to: Point) {
        self.open(matrix, by);
        self.at = put(matrix, to);
        self.add(Step::Quad(put(matrix, by), self.at));
    }

    pub fn curve_to(&mut self, matrix: &Matrix, one: Point, two: Point, to: Point) {
        self.open(matrix, one);
        self.at = put(matrix, to);
        let (one, two) = (put(matrix, one), put(matrix, two));
        self.add(Step::Curve(one, two, self.at));
    }

    pub fn close(&mut self) {
        if !self.steps.is_empty() && !matches!(self.steps.last(), Some(Step::Close)) {
            self.add(Step::Close);
            self.at = self.start;
        }
    }

    pub fn oval(
        &mut self,
        matrix: &Matrix,
        center: Point,
        radii: (f32, f32),
        turn: f32,
        (from, to): (f32, f32),
        is_back: bool,
    ) {
        let wound = |sweep: f32| {
            #[expect(clippy::cast_possible_truncation)]
            let turns = math::floor(f64::from(sweep / TURN)) as f32;
            sweep - turns * TURN
        };
        let (ahead, sign) = if is_back {
            (from - to, -1.0)
        } else {
            (to - from, 1.0)
        };
        let sweep = if ahead >= TURN {
            TURN
        } else if ahead < 0.0 {
            TURN - wound(-ahead)
        } else {
            ahead
        } * sign;
        let place = shift(center.x, center.y)
            .after(&rotation(turn))
            .after(&flat([radii.0, 0.0, 0.0, radii.1, 0.0, 0.0]));
        let matrix = matrix.after(&place);
        self.line_to(&matrix, turned(from));
        let count = whole(sweep.abs() / QUARTER + 0.499).max(1);
        let part = sweep / to_f32(count);
        #[expect(clippy::cast_possible_truncation)]
        let reach = (math::tangent(f64::from(part / 4.0)) * 4.0 / 3.0) as f32;
        if sweep == 0.0 {
            return;
        }
        for index in 0..count {
            let start = turned(from + part * to_f32(index));
            let end = turned(from + part * to_f32(index + 1));
            let one = Point {
                x: start.x - start.y * reach,
                y: start.y + start.x * reach,
            };
            let two = Point {
                x: end.x + end.y * reach,
                y: end.y - end.x * reach,
            };
            self.curve_to(&matrix, one, two, end);
        }
    }

    pub fn round_to(&mut self, matrix: &Matrix, by: Point, to: Point, radius: f32) {
        let Some(from) = matrix.inverse().map(|back| put(&back, self.at)) else {
            return;
        };
        if self.steps.is_empty() {
            self.move_to(matrix, by);
            return;
        }
        let (before, after) = (from.minus(by), to.minus(by));
        let (near, far) = (length(before), length(after));
        let cross = before.x * after.y - before.y * after.x;
        if near <= 0.0 || far <= 0.0 || radius <= 0.0 || cross.abs() <= near * far * 1e-6 {
            self.line_to(matrix, by);
            return;
        }
        let dot = (before.x * after.x + before.y * after.y) / (near * far);
        let reach = radius * (1.0 + dot) * near * far / cross.abs();
        let along = |side: Point, whole: f32, by_much: f32| Point {
            x: by.x + side.x / whole * by_much,
            y: by.y + side.y / whole * by_much,
        };
        let (first, last) = (along(before, near, reach), along(after, far, reach));
        let side = if cross > 0.0 { radius } else { -radius };
        let center = Point {
            x: first.x - before.y / near * side,
            y: first.y + before.x / near * side,
        };
        let angle = |point: Point| {
            let away = point.minus(center);
            #[expect(clippy::cast_possible_truncation)]
            let angle = math::arc_tangent_of(f64::from(away.y), f64::from(away.x)) as f32;
            angle
        };
        let span = (angle(first), angle(last));
        self.oval(matrix, center, (radius, radius), 0.0, span, cross > 0.0);
    }

    pub fn extend(&mut self, matrix: &Matrix, steps: &[Step]) {
        for step in steps {
            match *step {
                Step::Move(to) => self.move_to(matrix, to),
                Step::Line(to) => self.line_to(matrix, to),
                Step::Quad(by, to) => self.quad_to(matrix, by, to),
                Step::Curve(one, two, to) => self.curve_to(matrix, one, two, to),
                Step::Close => self.close(),
            }
        }
    }
}

fn stroked(steps: &[Step], matrix: &Matrix, stroke: &Stroke) -> Path {
    let zoom = growth(matrix);
    let Some(back) = matrix.inverse().filter(|_| zoom > 0.0) else {
        return Path::default();
    };
    let path = traced(steps, |point| {
        let point = put(&back, point);
        Point {
            x: point.x * zoom,
            y: point.y * zoom,
        }
    });
    outlined(&path, matrix, stroke)
}

fn outlined(path: &Path, matrix: &Matrix, stroke: &Stroke) -> Path {
    let zoom = growth(matrix);
    let path = path.clone().lines();
    let wide = Stroke {
        width: stroke.width * zoom,
        dashes: stroke.dashes.iter().map(|dash| dash * zoom).collect(),
        phase: stroke.phase * zoom,
        ..stroke.clone()
    };
    let path = if wide.dashes.iter().any(|dash| *dash > 0.0) {
        path.dashed(&wide.dashes, wide.phase).stroke(&wide)
    } else {
        path.stroke(&wide)
    };
    path.map(|point| {
        let point = Point {
            x: point.x / zoom,
            y: point.y / zoom,
        };
        put(matrix, point)
    })
}

fn box_path(matrix: &Matrix, at: Point, size: (f32, f32)) -> Path {
    let corner = |x: f32, y: f32| {
        put(
            matrix,
            Point {
                x: at.x + x,
                y: at.y + y,
            },
        )
    };
    let mut path = Path::default();
    path.move_to(corner(0.0, 0.0));
    path.line_to(corner(size.0, 0.0));
    path.line_to(corner(size.0, size.1));
    path.line_to(corner(0.0, size.1));
    path.close();
    path
}

pub fn holds(steps: &[Step], is_even: bool, at: Point) -> bool {
    has(&traced(steps, |point| point).even(is_even), at)
}

fn has(path: &Path, at: Point) -> bool {
    let zoomed = path.map(|point| Point {
        x: (point.x - at.x) * 16.0 + 0.5,
        y: (point.y - at.y) * 16.0 + 0.5,
    });
    let pixel = PixelRect {
        left: 0,
        top: 0,
        right: 1,
        bottom: 1,
    };
    let mask = zoomed.rasterize_within(pixel);
    mask.coverage.first().is_some_and(|share| *share > 0)
}

fn pixel_box(steps: &[Step]) -> Option<PixelRect> {
    let mut places = Vec::new();
    for step in steps.iter().take(8) {
        match *step {
            Step::Move(to) if places.contains(&to) => {}
            Step::Move(to) | Step::Line(to) => places.push(to),
            Step::Quad(..) | Step::Curve(..) => return None,
            Step::Close => {}
        }
    }
    let first = *places.first()?;
    let is_whole = |value: f32| value == to_f32(whole(value));
    let fits = steps.len() <= 8
        && (4..=5).contains(&places.len())
        && places.get(4).is_none_or(|last| *last == first)
        && places
            .iter()
            .all(|place| is_whole(place.x) && is_whole(place.y));
    let (second, third, fourth) = (places.get(1)?, places.get(2)?, places.get(3)?);
    let is_across =
        first.y == second.y && second.x == third.x && third.y == fourth.y && fourth.x == first.x;
    let is_down =
        first.x == second.x && second.y == third.y && third.x == fourth.x && fourth.y == first.y;
    (fits && (is_across || is_down)).then(|| PixelRect {
        left: whole(first.x.min(third.x)),
        top: whole(first.y.min(third.y)),
        right: whole(first.x.max(third.x)),
        bottom: whole(first.y.max(third.y)),
    })
}

const fn is_upright(matrix: &Matrix) -> bool {
    matrix.0[0][1] == 0.0 && matrix.0[1][0] == 0.0
}

impl<P: Clone> State<P> {
    fn new(size: PixelRect, paint: P, font: (Rc<str>, Rc<Style>)) -> Self {
        let words = [
            "start",
            "alphabetic",
            "inherit",
            "0px",
            "0px",
            "auto",
            "normal",
            "low",
            "none",
        ];
        Self {
            matrix: Matrix::SAME,
            paints: [paint.clone(), paint],
            stroke: Stroke {
                width: 1.0,
                cap: Cap::Butt,
                join: Join::Miter,
                miter: 10.0,
                dashes: Vec::new(),
                phase: 0.0,
            },
            alpha: 1.0,
            mix: ("source-over", Mix::Join(Blending::Normal)),
            shade: Rgba::CLEAR,
            blur: 0.0,
            offset: Point::default(),
            is_smooth: true,
            font,
            words: words.map(String::from),
            limit: size,
            clips: Vec::new(),
        }
    }
}

impl<P: Clone> Board<P> {
    pub fn new(size: (i32, i32), paint: P, font: (Rc<str>, Rc<Style>)) -> Self {
        let area = PixelRect {
            left: 0,
            top: 0,
            right: size.0,
            bottom: size.1,
        };
        let count = usize::try_from(i64::from(size.0) * i64::from(size.1)).unwrap_or(0);
        Self {
            size,
            state: State::new(area, paint, font),
            saved: Vec::new(),
            track: Track::default(),
            is_open: true,
            is_changed: true,
            canvas: Canvas::holding(area, vec![0; count]),
        }
    }

    pub fn bytes(&self) -> usize {
        self.canvas.pixels().len() * 8
    }

    pub fn save(&mut self) {
        if self.saved.len() < MOST_SAVED {
            self.saved.push(self.state.clone());
        }
    }

    pub fn restore(&mut self) {
        if let Some(state) = self.saved.pop() {
            self.state = state;
        }
    }

    pub fn picture(&self) -> Picture {
        let straight = self.canvas.pixels().iter().map(|pixel| {
            let [red, green, blue, alpha] = straight(*pixel);
            u32::from_be_bytes([alpha, red, green, blue])
        });
        let straight = Canvas::holding(self.canvas.bounds(), straight.collect());
        Picture::live(&straight)
    }

    pub fn read(&self, area: PixelRect) -> Vec<u8> {
        let mut out = Vec::new();
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                let is_inside = x >= 0 && y >= 0 && x < self.size.0 && y < self.size.1;
                let pixel = if is_inside {
                    self.canvas.pixel(x, y)
                } else {
                    0
                };
                out.extend(straight(pixel));
            }
        }
        out
    }

    pub fn write(&mut self, data: &[u8], wide: i32, at: (i32, i32), part: PixelRect) {
        let area = part.translate(at.0, at.1).intersect(self.canvas.bounds());
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                let place = i64::from(y - at.1) * i64::from(wide) + i64::from(x - at.0);
                let place = usize::try_from(place * 4).unwrap_or(usize::MAX);
                let Some([red, green, blue, alpha]) =
                    data.get(place..).and_then(<[u8]>::first_chunk)
                else {
                    return;
                };
                let part = |part: &u8| scaled(*part, *alpha);
                let pixel = [*alpha, part(red), part(green), part(blue)];
                if let Some(held) = self.canvas.pixel_mut(x, y) {
                    *held = u32::from_be_bytes(pixel);
                }
            }
        }
        self.is_changed = true;
    }

    pub fn clear(&mut self, setter: &mut Typesetter, at: Point, size: (f32, f32)) {
        let path = box_path(&self.state.matrix, at, size);
        let bounds = self.canvas.bounds();
        let is_whole = is_upright(&self.state.matrix)
            && path.bounds().intersect(bounds) == bounds
            && self.state.limit == bounds
            && self.state.clips.is_empty();
        if is_whole && [at.x, at.y].iter().all(|side| *side <= 0.0) {
            self.canvas.pixels_mut().fill(0);
            self.is_changed = true;
            return;
        }
        let mix = core::mem::replace(&mut self.state.mix, ("", Mix::Join(Blending::Erase)));
        let (shade, alpha) = (self.state.shade, self.state.alpha);
        (self.state.shade, self.state.alpha) = (Rgba::CLEAR, 1.0);
        self.cover(setter, path, &Ink::Plain(BLACK));
        (self.state.shade, self.state.alpha) = (shade, alpha);
        self.state.mix = mix;
    }

    pub fn fill(&mut self, setter: &mut Typesetter, steps: &[Step], is_even: bool, ink: &Ink) {
        let path = traced(steps, |point| point).even(is_even);
        self.cover(setter, path, ink);
    }

    pub fn stroke(&mut self, setter: &mut Typesetter, steps: &[Step], ink: &Ink) {
        let path = stroked(steps, &self.state.matrix, &self.state.stroke);
        self.cover(setter, path, ink);
    }

    pub fn stroke_path(&mut self, setter: &mut Typesetter, path: &Path, ink: &Ink) {
        let matrix = self.state.matrix;
        let zoom = growth(&matrix);
        if zoom <= 0.0 {
            return;
        }
        let larger = path.map(|point| Point {
            x: point.x * zoom,
            y: point.y * zoom,
        });
        let path = outlined(&larger, &matrix, &self.state.stroke);
        self.cover(setter, path, ink);
    }

    pub fn clip(&mut self, steps: &[Step], is_even: bool) {
        let path = traced(steps, |point| point).even(is_even);
        if let Some(area) = pixel_box(steps) {
            self.state.limit = self.state.limit.intersect(area);
            return;
        }
        self.state.limit = self.state.limit.intersect(path.bounds());
        if self.state.clips.len() < MOST_CLIPS {
            self.state.clips.push(path);
        }
    }

    pub fn holds_line(&self, steps: &[Step], at: Point) -> bool {
        has(&stroked(steps, &self.state.matrix, &self.state.stroke), at)
    }

    pub fn image(
        &mut self,
        setter: &mut Typesetter,
        picture: &Picture,
        from: [f32; 4],
        to: [f32; 4],
    ) {
        let size = picture.size();
        if from[2] == 0.0 || from[3] == 0.0 || size.width <= 0.0 || size.height <= 0.0 {
            return;
        }
        let ordered = |[x, y, wide, high]: [f32; 4]| {
            let (right, bottom) = (x + wide, y + high);
            [x.min(right), y.min(bottom), wide.abs(), high.abs()]
        };
        let (from, to) = (ordered(from), ordered(to));
        let (x, y) = (to[2] / from[2], to[3] / from[3]);
        let place = self.state.matrix.after(&flat([
            x,
            0.0,
            0.0,
            y,
            to[0] - from[0] * x,
            to[1] - from[1] * y,
        ]));
        let left = from[0].max(0.0);
        let top = from[1].max(0.0);
        let right = (from[0] + from[2]).min(size.width);
        let bottom = (from[1] + from[3]).min(size.height);
        let path = box_path(
            &place,
            Point { x: left, y: top },
            (right - left, bottom - top),
        );
        let ink = Ink::Pattern(sampled(picture, &place));
        self.cover(setter, path, &ink);
    }

    fn paint(&self, pen: &mut Pen, path: Path, ink: &Ink, limit: Limit) {
        let alpha = self.state.alpha;
        match ink {
            Ink::Plain(color) => {
                pen.path(path, crate::paint::pen::faded(*color, alpha), limit);
            }
            Ink::Pattern(pattern) => pen.add(
                Shape::Path(path),
                PixelRect::default(),
                crate::paint::pen::faded(WHITE, alpha),
                Some(pattern.clone()),
                limit,
            ),
            Ink::Tiles(tiles) => {
                let area = path.bounds().intersect(limit.area);
                let start = pen.open();
                let size = tiles.picture.size();
                let size = (size.width, size.height);
                let Some(back) = tiles.place.inverse() else {
                    pen.marks.truncate(start);
                    return;
                };
                let corners = [
                    (area.left, area.top),
                    (area.right, area.top),
                    (area.left, area.bottom),
                    (area.right, area.bottom),
                ]
                .map(|(x, y)| {
                    let at = put(
                        &back,
                        Point {
                            x: to_f32(x),
                            y: to_f32(y),
                        },
                    );
                    (at.x / size.0, at.y / size.1)
                });
                let range = |part: fn(&(f32, f32)) -> f32, repeats: bool| {
                    if !repeats {
                        return 0..1;
                    }
                    let all = corners.iter().map(part);
                    let least = all.clone().fold(f32::INFINITY, f32::min);
                    let most = all.fold(f32::NEG_INFINITY, f32::max);
                    whole(least - 0.5)..whole(most + 0.5) + 1
                };
                let across = range(|at| at.0, tiles.repeats.0);
                let down = range(|at| at.1, tiles.repeats.1);
                let inner = Limit { area, round: None };
                for (row, column) in down
                    .flat_map(|row| across.clone().map(move |column| (row, column)))
                    .take(usize::try_from(MOST_TILES).unwrap_or(0))
                {
                    let by = shift(size.0 * to_f32(column), size.1 * to_f32(row));
                    let place = tiles.place.after(&by);
                    let tile = box_path(&place, Point::default(), size);
                    let pattern = Some(sampled(&tiles.picture, &place));
                    pen.add(
                        Shape::Path(tile),
                        PixelRect::default(),
                        WHITE,
                        pattern,
                        inner,
                    );
                }
                pen.cut();
                pen.path(path, BLACK, inner);
                pen.close(start, plain(0.0), limit, alpha);
            }
        }
    }

    pub fn cover(&mut self, setter: &mut Typesetter, path: Path, ink: &Ink) {
        let State {
            shade,
            blur,
            offset,
            ..
        } = self.state;
        if shade.alpha > 0 && (blur > 0.0 || offset != Point::default()) {
            self.settle(setter, |board, pen, limit| {
                board.shaded(pen, &path, ink, limit);
            });
        }
        self.settle(setter, |board, pen, limit| {
            board.paint(pen, path, ink, limit);
        });
    }

    fn settle(&mut self, setter: &mut Typesetter, paint: impl FnOnce(&Self, &mut Pen, Limit)) {
        let limit = Limit {
            area: self.state.limit,
            round: None,
        };
        let mut pen = Pen::new(1.0);
        let Mix::Join(blending) = self.state.mix.1 else {
            paint(self, &mut pen, limit);
            self.mix(setter, pen.marks);
            return;
        };
        let clips = self.state.clips.len();
        let is_layered = clips > 0 || blending != Blending::Normal;
        let starts: Vec<usize> = (0..clips.max(usize::from(is_layered)))
            .map(|_| pen.open())
            .collect();
        paint(self, &mut pen, limit);
        for (place, start) in starts.iter().enumerate().rev() {
            if let Some(clip) = self.state.clips.get(place) {
                pen.cut();
                pen.path(clip.clone(), BLACK, limit);
            }
            let mut finish = plain(0.0);
            if place == 0 {
                finish.blending = blending;
            }
            pen.close(*start, finish, limit, 1.0);
        }
        self.lay(setter, pen.marks);
    }

    fn shaded(&self, pen: &mut Pen, path: &Path, ink: &Ink, limit: Limit) {
        let State {
            shade,
            blur,
            offset,
            alpha,
            ..
        } = self.state;
        let wide = Limit {
            area: limit.area.shrink(-whole(blur * 1.5) - 1),
            round: None,
        };
        let Ink::Plain(color) = ink else {
            let start = pen.open();
            let path = path.map(|point| point.plus(offset));
            self.paint(pen, path, &ink.moved(offset), wide);
            let mut finish = plain(blur / 2.0);
            finish.effects.brightness = 1.0;
            finish.effects.multiply = Rgba {
                alpha: u8::MAX,
                ..shade
            };
            pen.close(start, finish, limit, f32::from(shade.alpha) / 255.0);
            return;
        };
        let path = path.map(|point| point.plus(offset));
        let share = f32::from(color.alpha) / 255.0;
        let color = crate::paint::pen::faded(shade, alpha * share);
        if blur <= 0.0 {
            pen.path(path, color, limit);
            return;
        }
        let start = pen.open();
        pen.path(path, color, wide);
        pen.close(start, plain(blur / 2.0), limit, 1.0);
    }

    fn lay(&mut self, setter: &mut Typesetter, marks: Vec<Mark>) {
        let scene = Scene {
            marks,
            ..Scene::default()
        };
        let bounds = self.canvas.bounds();
        self.canvas.paint(&scene, setter, 1.0, bounds);
        self.is_changed = true;
    }

    fn mix(&mut self, setter: &mut Typesetter, marks: Vec<Mark>) {
        let area = self.canvas.bounds();
        let blank = || Canvas::holding(area, vec![0; self.canvas.pixels().len()]);
        let scene = |marks| Scene {
            marks,
            ..Scene::default()
        };
        let mut over = blank();
        over.paint(&scene(marks), setter, 1.0, area);
        let mut kept = Vec::new();
        for clip in &self.state.clips {
            let mut mask = blank();
            let mut pen = Pen::new(1.0);
            let limit = Limit { area, round: None };
            pen.path(clip.clone(), BLACK, limit);
            mask.paint(&scene(pen.marks), setter, 1.0, area);
            kept.push(mask);
        }
        let limit = self.state.limit;
        for y in limit.top..limit.bottom {
            for x in limit.left..limit.right {
                let share = kept.iter().fold(255, |share, mask| {
                    scaled(share, mask.pixel(x, y).to_be_bytes()[0])
                });
                let over = over.pixel(x, y).to_be_bytes();
                if let Some(pixel) = self.canvas.pixel_mut(x, y) {
                    let under = pixel.to_be_bytes();
                    let (top, below) = self.state.mix.1.shares(over[0], under[0]);
                    let mut out = [0; 4];
                    for (place, out) in out.iter_mut().enumerate() {
                        let mixed =
                            scaled(over[place], top).saturating_add(scaled(under[place], below));
                        *out =
                            scaled(mixed, share).saturating_add(scaled(under[place], 255 - share));
                    }
                    *pixel = u32::from_be_bytes(out);
                }
            }
        }
        self.is_changed = true;
    }
}

impl Mix {
    const fn shares(&self, over: u8, under: u8) -> (u8, u8) {
        match self {
            Self::Inside => (under, 0),
            Self::Outside => (255 - under, 0),
            Self::KeepInside => (0, over),
            Self::KeepAtop => (255 - under, over),
            Self::Copy => (255, 0),
            Self::Clear => (0, 0),
            Self::Xor => (255 - under, 255 - over),
            Self::Join(_) => (255, 255 - over),
        }
    }
}

pub fn sampled(picture: &Picture, place: &Matrix) -> Pattern {
    let size = picture.size();
    let origin = put(place, Point::default());
    let corner = |x: f32, y: f32| put(place, Point { x, y }).minus(origin);
    let (across, down) = (corner(size.width, 0.0), corner(0.0, size.height));
    let origin = if is_upright(place) {
        let near = |value: f32| {
            let close = to_f32(whole(value));
            if (value - close).abs() < 0.001 {
                close
            } else {
                value
            }
        };
        Point {
            x: near(origin.x),
            y: near(origin.y),
        }
    } else {
        origin
    };
    Pattern::Picture(picture.clone().sampler(origin, across, down))
}

fn scaled(part: u8, share: u8) -> u8 {
    let whole = (u32::from(part) * u32::from(share) + 127) / 255;
    u8::try_from(whole).unwrap_or(u8::MAX)
}

fn straight(pixel: u32) -> [u8; 4] {
    let [alpha, red, green, blue] = pixel.to_be_bytes();
    let part = |part: u8| {
        let alpha = u32::from(alpha.max(1));
        let whole = (u32::from(part) * 255 + alpha / 2) / alpha;
        u8::try_from(whole).unwrap_or(u8::MAX)
    };
    [part(red), part(green), part(blue), alpha]
}

pub fn repeated(setter: &mut Typesetter, picture: &Picture, (x, y): (bool, bool)) -> Picture {
    let size = picture.size();
    let (wide, high) = (whole(size.width), whole(size.height));
    let times = |side: i32, repeats: bool| {
        if repeats && side > 0 {
            (SMALL_TILE / side).max(1)
        } else {
            1
        }
    };
    let (across, down) = (times(wide, x), times(high, y));
    if across * down <= 1 {
        return picture.clone();
    }
    let font = (Rc::from(""), Rc::new(Style::initial()));
    let mut board = Board::new((wide * across, high * down), (), font);
    let from = [0.0, 0.0, size.width, size.height];
    for (row, column) in (0..down).flat_map(|row| (0..across).map(move |column| (row, column))) {
        let to = [
            to_f32(wide * column),
            to_f32(high * row),
            size.width,
            size.height,
        ];
        board.image(setter, picture, from, to);
    }
    board.picture()
}

pub fn drawn(setter: &mut Typesetter, marks: Vec<Mark>, size: (f32, f32)) -> Picture {
    let (wide, high) = (whole(size.0).max(1), whole(size.1).max(1));
    let font = (Rc::from(""), Rc::new(Style::initial()));
    let mut board = Board::new((wide, high), (), font);
    board.lay(setter, marks);
    board.picture()
}

pub fn png(size: (i32, i32), pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::from(*b"\x89PNG\r\n\x1A\n");
    let mut head = Vec::new();
    for side in [size.0, size.1] {
        head.extend(u32::try_from(side).unwrap_or(0).to_be_bytes());
    }
    head.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, *b"IHDR", &head);
    let wide = usize::try_from(size.0).unwrap_or(0) * 4;
    let mut rows = Vec::with_capacity(pixels.len() + pixels.len() / wide.max(1));
    for row in pixels.chunks(wide.max(1)) {
        rows.push(0);
        rows.extend(row);
    }
    chunk(&mut out, *b"IDAT", &packed(&rows));
    chunk(&mut out, *b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, name: [u8; 4], data: &[u8]) {
    out.extend(u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
    let start = out.len();
    out.extend(name);
    out.extend(data);
    let mut check = u32::MAX;
    for byte in &out[start..] {
        check ^= u32::from(*byte);
        for _ in 0..8 {
            check = (check >> 1) ^ ((check & 1) * 0xEDB8_8320);
        }
    }
    out.extend((!check).to_be_bytes());
}

fn packed(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut parts = data.chunks(0xFFFF).peekable();
    while let Some(part) = parts.next() {
        out.push(u8::from(parts.peek().is_none()));
        let size = u16::try_from(part.len()).unwrap_or(u16::MAX);
        out.extend(size.to_le_bytes());
        out.extend((!size).to_le_bytes());
        out.extend(part);
    }
    let (mut low, mut high) = (1_u32, 0_u32);
    for byte in data {
        low = (low + u32::from(*byte)) % 65_521;
        high = (high + low) % 65_521;
    }
    out.extend((high << 16 | low).to_be_bytes());
    out
}
