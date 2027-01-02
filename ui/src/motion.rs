use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::mem::Discriminant;
use core::ops::Range;

use crate::bend::{Bend, Matrix, Tilt};
use crate::color::Rgba;
use crate::comfort::Comfort;
use crate::effect::{Blending, Effects, Finish, blur_reach};
use crate::geometry::{PixelRect, Point, Rect, Size};
use crate::num::{ceil, round, to_f32};
use crate::scene::{Clip, Mark, Shape};
use crate::view::Kind;

const LONGEST: u32 = 10_000;
const CLOSE: f32 = 0.0005;
const BEZIER_STEPS: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Bezier { points: [f32; 4], milliseconds: u32 },
    Spring { stiffness: f32, damping: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub share: Point,
    pub shift: Point,
    pub zoom: f32,
    pub opacity: f32,
    pub blur: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    pub curve: Curve,
    pub delay: u32,
    pub repeats: u32,
    pub reverses: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub enter: Pose,
    pub leave: Pose,
    pub timing: Timing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub origin: Point,
    pub size: Size,
    pub shift: Point,
    pub zoom: f32,
    pub turn: f32,
    pub opacity: f32,
    pub corner: f32,
    pub background: Rgba,
    pub color: Rgba,
    pub border: Rgba,
    pub effects: Effects,
    pub bend: Bend,
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub parent: u64,
    pub kind: Discriminant<Kind>,
    pub shown: Look,
    pub target: Look,
    pub area: Rect,
    pub shared: Option<u32>,
    pub transition: Option<Transition>,
    pub animate: Option<Timing>,
    pub marks: Range<usize>,
    pub offstage: bool,
    pub content: Option<Content>,
}

#[derive(Clone, Debug)]
pub struct Content {
    pub what: Kind,
    pub poses: [Pose; 2],
    pub marks: Range<usize>,
}

pub type Sight = BTreeMap<u64, Seen>;

type Started = Vec<(Timing, u32)>;

struct Track {
    from: Look,
    group: u32,
    flies: bool,
}

struct Group {
    timing: Timing,
    delay: u32,
    passes: u32,
    backwards: bool,
    elapsed: u32,
    progress: f32,
    speed: f32,
}

struct Swap {
    pose: Pose,
    group: u32,
}

struct Ghost {
    marks: Vec<Mark>,
    pose: Pose,
    area: Rect,
    below: bool,
    group: u32,
}

#[derive(Default)]
pub struct Motion {
    tracks: BTreeMap<u64, Track>,
    groups: BTreeMap<u32, Group>,
    ghosts: Vec<Ghost>,
    swaps: BTreeMap<u64, Swap>,
    next_group: u32,
    is_calm: bool,
}

pub const fn child_id(parent: u64, slot: u64) -> u64 {
    (parent ^ slot.wrapping_add(1))
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .rotate_left(29)
}

fn between(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

fn point_between(from: Point, to: Point, amount: f32) -> Point {
    Point {
        x: between(from.x, to.x, amount),
        y: between(from.y, to.y, amount),
    }
}

fn color_between(from: Rgba, to: Rgba, amount: f32) -> Rgba {
    let from = if from.alpha == 0 {
        Rgba { alpha: 0, ..to }
    } else {
        from
    };
    let to = if to.alpha == 0 {
        Rgba { alpha: 0, ..from }
    } else {
        to
    };
    let mix = |from: u8, to: u8| {
        let value = round(between(f32::from(from), f32::from(to), amount));
        u8::try_from(value.clamp(0, 255)).unwrap_or(u8::MAX)
    };
    Rgba {
        red: mix(from.red, to.red),
        green: mix(from.green, to.green),
        blue: mix(from.blue, to.blue),
        alpha: mix(from.alpha, to.alpha),
    }
}

impl Effects {
    fn toward(&self, to: &Self, amount: f32) -> Self {
        Self {
            blur: between(self.blur, to.blur, amount).max(0.0),
            brightness: between(self.brightness, to.brightness, amount),
            contrast: between(self.contrast, to.contrast, amount).max(0.0),
            saturation: between(self.saturation, to.saturation, amount).max(0.0),
            hue: between(self.hue, to.hue, amount),
            inverted: between(self.inverted, to.inverted, amount).clamp(0.0, 1.0),
            multiply: color_between(self.multiply, to.multiply, amount),
        }
    }
}

impl Bend {
    fn toward(&self, to: &Self, amount: f32) -> Self {
        let like = |one: &Tilt, other: &Tilt| {
            if one.axis == Tilt::NONE.axis {
                Tilt {
                    degrees: one.degrees,
                    ..*other
                }
            } else {
                *one
            }
        };
        let (from, into) = (like(&self.tilt, &to.tilt), like(&to.tilt, &self.tilt));
        let mut axis = from.axis;
        for (axis, to) in axis.iter_mut().zip(into.axis) {
            *axis = between(*axis, to, amount);
        }
        let mut matrix = self.matrix;
        for (cell, to) in matrix
            .0
            .iter_mut()
            .flatten()
            .zip(to.matrix.0.iter().flatten())
        {
            *cell = between(*cell, *to, amount);
        }
        Self {
            tilt: Tilt {
                degrees: between(from.degrees, into.degrees, amount),
                axis,
                anchor: point_between(from.anchor, into.anchor, amount),
                depth: between(from.depth, into.depth, amount),
                perspective: between(from.perspective, into.perspective, amount),
            },
            matrix,
        }
    }
}

impl Look {
    fn toward(&self, to: &Self, amount: f32) -> Self {
        Self {
            origin: point_between(self.origin, to.origin, amount),
            size: Size {
                width: between(self.size.width, to.size.width, amount).max(0.0),
                height: between(self.size.height, to.size.height, amount).max(0.0),
            },
            shift: point_between(self.shift, to.shift, amount),
            zoom: between(self.zoom, to.zoom, amount).max(0.0),
            turn: between(self.turn, to.turn, amount),
            opacity: between(self.opacity, to.opacity, amount).clamp(0.0, 1.0),
            corner: between(self.corner, to.corner, amount).max(0.0),
            background: color_between(self.background, to.background, amount),
            color: color_between(self.color, to.color, amount),
            border: color_between(self.border, to.border, amount),
            effects: self.effects.toward(&to.effects, amount),
            bend: self.bend.toward(&to.bend, amount),
        }
    }

    const fn held_at(self, target: &Self) -> Self {
        Self {
            opacity: self.opacity,
            background: self.background,
            color: self.color,
            border: self.border,
            ..*target
        }
    }

    fn posed(self, pose: Pose) -> Self {
        self.toward_pose(&pose, 1.0)
    }

    pub fn toward_pose(mut self, pose: &Pose, amount: f32) -> Self {
        let away = pose.away(self.size, amount);
        self.shift = Point {
            x: self.shift.x + away.x,
            y: self.shift.y + away.y,
        };
        self.opacity *= between(1.0, pose.opacity, amount).clamp(0.0, 1.0);
        self.zoom *= between(1.0, pose.zoom, amount).max(0.0);
        self.effects.blur += (pose.blur * amount).max(0.0);
        self
    }
}

impl Pose {
    pub const STILL: Self = Self {
        share: Point { x: 0.0, y: 0.0 },
        shift: Point { x: 0.0, y: 0.0 },
        zoom: 1.0,
        opacity: 1.0,
        blur: 0.0,
    };
    pub const FADED: Self = Self {
        opacity: 0.0,
        ..Self::STILL
    };

    fn calmed(self) -> Self {
        if self == Self::STILL {
            return self;
        }
        Self::FADED
    }

    fn away(&self, size: Size, amount: f32) -> Point {
        Point {
            x: (self.share.x * size.width + self.shift.x) * amount,
            y: (self.share.y * size.height + self.shift.y) * amount,
        }
    }
}

impl Timing {
    const fn once(self) -> Self {
        Self {
            repeats: 0,
            reverses: false,
            ..self
        }
    }

    pub fn is_sound(&self) -> bool {
        self.delay <= LONGEST && self.curve.is_sound()
    }
}

impl Curve {
    fn is_sound(&self) -> bool {
        match *self {
            Self::Bezier {
                points: [x1, y1, x2, y2],
                milliseconds,
            } => {
                let across = 0.0..=1.0;
                let along = -4.0..=4.0;
                milliseconds <= LONGEST
                    && across.contains(&x1)
                    && across.contains(&x2)
                    && along.contains(&y1)
                    && along.contains(&y2)
            }
            Self::Spring { stiffness, damping } => {
                (1.0..=40_000.0).contains(&stiffness) && (0.5..=400.0).contains(&damping)
            }
        }
    }
}

fn bezier(first: f32, second: f32, at: f32) -> f32 {
    let left = 1.0 - at;
    3.0 * left * left * at * first + 3.0 * left * at * at * second + at * at * at
}

impl From<Curve> for Timing {
    fn from(curve: Curve) -> Self {
        Self {
            curve,
            delay: 0,
            repeats: 0,
            reverses: false,
        }
    }
}

impl Group {
    const fn new(timing: Timing) -> Self {
        Self {
            timing,
            delay: timing.delay,
            passes: 0,
            backwards: false,
            elapsed: 0,
            progress: 0.0,
            speed: 0.0,
        }
    }

    fn amount(&self) -> f32 {
        if self.backwards {
            1.0 - self.progress
        } else {
            self.progress
        }
    }

    fn advance(&mut self, milliseconds: u32) {
        let waited = self.delay.min(milliseconds);
        self.delay -= waited;
        self.run(milliseconds - waited);
        let goes_on = self.timing.repeats == u32::MAX || self.passes < self.timing.repeats;
        if goes_on && self.has_arrived() {
            self.passes = self.passes.saturating_add(1);
            self.backwards = self.timing.reverses && !self.backwards;
            (self.elapsed, self.progress, self.speed) = (0, 0.0, 0.0);
        }
    }

    fn run(&mut self, milliseconds: u32) {
        self.elapsed = self.elapsed.saturating_add(milliseconds);
        match self.timing.curve {
            Curve::Bezier {
                points: [x1, y1, x2, y2],
                milliseconds,
            } => {
                let length = i32::try_from(milliseconds.max(1)).unwrap_or(i32::MAX);
                let elapsed = i32::try_from(self.elapsed).unwrap_or(i32::MAX);
                let time = (to_f32(elapsed) / to_f32(length)).min(1.0);
                let (mut low, mut high) = (0.0, 1.0);
                for _ in 0..BEZIER_STEPS {
                    let middle = f32::midpoint(low, high);
                    if bezier(x1, x2, middle) < time {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                self.progress = if time >= 1.0 {
                    1.0
                } else {
                    bezier(y1, y2, high)
                };
            }
            Curve::Spring { stiffness, damping } => {
                for _ in 0..milliseconds.min(LONGEST) {
                    let pull = stiffness * (1.0 - self.progress) - damping * self.speed;
                    self.speed += pull * 0.001;
                    self.progress += self.speed * 0.001;
                }
            }
        }
    }

    fn has_arrived(&self) -> bool {
        match self.timing.curve {
            Curve::Bezier { milliseconds, .. } => self.elapsed >= milliseconds,
            Curve::Spring { .. } => {
                self.elapsed >= LONGEST
                    || ((1.0 - self.progress).abs() < CLOSE && self.speed.abs() < CLOSE * 20.0)
            }
        }
    }
}

fn partners(before: &Sight, after: &Sight) -> Vec<(u64, u64)> {
    let same = |known: &Seen, seen: &Seen| known.shared == seen.shared && !known.offstage;
    let stays = |sight: &Sight, id: &u64, seen: &Seen| {
        sight
            .get(id)
            .is_some_and(|known| known.kind == seen.kind && same(known, seen))
    };
    let partner = |(&id, seen): (&u64, &Seen)| {
        if stays(before, &id, seen) {
            return Some((id, id));
        }
        let leaving = |(old, known): &(&u64, &Seen)| same(known, seen) && !stays(after, old, known);
        before.iter().find(leaving).map(|(&old, _)| (id, old))
    };
    after
        .iter()
        .filter(|(_, seen)| seen.shared.is_some() && !seen.offstage)
        .filter_map(partner)
        .collect()
}

impl Motion {
    pub fn new(comfort: Comfort) -> Self {
        Self {
            is_calm: comfort.includes(Comfort::LESS_MOTION),
            ..Self::default()
        }
    }

    pub fn is_idle(&self) -> bool {
        self.groups.is_empty()
    }

    pub fn swap(&self, id: u64) -> Option<(&Pose, f32)> {
        let swap = self.swaps.get(&id)?;
        let progress = self.groups.get(&swap.group).map_or(1.0, Group::amount);
        Some((&swap.pose, 1.0 - progress))
    }

    pub fn flies(&self, id: u64) -> bool {
        self.tracks.get(&id).is_some_and(|track| track.flies)
    }

    pub fn shown(&self, id: u64, target: Look) -> Look {
        let Some(track) = self.tracks.get(&id) else {
            return target;
        };
        let progress = self.groups.get(&track.group).map_or(1.0, Group::amount);
        track.from.toward(&target, progress)
    }

    pub fn advance(&mut self, milliseconds: u32) {
        for group in self.groups.values_mut() {
            group.advance(milliseconds);
        }
        self.groups.retain(|_, group| !group.has_arrived());
        let groups = &self.groups;
        self.tracks
            .retain(|_, track| groups.contains_key(&track.group));
        self.ghosts
            .retain(|ghost| groups.contains_key(&ghost.group));
        self.swaps
            .retain(|_, swap| groups.contains_key(&swap.group));
    }

    pub fn change(&mut self, before: &Sight, marks: &[Mark], after: &Sight) {
        let mut started = Vec::new();
        let mut tracks = BTreeMap::new();
        let partners = partners(before, after);
        for (&id, seen) in after.iter().filter(|(_, seen)| !seen.offstage) {
            let old = before.get(&id);
            let partner = partners.iter().find(|(new, _)| *new == id);
            if let Some((other, partner)) =
                partner.and_then(|(_, other)| before.get_key_value(other))
            {
                let track = if *other == id && partner.target == seen.target {
                    self.tracks.remove(&id)
                } else {
                    seen.animate.map(|curve| Track {
                        from: partner.shown,
                        group: self.start(curve, &mut started),
                        flies: true,
                    })
                };
                tracks.extend(track.map(|track| (id, track)));
                continue;
            }
            if old.is_some_and(|old| old.offstage) {
                continue;
            }
            let (from, curve) = match old.filter(|old| old.kind == seen.kind) {
                Some(old) if old.target == seen.target => {
                    if let Some(track) = self.tracks.remove(&id) {
                        tracks.insert(id, track);
                    }
                    continue;
                }
                Some(old) => (old.shown, seen.animate),
                None => match seen.transition {
                    Some(transition) => (
                        seen.target.posed(self.pose(transition.enter)),
                        Some(transition.timing.once()),
                    ),
                    None if before.contains_key(&seen.parent) => (
                        seen.target.posed(Pose::FADED),
                        seen.animate.map(Timing::once),
                    ),
                    None => continue,
                },
            };
            if let Some(curve) = curve.filter(|_| old.is_none() || from != seen.target) {
                let group = self.start(curve, &mut started);
                let flies = false;
                tracks.insert(id, Track { from, group, flies });
            }
        }
        self.tracks = tracks;
        self.hold_in_place(before, after);
        self.calm(after);
        self.leave_ghosts(before, marks, after, (&partners, &mut started));
        self.swap_contents(before, marks, after, &mut started);
        self.calm_poses();
        let used = |id: &u32| {
            self.tracks.values().any(|track| track.group == *id)
                || self.swaps.values().any(|swap| swap.group == *id)
                || self.ghosts.iter().any(|ghost| ghost.group == *id)
        };
        let groups: Vec<u32> = self.groups.keys().copied().filter(used).collect();
        self.groups.retain(|id, _| groups.contains(id));
    }

    fn pose(&self, pose: Pose) -> Pose {
        if self.is_calm { pose.calmed() } else { pose }
    }

    fn calm(&mut self, after: &Sight) {
        if !self.is_calm {
            return;
        }
        for (id, track) in &mut self.tracks {
            if let Some(seen) = after.get(id) {
                track.from = track.from.held_at(&seen.target);
            }
        }
    }

    fn calm_poses(&mut self) {
        if !self.is_calm {
            return;
        }
        let swaps = self.swaps.values_mut().map(|swap| &mut swap.pose);
        let ghosts = self.ghosts.iter_mut().map(|ghost| &mut ghost.pose);
        for pose in swaps.chain(ghosts) {
            *pose = pose.calmed();
        }
    }

    fn swap_contents(
        &mut self,
        before: &Sight,
        marks: &[Mark],
        after: &Sight,
        started: &mut Started,
    ) {
        self.swaps.retain(|id, _| after.contains_key(id));
        for (&id, seen) in after {
            let Some((new, curve)) = seen.content.as_ref().zip(seen.animate) else {
                continue;
            };
            let Some(old) = before.get(&id) else { continue };
            let Some(content) = old.content.as_ref().filter(|old| old.what != new.what) else {
                continue;
            };
            let group = self.start(curve.once(), started);
            let [enter, leave] = new.poses;
            self.swaps.insert(id, Swap { pose: enter, group });
            self.ghosts.push(Ghost {
                marks: marks
                    .get(content.marks.clone())
                    .unwrap_or_default()
                    .to_vec(),
                pose: leave,
                area: old.area,
                below: false,
                group,
            });
        }
    }

    fn hold_in_place(&mut self, before: &Sight, after: &Sight) {
        let added: Vec<(u64, u64)> = after
            .iter()
            .filter(|(id, seen)| !before.contains_key(id) && before.contains_key(&seen.parent))
            .map(|(&id, seen)| (id, seen.parent))
            .collect();
        for (id, mut parent) in added {
            let mut drift = Point::default();
            while let Some(seen) = after.get(&parent) {
                if let Some(track) = self.tracks.get(&parent) {
                    drift.x += track.from.origin.x - seen.target.origin.x;
                    drift.y += track.from.origin.y - seen.target.origin.y;
                }
                parent = seen.parent;
            }
            if let Some(track) = self.tracks.get_mut(&id) {
                track.from.origin.x -= drift.x;
                track.from.origin.y -= drift.y;
            }
        }
    }

    fn leave_ghosts(
        &mut self,
        before: &Sight,
        marks: &[Mark],
        after: &Sight,
        (partners, started): (&[(u64, u64)], &mut Started),
    ) {
        let flies = |id: u64| partners.iter().any(|(_, old)| *old == id);
        let gone = |id: &u64, seen: &Seen| {
            !seen.offstage
                && after
                    .get(id)
                    .is_none_or(|new| new.offstage || new.kind != seen.kind)
        };
        let removed: Vec<(&u64, &Seen)> =
            before.iter().filter(|(id, seen)| gone(id, seen)).collect();
        let flying = partners.iter().filter_map(|(_, old)| before.get(old));
        let own: Vec<&Range<usize>> = removed
            .iter()
            .filter(|(_, seen)| seen.transition.is_some())
            .map(|(_, seen)| *seen)
            .chain(flying)
            .map(|seen| &seen.marks)
            .collect();
        for (id, seen) in removed.into_iter().filter(|(id, _)| !flies(**id)) {
            let covered = after.get(id).is_some_and(|new| new.offstage);
            let highest = after.get(&seen.parent).filter(|parent| !parent.offstage);
            let (pose, group) = if covered {
                let Some(&(_, group)) = started.last().filter(|_| highest.is_some()) else {
                    continue;
                };
                (Pose::STILL, group)
            } else if let Some(transition) = seen.transition {
                (
                    transition.leave,
                    self.start(transition.timing.once(), started),
                )
            } else if let Some(curve) = highest.and_then(|parent| parent.animate) {
                (Pose::FADED, self.start(curve.once(), started))
            } else {
                continue;
            };
            let inside = |place: &usize| {
                !own.iter().any(|range| {
                    **range != seen.marks
                        && range.start >= seen.marks.start
                        && range.end <= seen.marks.end
                        && range.contains(place)
                })
            };
            let kept = seen.marks.clone().filter(inside);
            self.ghosts.push(Ghost {
                marks: kept.filter_map(|place| marks.get(place)).cloned().collect(),
                pose,
                area: seen.area,
                below: covered,
                group,
            });
        }
    }

    fn start(&mut self, timing: Timing, started: &mut Started) -> u32 {
        if let Some(&(_, group)) = started.iter().find(|(known, _)| *known == timing) {
            return group;
        }
        self.next_group = self.next_group.wrapping_add(1);
        let group = Group::new(timing);
        self.groups.insert(self.next_group, group);
        started.push((timing, self.next_group));
        self.next_group
    }

    pub fn ghost_marks(&self, below: bool, scale: f32) -> Vec<Mark> {
        let ghosts = self.ghosts.iter().filter(|ghost| ghost.below == below);
        ghosts
            .flat_map(|ghost| {
                let progress = self.groups.get(&ghost.group).map_or(1.0, Group::amount);
                ghost.marks(progress, scale)
            })
            .collect()
    }
}

impl Ghost {
    fn marks(&self, progress: f32, scale: f32) -> Vec<Mark> {
        let pose = &self.pose;
        let away = pose.away(self.area.size, progress);
        let middle = Point {
            x: (self.area.origin.x + self.area.size.width / 2.0) * scale,
            y: (self.area.origin.y + self.area.size.height / 2.0) * scale,
        };
        let change = Change {
            zoom: between(1.0, pose.zoom, progress).max(0.0),
            middle,
            across: round(away.x * scale),
            down: round(away.y * scale),
            scale,
        };
        let opacity = between(1.0, pose.opacity, progress).clamp(0.0, 1.0);
        let blur = (pose.blur * progress).max(0.0) * scale;
        let share = if blur > 0.0 { 1.0 } else { opacity };
        let marks = self.marks.iter().map(|mark| change.mark(mark, share));
        if blur > 0.0 {
            let effects = Effects {
                blur,
                ..Effects::NONE
            };
            return softened(marks.collect(), effects, opacity);
        }
        marks.collect()
    }
}

fn softened(marks: Vec<Mark>, effects: Effects, opacity: f32) -> Vec<Mark> {
    let reach = blur_reach(effects.blur);
    let covered = marks
        .iter()
        .fold(PixelRect::default(), |all, mark| all.union(mark.visible));
    let visible = covered.shrink(-reach);
    let finish = Finish {
        effects,
        blending: Blending::Normal,
        bend: None,
    };
    let open = Mark {
        visible,
        ..Mark::bare(Shape::Open { reach })
    };
    let white = Rgba::from_hex(0xFFFF_FFFF);
    let close = Mark {
        visible,
        color: faded(white, opacity),
        ..Mark::bare(Shape::Close(finish))
    };
    let mut all = Vec::with_capacity(marks.len() + 2);
    all.push(open);
    all.extend(marks);
    all.push(close);
    all
}

fn faded(color: Rgba, opacity: f32) -> Rgba {
    let alpha = ceil(f32::from(color.alpha) * opacity);
    Rgba {
        alpha: u8::try_from(alpha).unwrap_or(u8::MAX),
        ..color
    }
}

struct Change {
    zoom: f32,
    middle: Point,
    across: i32,
    down: i32,
    scale: f32,
}

impl Change {
    fn point(&self, point: Point) -> Point {
        Point {
            x: self.middle.x + (point.x - self.middle.x) * self.zoom + to_f32(self.across),
            y: self.middle.y + (point.y - self.middle.y) * self.zoom + to_f32(self.down),
        }
    }

    fn area(&self, area: PixelRect) -> PixelRect {
        if (self.zoom - 1.0).abs() < f32::EPSILON {
            return area.translate(self.across, self.down);
        }
        let corner = |x: i32, y: i32| {
            let point = self.point(Point {
                x: to_f32(x),
                y: to_f32(y),
            });
            (round(point.x), round(point.y))
        };
        let (left, top) = corner(area.left, area.top);
        let (right, bottom) = corner(area.right, area.bottom);
        PixelRect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn length(&self, length: i32) -> i32 {
        round(to_f32(length) * self.zoom)
    }

    fn shape(&self, shape: &Shape) -> Shape {
        match shape {
            Shape::Fill { corner } => Shape::Fill {
                corner: self.length(*corner),
            },
            Shape::Border { corner, width } => Shape::Border {
                corner: self.length(*corner),
                width: self.length(*width).max(1),
            },
            Shape::Shadow { corner, blur } => Shape::Shadow {
                corner: self.length(*corner),
                blur: self.length(*blur),
            },
            Shape::Frost { corner, blur } => Shape::Frost {
                corner: self.length(*corner),
                blur: self.length(*blur),
            },
            Shape::Glyphs { origin, glyphs } => {
                let moved = self.point(Point {
                    x: origin.x * self.scale,
                    y: origin.y * self.scale,
                });
                Shape::Glyphs {
                    origin: Point {
                        x: moved.x / self.scale,
                        y: moved.y / self.scale,
                    },
                    glyphs: glyphs.iter().map(|glyph| glyph.zoomed(self.zoom)).collect(),
                }
            }
            Shape::Path(path) => Shape::Path(path.map(|point| self.point(point))),
            Shape::Close(Finish {
                effects,
                blending,
                bend: Some(back),
            }) => {
                let change =
                    Matrix::shift(self.point(Point::default())).after(&Matrix::zoom(self.zoom));
                Shape::Close(Finish {
                    effects: *effects,
                    blending: *blending,
                    bend: Some(Box::new(back.seen_from(&change).unwrap_or(**back))),
                })
            }
            Shape::Open { .. } | Shape::Cut | Shape::Close(_) => shape.clone(),
        }
    }

    fn mark(&self, mark: &Mark, opacity: f32) -> Mark {
        let color = if matches!(
            mark.shape,
            Shape::Open { .. } | Shape::Cut | Shape::Close(_)
        ) {
            mark.color
        } else {
            faded(mark.color, opacity)
        };
        Mark {
            shape: self.shape(&mark.shape),
            area: self.area(mark.area),
            visible: self.area(mark.visible),
            color,
            pattern: mark
                .pattern
                .as_ref()
                .map(|pattern| pattern.map(|point| self.point(point), self.zoom)),
            clip: mark.clip.map(|clip| Clip {
                area: self.area(clip.area),
                corner: self.length(clip.corner),
                ..clip
            }),
        }
    }
}
