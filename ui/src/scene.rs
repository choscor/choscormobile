use alloc::string::String;
use alloc::vec::Vec;

use crate::color::Rgba;
use crate::effect::{Finish, blur_reach};
use crate::geometry::{Insets, PixelRect, Point, Rect};
use crate::motion::Sight;
use crate::num::to_f32;
use crate::paint::Pattern;
use crate::path::Path;
use crate::spoken::Speech;
use crate::text::{Glyph, Typesetter, Typography, Words};
use crate::view::{Axis, Hand, Key, TouchUse};

const TOUCHING: f32 = 0.5;

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Fill { corner: i32 },
    Border { corner: i32, width: i32 },
    Glyphs { origin: Point, glyphs: Vec<Glyph> },
    Path(Path),
    Shadow { corner: i32, blur: i32 },
    Frost { corner: i32, blur: i32 },
    Open { reach: i32 },
    Cut,
    Close(Finish),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub shape: Shape,
    pub area: PixelRect,
    pub visible: PixelRect,
    pub color: Rgba,
    pub pattern: Option<Pattern>,
    pub clip: Option<Clip>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clip {
    pub area: PixelRect,
    pub corner: i32,
    pub is_sharp: [bool; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Use {
    Touch(TouchUse),
    Field,
    Scroll {
        axis: Axis,
        furthest: f32,
        uses: TouchUse,
        is_mirrored: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub key: Key,
    pub area: Rect,
    pub visible: Rect,
    pub wants: Use,
    pub is_round: bool,
}

impl Target {
    fn covers(&self, point: Point) -> bool {
        let Rect { origin, size } = self.area;
        let across = (point.x - origin.x) / size.width.max(f32::MIN_POSITIVE) * 2.0 - 1.0;
        let down = (point.y - origin.y) / size.height.max(f32::MIN_POSITIVE) * 2.0 - 1.0;
        self.visible.contains(point) && (!self.is_round || across * across + down * down <= 1.0)
    }
}

#[derive(Clone, Debug)]
pub struct Passage {
    pub key: Key,
    pub text: String,
    pub hands: Vec<(usize, Hand)>,
    pub style: Typography,
    pub width: f32,
    pub origin: Point,
    pub visible: Rect,
    pub raw_length: usize,
    pub raw_places: Vec<usize>,
    pub is_field: bool,
    pub is_secret: bool,
}

#[derive(Debug, Default)]
pub struct Scene {
    pub marks: Vec<Mark>,
    pub targets: Vec<Target>,
    pub sight: Option<Sight>,
    pub landmark: Option<Rect>,
    pub spoken: Option<Speech>,
    pub writings: Vec<Passage>,
    pub chosen: Option<Rect>,
    pub window: Option<(Rect, Axis)>,
    pub edges: Edges,
    pub card: Option<Card>,
    pub is_bent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub area: Rect,
    pub corner: f32,
}

impl Card {
    pub fn inner_corner(&self, area: Rect) -> f32 {
        let start = area.origin.minus(self.area.origin);
        let right = self.area.size.width - area.size.width - start.x;
        let bottom = self.area.size.height - area.size.height - start.y;
        let gap = start.x.min(start.y).min(right).min(bottom);
        let half = self.area.size.width.min(self.area.size.height) * 0.5;
        self.corner.min(half) - gap.max(0.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    pub safe: Rect,
    pub whole: Rect,
}

impl Edges {
    pub fn beyond(&self, area: Rect) -> Insets {
        let ends = |rect: Rect| {
            let Rect { origin, size } = rect;
            (
                origin.x,
                origin.y,
                origin.x + size.width,
                origin.y + size.height,
            )
        };
        let (left, top, right, bottom) = ends(area);
        let (safe_left, safe_top, safe_right, safe_bottom) = ends(self.safe);
        let (whole_left, whole_top, whole_right, whole_bottom) = ends(self.whole);
        let extra = |at: f32, safe: f32, more: f32| {
            if (at - safe).abs() < TOUCHING {
                more.max(0.0)
            } else {
                0.0
            }
        };
        Insets {
            top: extra(top, safe_top, safe_top - whole_top),
            trailing: extra(right, safe_right, whole_right - safe_right),
            bottom: extra(bottom, safe_bottom, whole_bottom - safe_bottom),
            leading: extra(left, safe_left, safe_left - whole_left),
        }
    }
}

impl Passage {
    pub fn place_at(&self, type_setter: &Typesetter, point: Point) -> usize {
        let point = Point {
            x: point.x - self.origin.x,
            y: point.y - self.origin.y,
        };
        let words = Words {
            text: &self.text,
            hands: &self.hands,
        };
        type_setter.place_at(words, self.style, self.width, point)
    }

    pub fn raw_place(&self, shown: usize) -> usize {
        if self.is_secret {
            let letter = self
                .text
                .get(..shown)
                .map_or(0, |text| text.chars().count());
            let raw = self.raw_places.get(letter).copied();
            return raw.unwrap_or(self.raw_length);
        }
        shown
    }
}

impl Mark {
    pub fn bare(shape: Shape) -> Self {
        Self {
            shape,
            area: PixelRect::default(),
            visible: PixelRect::default(),
            color: Rgba::from_hex(0xFFFF_FFFF),
            pattern: None,
            clip: None,
        }
    }

    fn bent(&self) -> Option<PixelRect> {
        (!self.area.is_empty()).then_some(self.visible)
    }
}

fn frosts(marks: &[Mark]) -> Vec<PixelRect> {
    let mut opened = Vec::new();
    let mut frosts = Vec::new();
    for mark in marks {
        match mark.shape {
            Shape::Open { .. } => opened.push(mark.bent().is_some()),
            Shape::Close(_) => {
                opened.pop();
            }
            Shape::Frost { blur, .. } if !opened.contains(&true) => {
                frosts.push(mark.visible.shrink(-blur_reach(to_f32(blur))));
            }
            _ => {}
        }
    }
    frosts
}

fn spread(marks: &[Mark], is_changed: impl Fn(usize) -> bool) -> PixelRect {
    let mut opened: Vec<(i32, Option<PixelRect>)> = Vec::new();
    let mut changed = PixelRect::default();
    for (place, mark) in marks.iter().enumerate() {
        if let Shape::Open { reach } = mark.shape {
            opened.push((reach, mark.bent()));
        }
        if is_changed(place) {
            let inside = mark.visible;
            let seen = opened.iter().rev().fold(inside, |seen, (reach, bent)| {
                bent.unwrap_or_else(|| seen.shrink(-reach))
            });
            changed = changed.union(seen);
        }
        if matches!(mark.shape, Shape::Close(_)) {
            opened.pop();
        }
    }
    changed
}

impl Scene {
    pub fn changed_area(&self, next: &Self) -> PixelRect {
        let is_changed = |place: usize| self.marks.get(place) != next.marks.get(place);
        let mut changed = spread(&self.marks, is_changed).union(spread(&next.marks, is_changed));
        let frosts = frosts(&next.marks);
        loop {
            let before = changed;
            for &needed in &frosts {
                if !needed.intersect(changed).is_empty() {
                    changed = changed.union(needed);
                }
            }
            if changed == before {
                return changed;
            }
        }
    }

    pub fn touched(&self, point: Point) -> Option<&Target> {
        self.best(point, |target| match target.wants {
            Use::Touch(uses) => uses.includes(TouchUse::DIRECT),
            Use::Field => true,
            Use::Scroll { .. } => false,
        })
    }

    pub fn wanting(&self, point: Point, wanted: TouchUse) -> Option<&Target> {
        self.best(
            point,
            |target| matches!(target.wants, Use::Touch(uses) if uses.includes(wanted)),
        )
    }

    pub fn mover(&self, point: Point, axis: Axis) -> Option<&Target> {
        let slides = match axis {
            Axis::Across => TouchUse::SLIDES_ACROSS,
            Axis::Down => TouchUse::SLIDES_DOWN,
        };
        self.best(point, |target| match target.wants {
            Use::Touch(uses) => uses.includes(slides.and(TouchUse::DRAGS)),
            Use::Field => false,
            Use::Scroll { uses, .. } if uses.includes(TouchUse::STILL) => false,
            Use::Scroll {
                axis: along,
                furthest,
                uses,
                ..
            } => along == axis && (furthest > 0.0 || uses.includes(TouchUse::REFRESHES)),
        })
    }

    fn best(&self, point: Point, fits: impl Fn(&Target) -> bool) -> Option<&Target> {
        let is_first = |target: &&Target| matches!(target.wants, Use::Touch(uses) if uses.includes(TouchUse::FIRST));
        let fitting = || self.under(point).filter(|target| fits(target));
        fitting()
            .filter(is_first)
            .last()
            .or_else(|| fitting().next())
    }

    pub fn along(&self, point: Point, tapped: Key) -> impl Iterator<Item = &Target> {
        let wants = |target: &&Target| {
            matches!(target.wants, Use::Touch(uses)
                if uses.includes(TouchUse::ALONG) && uses.includes(TouchUse::TAPS))
        };
        self.under(point)
            .filter(wants)
            .filter(move |target| target.key != tapped)
    }

    fn under(&self, point: Point) -> impl Iterator<Item = &Target> {
        let mut covered = false;
        self.targets
            .iter()
            .rev()
            .filter(move |target| target.covers(point))
            .take_while(move |target| {
                let reachable = !covered;
                covered |=
                    matches!(target.wants, Use::Touch(uses) if uses.includes(TouchUse::BLOCKS));
                reachable
            })
    }

    pub fn target(&self, key: Key) -> Option<&Target> {
        self.targets.iter().find(|target| target.key == key)
    }
}
