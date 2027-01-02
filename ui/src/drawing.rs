use alloc::vec::Vec;

use crate::geometry::{Insets, Point, Rect, Size};
use crate::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Move(Point),
    Line(Point),
    Quad(Point, Point),
    Curve(Point, Point, Point),
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    Rectangle,
    Capsule,
    Circle,
    Ellipse,
    Path { room: Size, steps: Vec<Step> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Round,
    Butt,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Round,
    Miter,
    Bevel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub width: f32,
    pub cap: Cap,
    pub join: Join,
    pub miter: f32,
    pub dashes: Vec<f32>,
    pub phase: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub outline: Outline,
    pub stroke: Option<Stroke>,
    pub trim: (f32, f32),
}

impl Stroke {
    pub const LONGEST_MITER: f32 = 10.0;

    pub const fn round(width: f32) -> Self {
        Self {
            width,
            cap: Cap::Round,
            join: Join::Round,
            miter: Self::LONGEST_MITER,
            dashes: Vec::new(),
            phase: 0.0,
        }
    }
}

impl Drawing {
    pub const fn step_count(&self) -> usize {
        match &self.outline {
            Outline::Path { steps, .. } => steps.len(),
            _ => 0,
        }
    }

    pub fn is_dashed(&self) -> bool {
        let stroke = self.stroke.as_ref();
        stroke.is_some_and(|stroke| !stroke.dashes.is_empty())
    }

    pub fn path(&self, area: Rect, corner: f32, corners: Option<&[f32; 4]>) -> Path {
        let line = self.stroke.as_ref().map_or(0.0, |stroke| stroke.width);
        let inner = area.shrink(Insets::all(line * 0.5));
        let short = inner.size.width.min(inner.size.height);
        let path = match &self.outline {
            Outline::Rectangle => match corners {
                Some(corners) => Path::uneven(inner, corners.map(|corner| corner - line * 0.5)),
                None => Path::rounded(inner, corner - line * 0.5),
            },
            Outline::Capsule => Path::rounded(inner, short * 0.5),
            Outline::Circle => {
                let origin = Point {
                    x: inner.origin.x + (inner.size.width - short) * 0.5,
                    y: inner.origin.y + (inner.size.height - short) * 0.5,
                };
                let size = Size {
                    width: short,
                    height: short,
                };
                Path::ellipse(Rect { origin, size })
            }
            Outline::Ellipse => Path::ellipse(inner),
            Outline::Path { room, steps } => traced(steps, *room, area),
        };
        let path = if self.trim == (0.0, 1.0) {
            path
        } else {
            path.trim(self.trim.0, self.trim.1)
        };
        match &self.stroke {
            Some(stroke) if stroke.dashes.iter().any(|&dash| dash > 0.0) => {
                path.dashed(&stroke.dashes, stroke.phase).stroke(stroke)
            }
            Some(stroke) => path.stroke(stroke),
            None => path,
        }
    }
}

fn traced(steps: &[Step], room: Size, area: Rect) -> Path {
    let place = |point: Point| Point {
        x: area.origin.x + point.x * area.size.width / room.width.max(f32::MIN_POSITIVE),
        y: area.origin.y + point.y * area.size.height / room.height.max(f32::MIN_POSITIVE),
    };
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
