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

#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    pub outline: Outline,
    pub stroke: Option<f32>,
    pub trim: (f32, f32),
}

impl Drawing {
    pub fn path(&self, area: Rect, corner: f32) -> Path {
        let line = self.stroke.unwrap_or(0.0);
        let inner = area.shrink(Insets::all(line * 0.5));
        let short = inner.size.width.min(inner.size.height);
        let path = match &self.outline {
            Outline::Rectangle => Path::rounded(inner, corner - line * 0.5),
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
        match self.stroke {
            Some(line) => path.stroke(line * 0.5),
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
