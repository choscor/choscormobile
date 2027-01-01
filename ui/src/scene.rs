use alloc::vec::Vec;

use crate::color::Rgba;
use crate::geometry::{PixelRect, Point, Rect};
use crate::motion::Sight;
use crate::text::Glyph;
use crate::view::{Axis, Key, TouchUse};

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Fill { corner: i32 },
    Border { corner: i32, width: i32 },
    Glyphs { origin: Point, glyphs: Vec<Glyph> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub shape: Shape,
    pub area: PixelRect,
    pub visible: PixelRect,
    pub color: Rgba,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Use {
    Touch(TouchUse),
    Field,
    Scroll {
        axis: Axis,
        furthest: f32,
        reports: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub key: Key,
    pub area: Rect,
    pub visible: Rect,
    pub wants: Use,
}

#[derive(Debug, Default)]
pub struct Scene {
    pub marks: Vec<Mark>,
    pub targets: Vec<Target>,
    pub sight: Option<Sight>,
}

impl Scene {
    pub fn changed_area(&self, next: &Self) -> PixelRect {
        let shared = self.marks.len().min(next.marks.len());
        let moved = self
            .marks
            .iter()
            .zip(&next.marks)
            .filter(|(old, new)| old != new);
        let replaced = moved.flat_map(|(old, new)| [old.visible, new.visible]);
        let removed = self.marks.iter().skip(shared).map(|mark| mark.visible);
        let added = next.marks.iter().skip(shared).map(|mark| mark.visible);
        replaced
            .chain(removed)
            .chain(added)
            .fold(PixelRect::default(), PixelRect::union)
    }

    pub fn touched(&self, point: Point) -> Option<&Target> {
        self.targets.iter().rev().find(|target| {
            !matches!(target.wants, Use::Scroll { .. }) && target.visible.contains(point)
        })
    }

    pub fn scrolls_at(&self, point: Point) -> impl Iterator<Item = (Key, Axis, f32)> {
        self.targets
            .iter()
            .rev()
            .filter(move |target| target.visible.contains(point))
            .take_while(|target| !matches!(target.wants, Use::Touch(uses) if uses.includes(TouchUse::BLOCKS)))
            .filter_map(|target| match target.wants {
                Use::Scroll { axis, furthest, .. } => Some((target.key, axis, furthest)),
                Use::Touch(_) | Use::Field => None,
            })
    }

    pub fn target(&self, key: Key) -> Option<&Target> {
        self.targets.iter().find(|target| target.key == key)
    }
}
