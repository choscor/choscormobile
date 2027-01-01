use alloc::vec::Vec;

use crate::color::Rgba;
use crate::geometry::{PixelRect, Point, Rect};
use crate::text::Glyph;
use crate::view::Action;

#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Fill {
        area: PixelRect,
        corner: i32,
        color: Rgba,
    },
    Text {
        area: PixelRect,
        origin: Point,
        glyphs: Vec<Glyph>,
        color: Rgba,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub area: Rect,
    pub action: Action,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub marks: Vec<Mark>,
    pub targets: Vec<Target>,
}

impl Mark {
    pub const fn area(&self) -> PixelRect {
        match self {
            Self::Fill { area, .. } | Self::Text { area, .. } => *area,
        }
    }
}

impl Scene {
    pub fn changed_area(&self, next: &Self) -> PixelRect {
        let shared = self.marks.len().min(next.marks.len());
        let moved = self
            .marks
            .iter()
            .zip(&next.marks)
            .filter(|(old, new)| old != new);
        let replaced = moved.flat_map(|(old, new)| [old.area(), new.area()]);
        let removed = self.marks.iter().skip(shared).map(Mark::area);
        let added = next.marks.iter().skip(shared).map(Mark::area);
        replaced
            .chain(removed)
            .chain(added)
            .fold(PixelRect::default(), PixelRect::union)
    }

    pub fn target_at(&self, point: Point) -> Option<Action> {
        self.targets
            .iter()
            .rev()
            .find(|target| target.area.contains(point))
            .map(|target| target.action)
    }
}
