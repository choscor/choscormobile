use alloc::vec::Vec;

use choscormobile_math as math;
use choscormobile_ui::{Blending, Effects, Finish, Matrix, Path, Point as Dot, Rgba, Shape};

use super::pen::{Area, Corners, Limit};
use super::{Painter, View, borders, drawings};
use crate::css::kinds::{Blend, ClipPath, FillRule, Filter, Reach, Shadow, Transform};
use crate::css::properties::Style;
use crate::css::values::Length;
use crate::layout::{Point, Words};
use crate::svg::steps;

#[expect(clippy::cast_possible_truncation)]
fn turned(degrees: f32) -> (f32, f32) {
    let radians = f64::from(degrees).to_radians();
    (math::sine(radians) as f32, math::cosine(radians) as f32)
}

#[expect(clippy::cast_possible_truncation)]
fn slope(degrees: f32) -> f32 {
    math::tangent(f64::from(degrees).to_radians()) as f32
}

const fn flat(across: Point, down: Point, by: Point) -> Matrix {
    Matrix([
        [across.0, down.0, by.0],
        [across.1, down.1, by.1],
        [0.0, 0.0, 1.0],
    ])
}

fn step(transform: &Transform<Length>, (width, height): (f32, f32)) -> Matrix {
    match transform {
        Transform::Move(x, y) => flat((1.0, 0.0), (0.0, 1.0), (x.at(width), y.at(height))),
        Transform::Scale(x, y) => flat((*x, 0.0), (0.0, *y), (0.0, 0.0)),
        Transform::Turn(degrees) => {
            let (sine, cosine) = turned(*degrees);
            flat((cosine, sine), (-sine, cosine), (0.0, 0.0))
        }
        Transform::Skew(x, y) => flat((1.0, slope(*y)), (slope(*x), 1.0), (0.0, 0.0)),
        Transform::Matrix(parts) => flat(
            (parts[0], parts[1]),
            (parts[2], parts[3]),
            (parts[4], parts[5]),
        ),
    }
}

pub fn forward(style: &Style, area: &Area) -> Matrix {
    let effects = &style.effects;
    let origin = (
        area.at.0 + effects.transform_origin.0.at(area.size.0),
        area.at.1 + effects.transform_origin.1.at(area.size.1),
    );
    let mut whole = flat((1.0, 0.0), (0.0, 1.0), (origin.0, origin.1));
    if let Some((x, y)) = &effects.translate {
        whole = whole.after(&step(&Transform::Move(x.clone(), y.clone()), area.size));
    }
    if effects.rotate != 0.0 {
        whole = whole.after(&step(&Transform::Turn(effects.rotate), area.size));
    }
    if let Some((x, y)) = effects.scale {
        whole = whole.after(&step(&Transform::Scale(x, y), area.size));
    }
    for transform in effects.transform.iter() {
        whole = whole.after(&step(transform, area.size));
    }
    whole.after(&flat((1.0, 0.0), (0.0, 1.0), (-origin.0, -origin.1)))
}

pub fn own_matrix(style: &Style, size: (f32, f32)) -> Matrix {
    let whole = flat((1.0, 0.0), (0.0, 1.0), (0.0, 0.0));
    let steps = style.effects.transform.iter();
    steps.fold(whole, |whole, transform| {
        whole.after(&step(transform, size))
    })
}

pub fn transforms(style: &Style) -> bool {
    let effects = &style.effects;
    !effects.transform.is_empty()
        || effects.translate.is_some()
        || effects.scale.is_some()
        || effects.rotate != 0.0
}

pub fn within(style: &Style, room: (f32, f32)) -> Matrix {
    let origin = &style.effects.transform_origin;
    let middle = (room.0 / 2.0, room.1 / 2.0);
    let is_plain = (origin.0.at(room.0), origin.1.at(room.1)) == middle;
    let at = if is_plain {
        (-middle.0, -middle.1)
    } else {
        (0.0, 0.0)
    };
    forward(style, &Area { at, size: room })
}

pub fn matrix(style: &Style, area: &Area, scale: f32) -> Option<Matrix> {
    let whole = forward(style, area);
    let pixels = flat((scale, 0.0), (0.0, scale), (0.0, 0.0))
        .after(&whole)
        .after(&flat((1.0 / scale, 0.0), (0.0, 1.0 / scale), (0.0, 0.0)));
    pixels.inverse()
}

pub fn slide(back: &Matrix, scale: f32) -> Option<(f32, f32)> {
    let [[across, skew, x], [lean, down, y], rest] = back.0;
    let is_slide = across == 1.0 && down == 1.0 && skew == 0.0 && lean == 0.0;
    (is_slide && rest == [0.0, 0.0, 1.0]).then(|| (-x / scale, -y / scale))
}

pub fn is_mirrored(back: &Matrix) -> bool {
    back.0[0][0] * back.0[1][1] - back.0[0][1] * back.0[1][0] < 0.0
}

pub const fn blending(blend: Blend) -> Blending {
    match blend {
        Blend::Normal => Blending::Normal,
        Blend::Multiply => Blending::Multiply,
        Blend::Screen => Blending::Screen,
        Blend::Overlay => Blending::Overlay,
        Blend::Darken => Blending::Darken,
        Blend::Lighten => Blending::Lighten,
        Blend::ColorDodge => Blending::Dodge,
        Blend::ColorBurn => Blending::Burn,
        Blend::HardLight => Blending::HardLight,
        Blend::SoftLight => Blending::SoftLight,
        Blend::Difference => Blending::Difference,
        Blend::Exclusion => Blending::Exclusion,
        Blend::Hue => Blending::Hue,
        Blend::Saturation => Blending::Saturation,
        Blend::Color => Blending::Color,
        Blend::Luminosity => Blending::Luminosity,
        Blend::PlusLighter => Blending::Lighter,
        Blend::PlusDarker => Blending::Darker,
    }
}

pub fn passes(filters: &[Filter<Rgba, f32>], scale: f32) -> Vec<Effects> {
    let mut passes: Vec<Effects> = Vec::new();
    for filter in filters {
        let none = Effects::NONE;
        let pass = match filter {
            Filter::Blur(length) => Effects {
                blur: length * scale,
                ..none
            },
            Filter::Brightness(amount) => Effects {
                contrast: *amount,
                brightness: if *amount > 0.0 {
                    0.5 - 0.5 / amount
                } else {
                    0.0
                },
                multiply: if *amount > 0.0 {
                    none.multiply
                } else {
                    Rgba::from_hex(0xFF00_0000)
                },
                ..none
            },
            Filter::Contrast(amount) => Effects {
                contrast: *amount,
                ..none
            },
            Filter::Grayscale(amount) => Effects {
                saturation: 1.0 - amount.clamp(0.0, 1.0),
                ..none
            },
            Filter::Saturate(amount) => Effects {
                saturation: *amount,
                ..none
            },
            Filter::Invert(amount) => Effects {
                inverted: amount.clamp(0.0, 1.0),
                ..none
            },
            Filter::Sepia(amount) => Effects {
                saturation: 1.0 - amount.clamp(0.0, 1.0),
                multiply: if *amount > 0.5 {
                    Rgba::from_hex(0xFFFF_F0C8)
                } else {
                    none.multiply
                },
                ..none
            },
            Filter::HueRotate(degrees) => Effects {
                hue: *degrees,
                ..none
            },
            Filter::Opacity(_) | Filter::DropShadow(_) => continue,
        };
        passes.push(pass);
    }
    passes
}

pub fn strength(filters: &[Filter<Rgba, f32>]) -> f32 {
    filters
        .iter()
        .map(|filter| match filter {
            Filter::Opacity(amount) => amount.clamp(0.0, 1.0),
            _ => 1.0,
        })
        .product()
}

impl Painter<'_> {
    pub(super) fn backdrop(&mut self, style: &Style, area: &Area, view: &View) {
        let blur = style
            .effects
            .backdrop
            .iter()
            .find_map(|filter| match filter {
                Filter::Blur(length) => Some(*length),
                _ => None,
            });
        let Some(blur) = blur.filter(|blur| *blur > 0.0) else {
            return;
        };
        let corners = borders::corners(style, area);
        let limit = self.pen.limited(view.limit, area, &corners);
        let blur = self.pen.whole(blur).max(1);
        let pixels = self.pen.snap(area);
        let shape = Shape::Frost { corner: 0, blur };
        self.pen
            .add(shape, pixels, Rgba::from_hex(0xFF00_0000), None, limit);
    }

    pub(super) fn cut(&mut self, style: &Style, area: &Area) -> bool {
        let Some(path) = self.clip_path(&style.effects.clip_path, area) else {
            return false;
        };
        self.pen.cut();
        let limit = Limit {
            area: path.bounds(),
            round: None,
        };
        self.pen.path(path, Rgba::from_hex(0xFF00_0000), limit);
        true
    }

    fn clip_path(&self, clip: &ClipPath<Length>, area: &Area) -> Option<Path> {
        let (width, height) = area.size;
        let place = |x: &Length, y: &Length| (area.at.0 + x.at(width), area.at.1 + y.at(height));
        let oval = |center: Point, across: f32, down: f32| {
            let area = Area {
                at: (center.0 - across, center.1 - down),
                size: (across * 2.0, down * 2.0),
            };
            self.pen.rounded(&area, &[(across, down); 4])
        };
        Some(match clip {
            ClipPath::None | ClipPath::Address(_) => return None,
            ClipPath::Path(rule, data) => {
                let origin = self.pen.dot(area.at);
                let scale = self.pen.scale;
                drawings::traced(&steps::path(data), |point| Dot {
                    x: origin.x + point.x * scale,
                    y: origin.y + point.y * scale,
                })
                .even(*rule == FillRule::EvenOdd)
            }
            ClipPath::Inset([top, right, bottom, left], corners) => {
                let inner = area.inset([
                    top.at(height),
                    right.at(width),
                    bottom.at(height),
                    left.at(width),
                ]);
                let corners = [0, 1, 2, 3].map(|index| {
                    let corner = corners[index].at(width);
                    (corner, corner)
                });
                self.pen.rounded(&inner, &corners)
            }
            ClipPath::Circle(radius, reach, center) => {
                let center = place(&center.0, &center.1);
                let diagonal = length(width, height) / core::f32::consts::SQRT_2;
                let radius = radius.as_ref().map_or_else(
                    || {
                        let (x, y) = (center.0 - area.at.0, center.1 - area.at.1);
                        let sides = [x, y, width - x, height - y];
                        if *reach == Reach::FarthestSide {
                            sides.into_iter().fold(0.0, f32::max)
                        } else {
                            sides.into_iter().fold(f32::INFINITY, f32::min)
                        }
                    },
                    |radius| radius.at(diagonal),
                );
                oval(center, radius, radius)
            }
            ClipPath::Ellipse(radii, center) => {
                let center = place(&center.0, &center.1);
                let radii = radii.as_ref().map_or((width / 2.0, height / 2.0), |radii| {
                    (radii.0.at(width), radii.1.at(height))
                });
                oval(center, radii.0, radii.1)
            }
            ClipPath::Polygon(rule, points) => {
                let mut path = Path::default();
                for (index, (x, y)) in points.iter().enumerate() {
                    let dot = self.pen.dot(place(x, y));
                    if index == 0 {
                        path.move_to(dot);
                    } else {
                        path.line_to(dot);
                    }
                }
                path.close();
                path.even(*rule == FillRule::EvenOdd)
            }
        })
    }

    pub(super) fn shadows(&mut self, style: &Style, area: &Area, corners: &Corners, view: &View) {
        let shadows = &style.paint.box_shadow;
        for shadow in shadows.iter().rev().filter(|shadow| !shadow.is_inset) {
            let spread = shadow.spread;
            let offset = (shadow.offset.0, shadow.offset.1);
            let shade = area.grown(spread).moved(offset);
            if shade.size.0 <= 0.0 || shade.size.1 <= 0.0 {
                continue;
            }
            let rounds = borders::outer(corners, spread);
            let blur = shadow.blur;
            let hides = style.paint.background_color.alpha == 255;
            let start = (!hides).then(|| self.pen.open());
            let limit = Limit {
                round: if start.is_some() {
                    None
                } else {
                    view.limit.round
                },
                ..view.limit
            };
            if blur > 0.0 {
                let corner = rounds.iter().map(|corner| corner.0).fold(0.0, f32::max);
                let pixels = self.pen.whole(blur).max(1);
                let soft = Shape::Shadow {
                    corner: self.pen.whole(corner),
                    blur: pixels,
                };
                let bounds = self.pen.snap(&shade).shrink(-pixels);
                self.pen.add(soft, bounds, shadow.color, None, limit);
            } else {
                let path = self.pen.rounded(&shade, &rounds);
                self.pen.path(path, shadow.color, limit);
            }
            if let Some(start) = start {
                self.pen.cut();
                let far =
                    area.grown(spread.abs() + blur * 2.0 + offset.0.abs() + offset.1.abs() + 2.0);
                let mut path = self.pen.rounded(&far, &[(0.0, 0.0); 4]);
                path.append(&self.pen.rounded(area, corners).reversed(), |dot| dot);
                self.pen.path(path, Rgba::from_hex(0xFF00_0000), limit);
                self.pen.close(start, plain(0.0), view.limit, 1.0);
            }
        }
    }

    pub(super) fn inner_shadows(
        &mut self,
        style: &Style,
        area: &Area,
        corners: &Corners,
        view: &View,
    ) {
        let shadows = &style.paint.box_shadow;
        for shadow in shadows.iter().rev().filter(|shadow| shadow.is_inset) {
            let spread = shadow.spread;
            let offset = (shadow.offset.0, shadow.offset.1);
            let hole = area.grown(-spread).moved(offset);
            let blur = shadow.blur;
            let limit = self.pen.limited(view.limit, area, corners);
            let more = blur * 2.0 + spread.abs() + offset.0.abs() + offset.1.abs() + 2.0;
            let mut path = self.pen.rounded(&area.grown(more), &[(0.0, 0.0); 4]);
            let rounds = borders::outer(corners, -spread);
            path.append(&self.pen.rounded(&hole, &rounds).reversed(), |dot| dot);
            if blur <= 0.0 {
                self.pen.path(path, shadow.color, limit);
                continue;
            }
            let start = self.pen.open();
            let wide = Limit {
                area: path.bounds(),
                round: None,
            };
            self.pen.path(path, shadow.color, wide);
            let finish = plain(blur * self.pen.scale / 2.0);
            self.pen.close(start, finish, limit, 1.0);
        }
    }

    pub(super) fn word_shadow(
        &mut self,
        words: &Words,
        at: Point,
        shadow: &Shadow<Rgba, f32>,
        view: &View,
    ) {
        let offset = (shadow.offset.0, shadow.offset.1);
        let at = (at.0 + offset.0, at.1 + offset.1);
        let blur = shadow.blur * self.pen.scale / 2.0;
        if blur <= 0.0 {
            self.letters(words, at, shadow.color, view.limit);
            return;
        }
        let start = self.pen.open();
        self.letters(words, at, shadow.color, view.limit);
        self.pen.close(start, plain(blur), view.limit, 1.0);
    }
}

pub const fn plain(blur: f32) -> Finish {
    Finish {
        effects: Effects {
            blur,
            ..Effects::NONE
        },
        blending: Blending::Normal,
        bend: None,
    }
}

#[expect(clippy::cast_possible_truncation)]
pub fn length(x: f32, y: f32) -> f32 {
    math::hypotenuse(f64::from(x), f64::from(y)) as f32
}
