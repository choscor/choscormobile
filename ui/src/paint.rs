use alloc::vec::Vec;

use crate::canvas::mix;
use crate::color::{Color, Rgba};
use crate::geometry::{Point, Size};
use crate::num::{angle, round, square_root, to_f32};
use crate::picture::Sampler;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spread {
    Linear {
        from: Point,
        to: Point,
    },
    Radial {
        center: Point,
        from: f32,
        to: f32,
    },
    Cone {
        from: Point,
        to: Point,
        radii: (f32, f32),
    },
    Oval {
        center: Point,
        radii: Size,
    },
    Angular {
        center: Point,
        start: f32,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub spread: Spread,
    pub stops: Vec<(f32, Color)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Blend {
    pub spread: Spread,
    pub stops: Vec<(f32, Rgba)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pattern {
    Blend(Blend),
    Picture(Sampler),
}

impl Pattern {
    pub fn at(&self, x: i32, y: i32) -> Rgba {
        match self {
            Self::Blend(blend) => blend.at(x, y),
            Self::Picture(sampler) => sampler.at(x, y),
        }
    }

    pub const fn is_level(&self) -> bool {
        let Self::Blend(blend) = self else {
            return false;
        };
        matches!(blend.spread, Spread::Linear { from, to } if (to.x - from.x).abs() <= 0.0)
    }

    #[must_use]
    pub fn map(&self, place: impl Fn(Point) -> Point, zoom: f32) -> Self {
        match self {
            Self::Blend(blend) => Self::Blend(Blend {
                spread: blend.spread.map(place, zoom, 0.0),
                stops: blend.stops.clone(),
            }),
            Self::Picture(sampler) => Self::Picture(sampler.map(place, zoom)),
        }
    }
}

fn blend_colors(from: Rgba, to: Rgba, amount: f32) -> Rgba {
    let amount = u8::try_from(round(amount.clamp(0.0, 1.0) * 255.0)).unwrap_or(u8::MAX);
    Rgba {
        red: mix(from.red, to.red, amount),
        green: mix(from.green, to.green, amount),
        blue: mix(from.blue, to.blue, amount),
        alpha: mix(from.alpha, to.alpha, amount),
    }
}

fn cone(away: Point, along: Point, (from, to): (f32, f32)) -> f32 {
    let grows = to - from;
    let slope = along.x * along.x + along.y * along.y - grows * grows;
    let half = away.x * along.x + away.y * along.y + from * grows;
    let rest = away.x * away.x + away.y * away.y - from * from;
    let fits = |place: f32| from + place * grows >= 0.0;
    let (first, second) = if slope.abs() < 1e-3 {
        let only = rest / (2.0 * half);
        (only, only)
    } else {
        let inner = half * half - slope * rest;
        if inner < 0.0 {
            return f32::NAN;
        }
        let root = square_root(inner);
        let (one, two) = ((half + root) / slope, (half - root) / slope);
        (one.max(two), one.min(two))
    };
    [first, second]
        .into_iter()
        .find(|place| fits(*place))
        .unwrap_or(f32::NAN)
}

impl Spread {
    fn place(&self, point: Point) -> f32 {
        let distance = |center: Point| Point {
            x: point.x - center.x,
            y: point.y - center.y,
        };
        match *self {
            Self::Linear { from, to } => {
                let (along, away) = (
                    Point {
                        x: to.x - from.x,
                        y: to.y - from.y,
                    },
                    distance(from),
                );
                let length = along.x * along.x + along.y * along.y;
                (away.x * along.x + away.y * along.y) / length.max(f32::MIN_POSITIVE)
            }
            Self::Radial { center, from, to } => {
                let away = distance(center);
                (square_root(away.x * away.x + away.y * away.y) - from)
                    / (to - from).max(f32::MIN_POSITIVE)
            }
            Self::Cone { from, to, radii } => cone(distance(from), to.minus(from), radii),
            Self::Oval { center, radii } => {
                let away = distance(center);
                let across = away.x / radii.width.max(f32::MIN_POSITIVE);
                let down = away.y / radii.height.max(f32::MIN_POSITIVE);
                square_root(across * across + down * down)
            }
            Self::Angular { center, start } => {
                let away = distance(center);
                let share = (angle(away.x, away.y) - start) / 360.0;
                share - to_f32(crate::num::floor(share))
            }
        }
    }

    #[must_use]
    pub fn map(self, place: impl Fn(Point) -> Point, zoom: f32, turn: f32) -> Self {
        match self {
            Self::Linear { from, to } => Self::Linear {
                from: place(from),
                to: place(to),
            },
            Self::Radial { center, from, to } => Self::Radial {
                center: place(center),
                from: from * zoom,
                to: to * zoom,
            },
            Self::Cone { from, to, radii } => Self::Cone {
                from: place(from),
                to: place(to),
                radii: (radii.0 * zoom, radii.1 * zoom),
            },
            Self::Oval { center, radii } => Self::Oval {
                center: place(center),
                radii: Size {
                    width: radii.width * zoom,
                    height: radii.height * zoom,
                },
            },
            Self::Angular { center, start } => Self::Angular {
                center: place(center),
                start: start + turn,
            },
        }
    }
}

impl Blend {
    pub fn at(&self, x: i32, y: i32) -> Rgba {
        let place = self.spread.place(Point {
            x: to_f32(x) + 0.5,
            y: to_f32(y) + 0.5,
        });
        if place.is_nan() {
            return Rgba::CLEAR;
        }
        let mut before = self.stops.first().copied().unwrap_or((0.0, Rgba::CLEAR));
        for &(stop, color) in &self.stops {
            if place <= stop {
                let width = (stop - before.0).max(f32::MIN_POSITIVE);
                return blend_colors(before.1, color, (place - before.0) / width);
            }
            before = (stop, color);
        }
        before.1
    }
}
