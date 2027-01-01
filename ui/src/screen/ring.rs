use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use super::{Event, Screen, collect_keys};
use crate::color::Color;
use crate::geometry::{Insets, Rect};
use crate::num::round;
use crate::scene::{Mark, Scene, Shape, Use};
use crate::spoken::Spoken;
use crate::view::{Axis, Key, TouchUse, View};

const RING_WIDTH: f32 = 3.0;
const RING_CORNER: f32 = 10.0;
const RING_MARGIN: f32 = 24.0;

impl Screen {
    pub fn step(&mut self, forward: bool) -> Vec<Event> {
        let places = self.places();
        let here = self.ring.or_else(|| self.focus.map(|focus| focus.key));
        let index = places.iter().position(|place| place.key == here);
        let next = match (index, forward) {
            (Some(index), true) => index + 1,
            (None, true) => 0,
            (Some(index), false) => index.checked_sub(1).unwrap_or(places.len()),
            (None, false) => places.len().saturating_sub(1),
        };
        let wraps = if forward {
            places.first()
        } else {
            places.last()
        };
        let Some(key) = places.get(next).or(wraps).and_then(|place| place.key) else {
            return Vec::new();
        };
        let mut events = Vec::new();
        if here != Some(key) {
            self.blur(&mut events);
            self.move_ring(Some(key), &mut events);
        }
        events
    }

    pub fn ringed(&self) -> Option<Spoken> {
        let key = self.ring?;
        let mut places = self.places().into_iter();
        places.find(|place| place.key == Some(key))
    }

    pub(super) fn move_ring(&mut self, key: Option<Key>, events: &mut Vec<Event>) {
        let before = core::mem::replace(&mut self.ring, key);
        if before == key {
            return;
        }
        let left = before.and_then(|key| self.ring_owner(key));
        let came = key.and_then(|key| self.ring_owner(key));
        if left != came {
            events.extend(left.map(|key| Event::Focus(key, false)));
            events.extend(came.map(|key| Event::Focus(key, true)));
        }
        if let Some(key) = key {
            self.bring_into_view(key);
            let is_field = self
                .scene
                .target(key)
                .is_some_and(|target| target.wants == Use::Field);
            if is_field {
                self.ring = None;
                events.extend(self.activate(key));
            }
        }
        self.refresh();
    }

    pub(super) fn ring_inside(&self, owner: Key) -> Option<Key> {
        let mut path = Vec::new();
        find_path(&self.view, owner, &mut path);
        let mut inside = BTreeSet::new();
        collect_keys(path.last()?, &mut inside);
        let keys = self.places().into_iter().filter_map(|place| place.key);
        keys.into_iter().find(|key| inside.contains(key))
    }

    pub(super) fn ring_owner(&self, key: Key) -> Option<Key> {
        let mut path = Vec::new();
        find_path(&self.view, key, &mut path);
        let takes = |view: &&&View| view.style.touch.includes(TouchUse::TAKES_RING);
        path.iter().rev().find(takes)?.style.key
    }

    pub(super) fn ring_mark(&self, scene: &Scene) -> Option<Mark> {
        let key = self.ring?;
        let covers = |wants| matches!(wants, Use::Touch(uses) if uses.includes(TouchUse::BLOCKS));
        let targets = &scene.targets;
        let index = targets.iter().position(|target| target.key == key)?;
        let target = targets.get(index)?;
        if targets
            .iter()
            .skip(index + 1)
            .any(|above| covers(above.wants))
        {
            return None;
        }
        let around = Insets::all(RING_WIDTH);
        Some(Mark {
            shape: Shape::Border {
                corner: round(RING_CORNER * self.scale),
                width: round(RING_WIDTH * self.scale).max(1),
            },
            area: target.area.expand(around).to_pixels(self.scale),
            visible: target.visible.expand(around).to_pixels(self.scale),
            color: Color::Accent.resolve(self.theme),
            pattern: None,
            clip: None,
        })
    }

    fn places(&self) -> Vec<Spoken> {
        let mut skipped = BTreeSet::new();
        collect_skipped(&self.view, &mut skipped);
        let mut places = self.spoken();
        places.retain(|place| {
            let is_open = |key| !skipped.contains(&key);
            !place.is_disabled && place.key.is_some_and(is_open)
        });
        places
    }

    fn bring_into_view(&mut self, key: Key) {
        let mut path = Vec::new();
        find_path(&self.view, key, &mut path);
        let holders: Vec<Key> = path
            .iter()
            .rev()
            .filter_map(|view| view.style.key)
            .collect();
        for holder in holders {
            let Some(target) = self.scene.target(holder).copied() else {
                continue;
            };
            let Use::Scroll {
                axis,
                furthest,
                is_mirrored,
                ..
            } = target.wants
            else {
                continue;
            };
            let places = self.places().into_iter();
            let Some(place) = places.into_iter().find(|place| place.key == Some(key)) else {
                return;
            };
            let moved = hidden(place.area, target.area, axis);
            let offset = self.scrolled.entry(holder).or_insert(0.0);
            *offset += if is_mirrored { -moved } else { moved };
            *offset = offset.clamp(0.0, furthest);
            self.refresh();
        }
    }
}

fn hidden(area: Rect, window: Rect, axis: Axis) -> f32 {
    let ends = |rect: Rect| {
        let start = axis.along(rect.origin);
        (start, start + axis.main(rect.size))
    };
    let (start, end) = ends(area);
    let (first, last) = ends(window);
    if start - RING_MARGIN < first {
        start - RING_MARGIN - first
    } else {
        (end + RING_MARGIN - last).clamp(0.0, start - RING_MARGIN - first)
    }
}

fn find_path<'a>(view: &'a View, key: Key, path: &mut Vec<&'a View>) -> bool {
    path.push(view);
    let is_found =
        view.style.key == Some(key) || view.parts().any(|child| find_path(child, key, path));
    if !is_found {
        path.pop();
    }
    is_found
}

fn collect_skipped(view: &View, keys: &mut BTreeSet<Key>) {
    if view.style.touch.includes(TouchUse::SKIPS_RING) {
        collect_keys(view, keys);
        return;
    }
    for child in view.parts() {
        collect_skipped(child, keys);
    }
}
