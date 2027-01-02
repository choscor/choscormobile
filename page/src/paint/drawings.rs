use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_math as math;
use choscormobile_ui::{
    Blend, Finish, Mark, Matrix, Path, Pattern, PixelRect, Point as Dot, Rgba, Shape, Size, Spread,
    Step, Stroke,
};

use super::pen::{Area, Limit, to_f32, whole};
use super::{Painter, Shown, shades};
use crate::css::properties::Style;
use crate::layout::Words;
use crate::svg::steps::{rectangle, shift, stretch};
use crate::svg::{self, Drawing, Figure, Group, Ink, Item, Run};

const WHITE: Rgba = Rgba::from_hex(0xFFFF_FFFF);
const BLACK: Rgba = Rgba::from_hex(0xFF00_0000);

pub fn traced(steps: &[Step], place: impl Fn(Dot) -> Dot) -> Path {
    let mut path = Path::default();
    for step in steps {
        match *step {
            Step::Move(to) => path.move_to(place(to)),
            Step::Line(to) => path.line_to(place(to)),
            Step::Quad(by, to) => path.quad_to(place(by), place(to)),
            Step::Curve(first, second, to) => {
                path.curve_to(place(first), place(second), place(to));
            }
            Step::Close => path.close(),
        }
    }
    path
}

pub fn put(matrix: &Matrix, point: Dot) -> Dot {
    matrix.point(point).unwrap_or_default()
}

#[expect(clippy::cast_possible_truncation)]
pub fn growth(matrix: &Matrix) -> f32 {
    let Matrix([across, down, _]) = *matrix;
    math::square_root(f64::from((across[0] * down[1] - down[0] * across[1]).abs())) as f32
}

pub fn spread_of(spread: &svg::Spread, matrix: &Matrix) -> Option<Spread> {
    let Matrix([across, down, _]) = *matrix;
    Some(match *spread {
        svg::Spread::Line(from, to) => {
            let along = to.minus(from);
            let long = along.x * along.x + along.y * along.y;
            let area = across[0] * down[1] - down[0] * across[1];
            if area.abs() <= f32::MIN_POSITIVE || long <= 0.0 {
                return None;
            }
            let (x, y) = (along.x / long, along.y / long);
            let normal = (
                (down[1] * x - down[0] * y) / area,
                (across[0] * y - across[1] * x) / area,
            );
            let steep = normal.0 * normal.0 + normal.1 * normal.1;
            let from = put(matrix, from);
            Spread::Linear {
                from,
                to: Dot {
                    x: from.x + normal.0 / steep,
                    y: from.y + normal.1 / steep,
                },
            }
        }
        svg::Spread::Round(center, radius) => Spread::Oval {
            center: put(matrix, center),
            radii: Size {
                width: (shades::length(across[0], across[1]) * radius).max(0.01),
                height: (shades::length(down[0], down[1]) * radius).max(0.01),
            },
        },
    })
}

impl Painter<'_> {
    pub fn sketch(mut self, drawing: &Drawing, size: (f32, f32)) -> Vec<Mark> {
        let area = Area {
            at: (0.0, 0.0),
            size,
        };
        let limit = Limit {
            area: self.pen.snap(&area),
            round: None,
        };
        self.drawing(drawing, &area, limit);
        self.pen.marks
    }

    pub(super) fn shown(&mut self, shown: &Shown, area: &Area, limit: Limit) {
        match shown {
            Shown::Picture(picture) => self.pen.picture(picture.clone(), area, limit),
            Shown::Drawing(drawing) => self.drawing(drawing, area, limit),
        }
    }

    pub(super) fn drawing(&mut self, drawing: &Drawing, area: &Area, limit: Limit) {
        let pixels = self.pen.snap(area);
        if pixels.intersect(limit.area).is_empty() {
            return;
        }
        let scale = self.pen.scale;
        let room = [
            to_f32(pixels.left) / scale,
            to_f32(pixels.top) / scale,
            to_f32(pixels.width()) / scale,
            to_f32(pixels.height()) / scale,
        ];
        let inner = drawing.view.map_or_else(
            || shift(room[0], room[1]),
            |view| drawing.fit.place(view, room),
        );
        let whole = stretch(scale, scale).after(&inner);
        self.items(&drawing.items, &whole, limit);
    }

    fn items(&mut self, items: &[Item], whole: &Matrix, limit: Limit) {
        for item in items {
            match item {
                Item::Figure(figure) => self.figure(figure, whole, limit),
                Item::Group(group) => self.group(group, whole, limit),
                Item::Words(place, runs) => self.runs(runs, &whole.after(place), limit),
                Item::Picture(address, place, area, fit) => {
                    let Some(Shown::Picture(picture)) = (self.pictures)(address) else {
                        continue;
                    };
                    let size = picture.size();
                    let own = [0.0, 0.0, size.width, size.height];
                    let place = whole.after(place).after(&fit.place(own, *area));
                    let corner = |x: f32, y: f32| put(&place, Dot { x, y });
                    let (origin, right, bottom, far) = (
                        corner(0.0, 0.0),
                        corner(size.width, 0.0),
                        corner(0.0, size.height),
                        corner(size.width, size.height),
                    );
                    let mut path = Path::default();
                    path.move_to(origin);
                    for corner in [right, far, bottom] {
                        path.line_to(corner);
                    }
                    path.close();
                    let sampler =
                        picture.sampler(origin, right.minus(origin), bottom.minus(origin));
                    let pattern = Some(Pattern::Picture(sampler));
                    let shape = Shape::Path(path);
                    self.pen
                        .add(shape, PixelRect::default(), WHITE, pattern, limit);
                }
            }
        }
    }

    fn group(&mut self, group: &Group, whole: &Matrix, limit: Limit) {
        let start = self.pen.open();
        let inner = Limit {
            round: None,
            ..limit
        };
        self.items(&group.items, whole, inner);
        if let Some(cut) = &group.cut {
            self.pen.cut();
            self.items(cut, whole, inner);
        }
        let finish = Finish {
            blending: group.blending,
            ..shades::plain(group.blur * growth(whole))
        };
        self.pen.close(start, finish, limit, group.opacity);
    }

    fn figure(&mut self, figure: &Figure, whole: &Matrix, limit: Limit) {
        let place = whole.after(&figure.place);
        if let Some((ink, is_even)) = &figure.fill {
            let path = traced(&figure.steps, |point| put(&place, point)).even(*is_even);
            self.inked(path, ink, whole, limit);
        }
        if let Some((ink, stroke)) = &figure.stroke {
            let zoom = growth(&place);
            if zoom <= 0.0 {
                return;
            }
            let path = traced(&figure.steps, |point| Dot {
                x: point.x * zoom,
                y: point.y * zoom,
            });
            let wide = if figure.keeps_width {
                self.pen.scale
            } else {
                zoom
            };
            let stroke = Stroke {
                width: stroke.width * wide,
                dashes: stroke.dashes.iter().map(|dash| dash * wide).collect(),
                phase: stroke.phase * wide,
                ..stroke.clone()
            };
            let is_dashed = stroke.dashes.iter().any(|dash| *dash > 0.0);
            let path = if is_dashed {
                path.dashed(&stroke.dashes, stroke.phase).stroke(&stroke)
            } else {
                path.stroke(&stroke)
            };
            let back = place.after(&stretch(1.0 / zoom, 1.0 / zoom));
            self.inked(path.map(|point| put(&back, point)), ink, whole, limit);
        }
    }

    fn inked(&mut self, path: Path, ink: &Ink, whole: &Matrix, limit: Limit) {
        match ink {
            Ink::Plain(color) => self.pen.path(path, *color, limit),
            Ink::Tiles {
                items,
                place,
                tile,
                opacity,
            } => self.tiles(path, items, &whole.after(place), *tile, *opacity, limit),
            Ink::Blend {
                spread,
                place,
                stops,
            } => {
                let Some(spread) = spread_of(spread, &whole.after(place)) else {
                    return;
                };
                let blend = Blend {
                    spread,
                    stops: stops.clone(),
                };
                let shape = Shape::Path(path);
                let pattern = Some(Pattern::Blend(blend));
                self.pen
                    .add(shape, PixelRect::default(), WHITE, pattern, limit);
            }
        }
    }

    fn tiles(
        &mut self,
        path: Path,
        items: &[Item],
        place: &Matrix,
        tile: [f32; 4],
        opacity: f32,
        limit: Limit,
    ) {
        let bounds = path.bounds().intersect(limit.area);
        let Some(back) = place.inverse().filter(|_| !bounds.is_empty()) else {
            return;
        };
        let corners = [
            (bounds.left, bounds.top),
            (bounds.right, bounds.top),
            (bounds.left, bounds.bottom),
            (bounds.right, bounds.bottom),
        ]
        .map(|(x, y)| {
            let dot = put(
                &back,
                Dot {
                    x: to_f32(x),
                    y: to_f32(y),
                },
            );
            ((dot.x - tile[0]) / tile[2], (dot.y - tile[1]) / tile[3])
        });
        let range = |along: fn(&(f32, f32)) -> f32| {
            let all = corners.iter().map(along);
            let least = all.clone().fold(f32::INFINITY, f32::min);
            let most = all.fold(f32::NEG_INFINITY, f32::max);
            (whole(least - 0.5), whole(most + 0.5))
        };
        let (columns, rows) = (range(|at| at.0), range(|at| at.1));
        let count = (columns.1 - columns.0 + 1).saturating_mul(rows.1 - rows.0 + 1);
        if count > self.tiles {
            return;
        }
        self.tiles -= count;
        let start = self.pen.open();
        let inner = Limit {
            round: None,
            ..limit
        };
        let area = Dot {
            x: tile[0],
            y: tile[1],
        };
        let edge = rectangle(area, tile[2], tile[3], (0.0, 0.0));
        for row in rows.0..=rows.1 {
            for column in columns.0..=columns.1 {
                let (x, y) = (tile[2] * to_f32(column), tile[3] * to_f32(row));
                let moved = place.after(&shift(x, y));
                let start = self.pen.open();
                self.items(items, &moved, inner);
                self.pen.cut();
                let cut = traced(&edge, |point| put(&moved, point));
                self.pen.path(cut, BLACK, inner);
                self.pen.close(start, shades::plain(0.0), inner, 1.0);
            }
        }
        self.pen.cut();
        self.pen.path(path, BLACK, inner);
        self.pen.close(start, shades::plain(0.0), limit, opacity);
    }

    fn lettered(&self, run: &Run, zoom: f32) -> (Words, f32) {
        let mut style = Style::clone(&run.style);
        alloc::rc::Rc::make_mut(&mut style.text).font_size *= zoom;
        let choice = self.fonts.choose(&style);
        let space = style.text.letter_spacing * zoom;
        let letters: Vec<_> = run
            .text
            .chars()
            .map(|letter| {
                let mut letter = self.fonts.letter(&choice, letter);
                letter.advance += space;
                letter
            })
            .collect();
        let wide = letters.iter().map(|letter| letter.advance).sum();
        let text = String::new();
        (
            Words {
                text,
                letters,
                choice,
            },
            wide,
        )
    }

    fn runs(&mut self, runs: &[Run], place: &Matrix, limit: Limit) {
        let scale = self.pen.scale;
        let zoom = growth(place) / scale;
        if zoom <= 0.0 {
            return;
        }
        let found: Vec<(Words, f32)> = runs.iter().map(|run| self.lettered(run, zoom)).collect();
        let mut at = (0.0, 0.0);
        for (index, (run, (words, wide))) in runs.iter().zip(&found).enumerate() {
            let is_start = index == 0 || run.at != (None, None);
            at = (
                run.at.0.unwrap_or(at.0) + run.by.0,
                run.at.1.unwrap_or(at.1) + run.by.1,
            );
            if is_start {
                let rest = runs.iter().zip(&found).skip(index + 1);
                let chunk: f32 = rest
                    .take_while(|(run, _)| run.at == (None, None))
                    .map(|(_, (_, wide))| *wide)
                    .sum();
                at.0 -= (chunk + wide) / zoom * svg::anchor(&run.style);
            }
            let dot = put(place, Dot { x: at.0, y: at.1 });
            let spot = (dot.x / scale, dot.y / scale);
            self.letters(words, spot, run.color, limit);
            at.0 += wide / zoom;
        }
    }
}
