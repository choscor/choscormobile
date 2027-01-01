use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::mem::Discriminant;
use core::ops::Range;

use crate::color::Rgba;
use crate::effect::Effects;
use crate::geometry::{Point, Size};
use crate::num::{ceil, round, to_f32};
use crate::scene::{Clip, Mark, Shape};
use crate::view::Kind;

const LONGEST: u32 = 10_000;
const CLOSE: f32 = 0.0005;
const BEZIER_STEPS: u32 = 16;
const SMALL: f32 = 0.85;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Bezier { points: [f32; 4], milliseconds: u32 },
    Spring { stiffness: f32, damping: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Still,
    Faded,
    Leading,
    Trailing,
    Top,
    Bottom,
    Small,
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
    pub pose: Pose,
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
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub parent: u64,
    pub kind: Discriminant<Kind>,
    pub shown: Look,
    pub target: Look,
    pub transition: Option<Transition>,
    pub animate: Option<Timing>,
    pub marks: Range<usize>,
    pub offstage: bool,
}

pub type Sight = BTreeMap<u64, Seen>;

struct Track {
    from: Look,
    group: u32,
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

struct Ghost {
    marks: Vec<Mark>,
    pose: Pose,
    size: Size,
    below: bool,
    group: u32,
}

#[derive(Default)]
pub struct Motion {
    tracks: BTreeMap<u64, Track>,
    groups: BTreeMap<u32, Group>,
    ghosts: Vec<Ghost>,
    next_group: u32,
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
        }
    }

    fn posed(mut self, pose: Pose) -> Self {
        let away = pose.away(self.size);
        self.shift = Point {
            x: self.shift.x + away.x,
            y: self.shift.y + away.y,
        };
        match pose {
            Pose::Faded => self.opacity = 0.0,
            Pose::Small => {
                self.opacity = 0.0;
                self.zoom *= SMALL;
            }
            Pose::Still | Pose::Leading | Pose::Trailing | Pose::Top | Pose::Bottom => {}
        }
        self
    }
}

impl Pose {
    const fn away(self, size: Size) -> Point {
        match self {
            Self::Leading => Point {
                x: -size.width,
                y: 0.0,
            },
            Self::Trailing => Point {
                x: size.width,
                y: 0.0,
            },
            Self::Top => Point {
                x: 0.0,
                y: -size.height,
            },
            Self::Bottom => Point {
                x: 0.0,
                y: size.height,
            },
            Self::Still | Self::Faded | Self::Small => Point { x: 0.0, y: 0.0 },
        }
    }
}

impl Timing {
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

impl Motion {
    pub fn is_idle(&self) -> bool {
        self.groups.is_empty()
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
    }

    pub fn change(&mut self, before: &Sight, marks: &[Mark], after: &Sight) {
        let mut started = Vec::new();
        let mut tracks = BTreeMap::new();
        for (&id, seen) in after.iter().filter(|(_, seen)| !seen.offstage) {
            let old = before.get(&id);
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
                    Some(transition) => {
                        (seen.target.posed(transition.pose), Some(transition.timing))
                    }
                    None if before.contains_key(&seen.parent) => {
                        (seen.target.posed(Pose::Faded), seen.animate)
                    }
                    None => continue,
                },
            };
            if let Some(curve) = curve.filter(|_| old.is_none() || from != seen.target) {
                let group = self.start(curve, &mut started);
                tracks.insert(id, Track { from, group });
            }
        }
        self.tracks = tracks;
        self.hold_in_place(before, after);
        self.leave_ghosts(before, marks, after, &mut started);
        let used = |id: &u32| {
            self.tracks.values().any(|track| track.group == *id)
                || self.ghosts.iter().any(|ghost| ghost.group == *id)
        };
        let groups: Vec<u32> = self.groups.keys().copied().filter(used).collect();
        self.groups.retain(|id, _| groups.contains(id));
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
        started: &mut Vec<(Timing, u32)>,
    ) {
        let gone = |id: &u64, seen: &Seen| {
            !seen.offstage
                && after
                    .get(id)
                    .is_none_or(|new| new.offstage || new.kind != seen.kind)
        };
        let removed: Vec<(&u64, &Seen)> =
            before.iter().filter(|(id, seen)| gone(id, seen)).collect();
        let own: Vec<&Range<usize>> = removed
            .iter()
            .filter(|(_, seen)| seen.transition.is_some())
            .map(|(_, seen)| &seen.marks)
            .collect();
        for (id, seen) in removed {
            let covered = after.get(id).is_some_and(|new| new.offstage);
            let highest = after.get(&seen.parent).filter(|parent| !parent.offstage);
            let (pose, group) = if covered {
                let Some(&(_, group)) = started.last().filter(|_| highest.is_some()) else {
                    continue;
                };
                (Pose::Still, group)
            } else if let Some(transition) = seen.transition {
                (transition.pose, self.start(transition.timing, started))
            } else if let Some(curve) = highest.and_then(|parent| parent.animate) {
                (Pose::Faded, self.start(curve, started))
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
                size: seen.target.size,
                below: covered,
                group,
            });
        }
    }

    fn start(&mut self, timing: Timing, started: &mut Vec<(Timing, u32)>) -> u32 {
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
                let away = ghost.pose.away(ghost.size);
                let shift = Point {
                    x: away.x * progress,
                    y: away.y * progress,
                };
                let fades = matches!(ghost.pose, Pose::Faded | Pose::Small);
                let opacity = if fades {
                    (1.0 - progress).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                ghost
                    .marks
                    .iter()
                    .map(move |mark| moved(mark, shift, opacity, scale))
            })
            .collect()
    }
}

fn moved(mark: &Mark, by: Point, opacity: f32, scale: f32) -> Mark {
    let (across, down) = (round(by.x * scale), round(by.y * scale));
    let slide = |point: Point| Point {
        x: point.x + to_f32(across),
        y: point.y + to_f32(down),
    };
    let shape = match &mark.shape {
        Shape::Glyphs { origin, glyphs } => Shape::Glyphs {
            origin: Point {
                x: origin.x + to_f32(across) / scale,
                y: origin.y + to_f32(down) / scale,
            },
            glyphs: glyphs.clone(),
        },
        Shape::Path(path) => Shape::Path(path.map(slide)),
        shape => shape.clone(),
    };
    let opacity = if matches!(mark.shape, Shape::Close(_)) {
        1.0
    } else {
        opacity
    };
    let alpha = ceil(f32::from(mark.color.alpha) * opacity);
    Mark {
        shape,
        area: mark.area.translate(across, down),
        visible: mark.visible.translate(across, down),
        color: Rgba {
            alpha: u8::try_from(alpha).unwrap_or(u8::MAX),
            ..mark.color
        },
        pattern: mark
            .pattern
            .as_ref()
            .map(|pattern| pattern.moved(to_f32(across), to_f32(down))),
        clip: mark.clip.map(|clip| Clip {
            area: clip.area.translate(across, down),
            ..clip
        }),
    }
}
