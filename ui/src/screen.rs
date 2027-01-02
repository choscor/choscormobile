use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;

use crate::canvas::Canvas;
use crate::color::Theme;
use crate::comfort::Comfort;
use crate::frame::fill_frames;
use crate::geometry::{Insets, PixelRect, Point, Rect, Size};
use crate::keyboard::{Board, Press as Stroke, Script};
use crate::layout::{FURTHEST_PULL, Focus, Layout};
use crate::motion::Motion;
use crate::num::round;
use crate::picture::Picture;
use crate::scene::{Edges, Scene, Target, Use};
use crate::spoken::{Speech, Spoken};
use crate::telex;
use crate::text::Typesetter;
use crate::view::{Axis, Field, Jump, JumpTo, Key, Kind, Snap, TouchUse, View};
use crate::wire::FIRST_SYSTEM_KEY;
use crate::words::Language;

mod ring;
mod select;

const SLOP: f32 = 8.0;
const HOLD_TIME: u32 = 500;
const SEEN_SHARE: f32 = 0.5;
const TAP_PAUSE: u32 = 300;
const TAP_SPREAD: f32 = 30.0;
const REFRESH_PULL: f32 = 60.0;
const RETURN: f32 = 0.985;
const LONGEST_RETURN: u32 = 1000;
const GLIDE_TIME: u32 = 350;
const SMALLEST_TEXT: f32 = 0.5;
const LARGEST_TEXT: f32 = 4.0;
const SLOWDOWN: f32 = 0.997;
const COAST_REACH: f32 = 330.0;
const SLOWEST: f32 = 0.02;
const LONGEST_STEP: u32 = 64;
const STALE_MOVE: u32 = 60;
const LONGEST_TEXT: usize = 100_000;
const LARGEST_RENDER: f32 = 4_000_000.0;
const FIELD_MARGIN: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Down(Point),
    Move(Point),
    Up(Point),
    Second(Point),
    SecondUp,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Began,
    Moved,
    Ended,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Tap(Key, u8, Point),
    Hold(Key),
    Refresh(Key),
    Measured(Key, Rect),
    Visible(Key, bool),
    Heard(Key, bool),
    Scrolled {
        key: Key,
        offset: f32,
        furthest: f32,
        pace: Pace,
    },
    Press(Key, bool),
    Drag {
        key: Key,
        phase: Press,
        at: Point,
        size: Size,
        speed: Point,
    },
    Pinch {
        key: Key,
        phase: Press,
        from: [Point; 2],
        to: [Point; 2],
    },
    Text(Key, String),
    Submit(Key),
    Focus(Key, bool),
    Adjust(Key, bool),
    Rows {
        key: Key,
        offset: f32,
        viewport: f32,
        sizes: Vec<f32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Pace {
    Still = 0,
    Dragged = 1,
    Coasting = 2,
    Gliding = 3,
}

#[derive(Clone, Copy)]
struct Held {
    start: Point,
    last: Point,
    target: Option<Target>,
    pressed: bool,
    drag: Option<Target>,
    scroll: Option<Target>,
    hold: Option<Key>,
    pinch: Option<Pinch>,
    grip: Option<Key>,
    writing: Option<Key>,
    word: Option<(usize, usize)>,
    had_menu: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clip {
    Copy(String),
    Paste,
}

#[derive(Clone, Copy)]
struct Pinch {
    target: Target,
    from: [Point; 2],
    to: [Point; 2],
}

struct Tapped {
    key: Key,
    at: Point,
    count: u8,
    age: u32,
}

#[derive(Clone, Copy)]
struct Coast {
    key: Key,
    speed: f32,
}

pub struct Screen {
    size: Size,
    scale: f32,
    theme: Theme,
    view: View,
    scene: Scene,
    type_setter: Typesetter,
    canvas: Canvas,
    held: Option<Held>,
    scrolled: BTreeMap<Key, f32>,
    speed: f32,
    since_move: u32,
    coast: Option<Coast>,
    focus: Option<Focus>,
    board: Option<Board>,
    telex: bool,
    insets: Insets,
    damage: PixelRect,
    reported: BTreeMap<Key, Report>,
    motion: Motion,
    has_shown: bool,
    flick: Point,
    held_for: u32,
    tapped: Option<Tapped>,
    waiting: Vec<Event>,
    pulled: Option<Key>,
    pictures: BTreeMap<String, Picture>,
    frames: BTreeMap<String, View>,
    measured: BTreeMap<Key, Rect>,
    watched: BTreeSet<Key>,
    heard: Option<Key>,
    ring: Option<Key>,
    tracked: BTreeMap<Key, (f32, f32, Pace)>,
    jumps: BTreeMap<Key, u32>,
    wishes: BTreeMap<Key, bool>,
    glide: Option<Glide>,
    text_scale: f32,
    comfort: Comfort,
    language: Language,
    picked: Option<Focus>,
    focus_before_tap: Option<Focus>,
    has_menu: bool,
    clips: Vec<Clip>,
}

#[derive(Clone, Copy)]
struct Glide {
    key: Key,
    from: f32,
    to: f32,
    elapsed: u32,
}

#[derive(PartialEq)]
struct Report {
    step: i32,
    viewport: f32,
    sizes: Vec<f32>,
}

struct Anchor {
    key: Key,
    name: u32,
    hidden: f32,
}

impl Axis {
    pub const fn along(self, point: Point) -> f32 {
        match self {
            Self::Across => point.x,
            Self::Down => point.y,
        }
    }
}

impl Screen {
    pub fn new(size: Size, scale: f32, theme: Theme) -> Self {
        let mut screen = Self {
            size,
            scale,
            theme,
            view: View::new(Kind::Spacer, Vec::new()),
            scene: Scene::default(),
            type_setter: Typesetter::new(scale),
            canvas: Canvas::new(round(size.width * scale), round(size.height * scale)),
            held: None,
            scrolled: BTreeMap::new(),
            speed: 0.0,
            since_move: 0,
            coast: None,
            focus: None,
            board: None,
            telex: false,
            insets: Insets::default(),
            damage: PixelRect::default(),
            reported: BTreeMap::new(),
            motion: Motion::default(),
            has_shown: false,
            flick: Point::default(),
            held_for: 0,
            tapped: None,
            waiting: Vec::new(),
            pulled: None,
            pictures: BTreeMap::new(),
            frames: BTreeMap::new(),
            measured: BTreeMap::new(),
            watched: BTreeSet::new(),
            heard: None,
            ring: None,
            tracked: BTreeMap::new(),
            jumps: BTreeMap::new(),
            wishes: BTreeMap::new(),
            glide: None,
            text_scale: 1.0,
            comfort: Comfort::NONE,
            language: Language::default(),
            picked: None,
            focus_before_tap: None,
            has_menu: false,
            clips: Vec::new(),
        };
        screen.refresh();
        screen
    }

    pub fn add_picture(&mut self, name: &str, picture: Picture) {
        self.pictures.insert(name.into(), picture);
    }

    pub fn change_picture(&mut self, name: &str, picture: Picture) {
        self.add_picture(name, picture);
        self.refresh();
    }

    #[must_use]
    pub fn render(&self, view: View, size: Size) -> Option<Picture> {
        let area = size.width * size.height * self.scale * self.scale;
        if !(1.0..=LARGEST_RENDER).contains(&area) {
            return None;
        }
        let mut other = Self::new(size, self.scale, self.theme);
        other.pictures.clone_from(&self.pictures);
        other.text_scale = self.text_scale;
        other.comfort = self.comfort;
        other.show(view);
        Some(Picture::drawn(&other.canvas))
    }

    pub fn remove_picture(&mut self, name: &str) {
        self.pictures.remove(name);
    }

    pub fn add_frame(&mut self, name: &str, view: View) {
        self.frames.insert(name.into(), view);
        self.change_frames();
    }

    pub fn remove_frame(&mut self, name: &str) {
        if self.frames.remove(name).is_some() {
            self.change_frames();
        }
    }

    fn change_frames(&mut self) {
        let frames = &self.frames;
        if fill_frames(&mut self.view, &|name| frames.get(name)) {
            self.view.forget_sizes();
            self.refresh();
        }
    }

    pub const fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn is_moving(&self) -> bool {
        self.coast.is_some()
            || self.pulled.is_some()
            || self.glide.is_some()
            || !self.motion.is_idle()
            || self
                .held
                .is_some_and(|held| held.hold.is_some() || held.writing.is_some())
    }

    pub fn spoken(&self) -> Vec<Spoken> {
        let mut scene = Scene {
            spoken: Some(Speech::default()),
            edges: self.edges(),
            ..Scene::default()
        };
        self.layout().add(&self.view, scene.edges.safe, &mut scene);
        scene.spoken.map_or_default(Speech::into_items)
    }

    pub fn activate(&mut self, key: Key) -> Vec<Event> {
        let mut events = Vec::new();
        let target = self.scene.target(key).copied();
        match target.map(|target| target.wants) {
            Some(Use::Touch(uses)) if uses.includes(TouchUse::TAPS) => {
                let middle = target.map_or_else(Point::default, |target| Point {
                    x: target.area.size.width / 2.0,
                    y: target.area.size.height / 2.0,
                });
                events.push(Event::Tap(key, 1, middle));
            }
            Some(Use::Field) => {
                let end = find_field(&mut self.view, key).map_or(0, |field| field.text.len());
                self.open_field(key, end, &mut events);
                self.refresh();
            }
            _ => {}
        }
        events
    }

    pub fn adjust(&self, key: Key, up: bool) -> Vec<Event> {
        let wants = self.scene.target(key).map(|target| target.wants);
        let adjusts = matches!(wants, Some(Use::Touch(uses)) if uses.includes(TouchUse::ADJUSTS));
        adjusts
            .then_some(Event::Adjust(key, up))
            .into_iter()
            .collect()
    }

    pub fn listen(&mut self, key: Option<Key>) -> Vec<Event> {
        let before = core::mem::replace(&mut self.heard, key);
        if before == key {
            return Vec::new();
        }
        let left = before.map(|key| Event::Heard(key, false));
        let came = key.map(|key| Event::Heard(key, true));
        left.into_iter().chain(came).collect()
    }

    pub const fn is_typing(&self) -> bool {
        self.focus.is_some()
    }

    pub fn take_damage(&mut self) -> PixelRect {
        core::mem::take(&mut self.damage)
    }

    pub fn show(&mut self, mut view: View) {
        fill_frames(&mut view, &|name| self.frames.get(name));
        let anchors = self.anchors();
        let moves =
            self.has_shown && (view.can_move() || self.view.can_move() || !self.motion.is_idle());
        self.has_shown = true;
        let before = moves.then(|| {
            self.layout()
                .scene(&self.view, self.edges(), self.size, true)
        });
        self.view = view;
        let mut keys = BTreeSet::new();
        collect_keys(&self.view, &mut keys);
        self.scrolled.retain(|key, _| keys.contains(key));
        self.reported.retain(|key, _| keys.contains(key));
        self.measured.retain(|key, _| keys.contains(key));
        self.watched.retain(|key| keys.contains(key));
        self.heard = self.heard.filter(|key| keys.contains(key));
        self.ring = self.ring.filter(|key| keys.contains(key));
        self.tracked.retain(|key, _| keys.contains(key));
        self.jumps.retain(|key, _| keys.contains(key));
        self.restore(&anchors);
        if let Some(focus) = self.focus {
            if let Some(field) = find_field(&mut self.view, focus.key) {
                let fit = |place| field.text.floor_char_boundary(place);
                self.focus = Some(Focus {
                    caret: fit(focus.caret),
                    anchor: fit(focus.anchor),
                    ..focus
                });
            } else {
                self.focus = None;
                self.board = None;
            }
        }
        if let Some(Scene {
            marks,
            sight: Some(before),
            ..
        }) = before
        {
            let after = self
                .layout()
                .scene(&self.view, self.edges(), self.size, true);
            self.motion
                .change(&before, &marks, &after.sight.unwrap_or_default());
        }
        self.refresh();
        if self.jump() {
            self.refresh();
        }
        self.follow_focus();
    }

    pub fn advance(&mut self, milliseconds: u32) {
        self.since_move = self.since_move.saturating_add(milliseconds);
        self.wait(milliseconds);
        self.hold_writing();
        let animates = !self.motion.is_idle();
        self.motion.advance(milliseconds);
        let returns = self.spring_back(milliseconds) | self.glide(milliseconds);
        let Some(Coast { key, mut speed }) = self.coast else {
            if animates || returns {
                self.refresh();
            }
            return;
        };
        let furthest = self.furthest(key);
        let before = self.scrolled.get(&key).copied().unwrap_or(0.0);
        let mut moved = before;
        for _ in 0..milliseconds.min(LONGEST_STEP) {
            moved += speed;
            speed *= SLOWDOWN;
        }
        let stopped = moved <= 0.0 || moved >= furthest || speed.abs() < SLOWEST;
        self.coast = (!stopped).then_some(Coast { key, speed });
        self.scrolled.insert(key, moved.clamp(0.0, furthest));
        self.refresh();
    }

    fn spring_back(&mut self, milliseconds: u32) -> bool {
        let Some(key) = self.pulled else { return false };
        let offset = self.scrolled.entry(key).or_insert(0.0);
        for _ in 0..milliseconds.min(LONGEST_RETURN) {
            *offset *= RETURN;
        }
        if *offset > -0.5 {
            *offset = offset.max(0.0);
            self.pulled = None;
        }
        true
    }

    fn hold_writing(&mut self) {
        let Some(mut held) = self.held else { return };
        if held.hold.is_some() || self.held_for < HOLD_TIME {
            return;
        }
        if let Some(key) = held.writing.take() {
            let mut events = Vec::new();
            release(&held, Press::Cancelled, Point::default(), &mut events);
            held.target = None;
            held.pressed = false;
            held.word = self.choose_word(key, held.last);
            self.waiting.extend(events);
            self.held = Some(held);
            self.refresh();
        }
    }

    fn wait(&mut self, milliseconds: u32) {
        if let Some(tapped) = &mut self.tapped {
            tapped.age = tapped.age.saturating_add(milliseconds);
        }
        self.held_for = self.held_for.saturating_add(milliseconds);
        if let Some(held) = &mut self.held
            && self.held_for >= HOLD_TIME
            && let Some(key) = held.hold.take()
        {
            release(held, Press::Cancelled, Point::default(), &mut self.waiting);
            held.target = None;
            let target = self.scene.target(key).copied();
            held.drag = target.filter(|target| target.takes(TouchUse::LIFTS));
            if let Some(target) = held.drag {
                let began = target.drag(Press::Began, held.last, Point::default());
                self.waiting.push(began);
            }
            if target.is_some_and(|target| target.takes(TouchUse::HOLDS)) {
                self.waiting.push(Event::Hold(key));
            }
        }
    }

    pub fn touch(&mut self, touch: Touch) -> Vec<Event> {
        let mut events = Vec::new();
        match touch {
            Touch::Down(point) => self.touch_down(point, &mut events),
            Touch::Move(point) => self.touch_move(point, &mut events),
            Touch::Up(point) => {
                self.touch_move(point, &mut events);
                self.touch_up(point, &mut events);
            }
            Touch::Second(point) => self.touch_second(point, &mut events),
            Touch::SecondUp => {
                if let Some(held) = &mut self.held
                    && let Some(pinch) = held.pinch.take()
                {
                    events.push(pinch.event(Press::Ended));
                }
            }
            Touch::Cancel => self.let_go(&mut events),
        }
        self.refresh();
        events
    }

    pub const fn set_telex(&mut self, telex: bool) {
        self.telex = telex;
    }

    pub fn type_key(&mut self, stroke: &Stroke) -> Vec<Event> {
        let mut events = Vec::new();
        self.edit(stroke, &mut events);
        self.refresh();
        events
    }

    pub fn take_reports(&mut self) -> Vec<Event> {
        let mut events = core::mem::take(&mut self.waiting);
        for (key, axis, area) in self.reporting() {
            let layout = self.layout();
            let sizes = layout
                .rows(&self.view, key, area)
                .into_iter()
                .map(|(_, size)| size);
            let sizes: Vec<f32> = sizes.collect();
            let viewport = axis.along(Point {
                x: area.width,
                y: area.height,
            });
            let offset = self.scrolled.get(&key).copied().unwrap_or(0.0);
            let step = round(offset * 4.0 / viewport.max(1.0));
            let report = Report {
                step,
                viewport,
                sizes: sizes.clone(),
            };
            if self.reported.get(&key) != Some(&report) {
                self.reported.insert(key, report);
                events.push(Event::Rows {
                    key,
                    offset,
                    viewport,
                    sizes,
                });
            }
        }
        self.report_places(&mut events);
        events
    }

    fn report_visible(&mut self, events: &mut Vec<Event>) {
        let is_seen = |target: &&Target| {
            let Target { area, visible, .. } = target;
            let whole = area.size.width * area.size.height;
            let shown = visible.size.width * visible.size.height;
            target.takes(TouchUse::WATCHES) && shown > 0.0 && shown >= whole * SEEN_SHARE
        };
        let seen = self.scene.targets.iter().filter(is_seen);
        let seen: BTreeSet<Key> = seen.map(|target| target.key).collect();
        let came = seen.difference(&self.watched);
        events.extend(came.map(|&key| Event::Visible(key, true)));
        let went = self.watched.difference(&seen);
        events.extend(went.map(|&key| Event::Visible(key, false)));
        self.watched = seen;
    }

    fn report_places(&mut self, events: &mut Vec<Event>) {
        self.report_visible(events);
        for target in &self.scene.targets {
            let key = target.key;
            match target.wants {
                Use::Touch(uses)
                    if uses.includes(TouchUse::MEASURES)
                        && self.measured.get(&key) != Some(&target.area) =>
                {
                    self.measured.insert(key, target.area);
                    events.push(Event::Measured(key, target.area));
                }
                Use::Scroll { furthest, uses, .. } if uses.includes(TouchUse::TRACKS) => {
                    let offset = self.scrolled.get(&key).copied().unwrap_or(0.0);
                    let pace = self.pace(key);
                    if self.tracked.get(&key) != Some(&(offset, furthest, pace)) {
                        self.tracked.insert(key, (offset, furthest, pace));
                        events.push(Event::Scrolled {
                            key,
                            offset,
                            furthest,
                            pace,
                        });
                    }
                }
                Use::Touch(_) | Use::Scroll { .. } | Use::Field => {}
            }
        }
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.refresh();
    }

    pub fn set_text_percent(&mut self, percent: u16) {
        self.set_text_scale(f32::from(percent) / 100.0);
    }

    pub fn set_text_scale(&mut self, text_scale: f32) {
        self.text_scale = text_scale.clamp(SMALLEST_TEXT, LARGEST_TEXT);
        self.view.forget_sizes();
        self.refresh();
    }

    pub fn set_comfort(&mut self, comfort: Comfort) {
        self.comfort = comfort;
        self.motion = Motion::new(comfort);
        self.view.forget_sizes();
        self.refresh();
    }

    pub fn set_language(&mut self, language: Language) {
        self.language = language;
        self.refresh();
    }

    pub const fn language(&self) -> Language {
        self.language
    }

    pub const fn comfort(&self) -> Comfort {
        self.comfort
    }

    pub fn resize(&mut self, size: Size) {
        self.size = size;
        self.canvas = Canvas::new(
            round(size.width * self.scale),
            round(size.height * self.scale),
        );
        self.let_go(&mut Vec::new());
        self.motion = Motion::new(self.comfort);
        self.scene = Scene::default();
        self.refresh();
        self.damage = self.canvas.bounds();
    }

    pub fn set_insets(&mut self, insets: Insets) {
        self.insets = insets;
        self.refresh();
    }

    pub const fn insets(&self) -> Insets {
        self.insets
    }

    pub const fn size(&self) -> Size {
        self.size
    }

    pub const fn theme(&self) -> Theme {
        self.theme
    }

    pub const fn scale(&self) -> f32 {
        self.scale
    }

    pub const fn text_scale(&self) -> f32 {
        self.text_scale
    }

    fn jump(&mut self) -> bool {
        let mut jumped = false;
        let mut jumps = Vec::new();
        collect_jumps(&self.view, &mut jumps);
        for (key, axis, jump) in jumps {
            let Some(target) = self.scene.target(key).copied() else {
                continue;
            };
            if self.jumps.insert(key, jump.number) == Some(jump.number) {
                continue;
            }
            let viewport = target.area.size;
            let to = match jump.to {
                JumpTo::Offset(offset) => offset,
                JumpTo::Child { name, share } => {
                    let layout = Layout {
                        seek: Some(name),
                        ..self.layout()
                    };
                    let scene = layout.scene(&self.view, self.edges(), self.size, false);
                    let Some(found) = scene.landmark else {
                        continue;
                    };
                    let length = |size: Size| {
                        axis.along(Point {
                            x: size.width,
                            y: size.height,
                        })
                    };
                    let now = self.scrolled.get(&key).copied().unwrap_or(0.0);
                    let hidden = axis.along(found.origin) - axis.along(target.area.origin);
                    let is_mirrored = matches!(
                        target.wants,
                        Use::Scroll {
                            is_mirrored: true,
                            ..
                        }
                    );
                    let hidden = if is_mirrored {
                        length(viewport) - length(found.size) - hidden
                    } else {
                        hidden
                    };
                    now + hidden - (length(viewport) - length(found.size)) * share
                }
            };
            self.coast = None;
            let from = self.scrolled.get(&key).copied().unwrap_or(0.0);
            let to = to.max(0.0);
            if jump.glides {
                self.glide = Some(Glide {
                    key,
                    from,
                    to,
                    elapsed: 0,
                });
            } else {
                self.scrolled.insert(key, to);
            }
            jumped = true;
        }
        jumped
    }

    fn snap(&self, key: Key, speed: f32) -> Option<f32> {
        let target = self.scene.target(key)?;
        let Use::Scroll { axis, furthest, .. } = target.wants else {
            return None;
        };
        let (snap, gap) = find_snap(&self.view, key)?;
        let now = self.scrolled.get(&key).copied().unwrap_or(0.0);
        let heading = now + speed * COAST_REACH;
        let viewport = axis.along(Point {
            x: target.area.size.width,
            y: target.area.size.height,
        });
        let to = match snap {
            Snap::Free => return None,
            Snap::Pages => {
                let step = speed * COAST_REACH / viewport.max(1.0);
                let page = now / viewport.max(1.0);
                let step = step.clamp(-0.5, 0.5);
                crate::num::to_f32(round(page + step)) * viewport
            }
            Snap::Views => {
                let layout = self.layout();
                let rows = layout.rows(&self.view, key, target.area.size);
                let mut start = 0.0;
                let mut best = 0.0_f32;
                for (_, size) in rows {
                    if (start - heading).abs() < (best - heading).abs() {
                        best = start;
                    }
                    start += size + gap;
                }
                best
            }
        };
        Some(to.clamp(0.0, furthest))
    }

    fn glide(&mut self, milliseconds: u32) -> bool {
        let Some(mut glide) = self.glide else {
            return false;
        };
        glide.elapsed = glide.elapsed.saturating_add(milliseconds).min(GLIDE_TIME);
        let share = |whole: u32| crate::num::to_f32(i32::try_from(whole).unwrap_or(i32::MAX));
        let left = 1.0 - share(glide.elapsed) / share(GLIDE_TIME);
        let offset = glide.to + (glide.from - glide.to) * left * left * left;
        self.scrolled.insert(glide.key, offset);
        self.glide = (glide.elapsed < GLIDE_TIME).then_some(glide);
        true
    }

    fn reporting(&self) -> Vec<(Key, Axis, Size)> {
        let targets = self.scene.targets.iter();
        targets
            .filter_map(|target| match target.wants {
                Use::Scroll { axis, uses, .. } if uses.includes(TouchUse::REPORTS) => {
                    Some((target.key, axis, target.area.size))
                }
                _ => None,
            })
            .collect()
    }

    fn anchors(&self) -> Vec<Anchor> {
        let layout = self.layout();
        let find = |(key, _, area)| {
            let offset = self
                .scrolled
                .get(&key)
                .copied()
                .filter(|&offset| offset > 0.0)?;
            let mut start = 0.0;
            layout
                .rows(&self.view, key, area)
                .into_iter()
                .find_map(|(name, size)| {
                    let hidden = offset - start;
                    start += size;
                    name.filter(|_| start > offset)
                        .map(|name| Anchor { key, name, hidden })
                })
        };
        self.reporting().into_iter().filter_map(find).collect()
    }

    fn restore(&mut self, anchors: &[Anchor]) {
        for anchor in anchors {
            let area = self.scene.target(anchor.key).map(|target| target.area.size);
            let rows = self
                .layout()
                .rows(&self.view, anchor.key, area.unwrap_or_default());
            let place = rows.iter().position(|&(name, _)| name == Some(anchor.name));
            if let Some(place) = place {
                let before: f32 = rows.iter().take(place).map(|(_, size)| size).sum();
                self.scrolled
                    .insert(anchor.key, (before + anchor.hidden).max(0.0));
            }
        }
    }

    fn let_go(&mut self, events: &mut Vec<Event>) {
        if let Some(held) = self.held.take() {
            release(&held, Press::Cancelled, Point::default(), events);
            let scrolled = held.scroll.map(|target| target.key);
            self.pulled = scrolled.filter(|key| self.scrolled.get(key).is_some_and(|&at| at < 0.0));
        }
    }

    fn touch_down(&mut self, point: Point, events: &mut Vec<Event>) {
        self.let_go(events);
        self.move_ring(None, events);
        let was_moving = self.coast.take().is_some() | self.glide.take().is_some();
        self.speed = 0.0;
        self.flick = Point::default();
        self.since_move = 0;
        self.held_for = 0;
        let target = self.scene.touched(point).copied().filter(|_| !was_moving);
        let hold = self
            .scene
            .wanting(point, TouchUse::HOLDS.and(TouchUse::LIFTS));
        let is_grip = |target: &Target| Self::is_grip(target.key);
        let drag = target.filter(|target| target.takes(TouchUse::DRAGS) && !is_grip(target));
        let grip = target.filter(is_grip).map(|target| target.key);
        let had_menu = self.has_menu;
        self.focus_before_tap = self.focus;
        if target.is_none_or(|target| target.key.0 < FIRST_SYSTEM_KEY) {
            self.has_menu = false;
            self.picked = None;
        }
        let writing = self.writing_under(point);
        if let Some(target) = target.filter(|target| target.takes(TouchUse::PRESSES)) {
            events.push(Event::Press(target.key, true));
        }
        if let Some(target) = drag {
            events.push(target.drag(Press::Began, point, Point::default()));
        }
        self.held = Some(Held {
            start: point,
            last: point,
            target,
            pressed: target.is_some(),
            drag,
            scroll: None,
            hold: hold.map(|target| target.key).filter(|_| !was_moving),
            pinch: None,
            grip,
            writing: writing.filter(|_| !was_moving && grip.is_none()),
            word: None,
            had_menu,
        });
    }

    fn touch_second(&mut self, point: Point, events: &mut Vec<Event>) {
        let Some(mut held) = self.held else { return };
        if let Some(pinch) = &mut held.pinch {
            pinch.to = [held.last, point];
            events.push(pinch.event(Press::Moved));
        } else {
            let wants = |point| self.scene.wanting(point, TouchUse::PINCHES).copied();
            let Some(target) = wants(held.start).or_else(|| wants(point)) else {
                return;
            };
            release(&held, Press::Cancelled, Point::default(), events);
            let fingers = [held.last, point];
            let pinch = Pinch {
                target,
                from: fingers,
                to: fingers,
            };
            events.push(pinch.event(Press::Began));
            held = Held {
                target: None,
                pressed: false,
                drag: None,
                scroll: None,
                hold: None,
                writing: None,
                pinch: Some(pinch),
                ..held
            };
        }
        self.held = Some(held);
    }

    fn start_moving(&mut self, held: &mut Held, axis: Axis, events: &mut Vec<Event>) {
        let is_lifted = held
            .drag
            .is_some_and(|target| target.takes(TouchUse::LIFTS));
        if is_lifted && held.hold.is_none() {
            return;
        }
        held.hold = None;
        held.writing = None;
        if held.drag.is_some() {
            return;
        }
        let Some(&mover) = self.scene.mover(held.start, axis) else {
            return;
        };
        release(held, Press::Cancelled, Point::default(), events);
        held.target = None;
        held.pressed = false;
        if let Use::Scroll { uses, .. } = mover.wants {
            held.scroll = Some(mover);
            if uses.includes(TouchUse::CLOSES_BOARD) {
                self.blur(events);
            }
        } else {
            held.drag = Some(mover);
            events.push(mover.drag(Press::Began, held.start, Point::default()));
        }
    }

    fn touch_move(&mut self, point: Point, events: &mut Vec<Event>) {
        let Some(mut held) = self.held else { return };
        if let Some(pinch) = &mut held.pinch {
            if point != held.last {
                pinch.to[0] = point;
                events.push(pinch.event(Press::Moved));
                held.last = point;
                self.held = Some(held);
            }
            return;
        }
        if self.drag_choice(&held, point) {
            held.last = point;
            self.held = Some(held);
            return;
        }
        let moved = Point {
            x: point.x - held.start.x,
            y: point.y - held.start.y,
        };
        let axis = if moved.x.abs() > moved.y.abs() {
            Axis::Across
        } else {
            Axis::Down
        };
        if held.scroll.is_none() && axis.along(moved).abs() > SLOP {
            self.start_moving(&mut held, axis, events);
        }
        let elapsed = crate::num::to_f32(i32::try_from(self.since_move.max(1)).unwrap_or(1));
        if let Some(Target {
            key,
            wants:
                Use::Scroll {
                    axis,
                    furthest,
                    uses,
                    is_mirrored,
                },
            ..
        }) = held.scroll
        {
            let step = axis.along(held.last) - axis.along(point);
            let step = if is_mirrored { -step } else { step };
            let offset = self.scrolled.entry(key).or_insert(0.0);
            let refreshes = uses.includes(TouchUse::REFRESHES);
            let lowest = if refreshes { -FURTHEST_PULL } else { 0.0 };
            let eased = if *offset < 0.0 { step * 0.5 } else { step };
            *offset = (*offset + eased).clamp(lowest, furthest);
            if step.abs() > 0.0 {
                self.speed = f32::midpoint(self.speed, step / elapsed);
                self.since_move = 0;
            }
        } else if let Some(target) = held.drag.filter(|_| point != held.last) {
            let pace = |from: f32, to: f32| (to - from) * 1000.0 / elapsed;
            self.flick = Point {
                x: f32::midpoint(self.flick.x, pace(held.last.x, point.x)),
                y: f32::midpoint(self.flick.y, pace(held.last.y, point.y)),
            };
            self.since_move = 0;
            events.push(target.drag(Press::Moved, point, self.flick));
        }
        if let Some(target) = held.target {
            let inside = target.area.contains(point);
            if target.takes(TouchUse::PRESSES) && inside != held.pressed {
                events.push(Event::Press(target.key, inside));
            }
            held.pressed = inside;
        }
        held.last = point;
        self.held = Some(held);
    }

    fn count_tap(&mut self, key: Key, at: Point) -> u8 {
        let near = |before: Point| {
            (before.x - at.x).abs() < TAP_SPREAD && (before.y - at.y).abs() < TAP_SPREAD
        };
        let count = self
            .tapped
            .take()
            .filter(|last| last.key == key && last.age <= TAP_PAUSE && near(last.at))
            .map_or(1, |last| last.count.saturating_add(1));
        self.tapped = Some(Tapped {
            key,
            at,
            count,
            age: 0,
        });
        count
    }

    fn touch_up(&mut self, point: Point, events: &mut Vec<Event>) {
        let Some(held) = self.held.take() else { return };
        if let Some(pinch) = held.pinch {
            events.push(pinch.event(Press::Ended));
            return;
        }
        if held.grip.is_some() || held.word.is_some() {
            self.has_menu = true;
            return;
        }
        let is_recent = self.since_move < STALE_MOVE;
        if let Some(Target { key, .. }) = held.scroll {
            if let Some(&pull) = self.scrolled.get(&key)
                && pull < 0.0
            {
                self.pulled = Some(key);
                if pull <= -REFRESH_PULL {
                    events.push(Event::Refresh(key));
                }
            } else {
                let speed = if is_recent { self.speed } else { 0.0 };
                if let Some(to) = self.snap(key, speed) {
                    let from = self.scrolled.get(&key).copied().unwrap_or(0.0);
                    self.glide = Some(Glide {
                        key,
                        from,
                        to,
                        elapsed: 0,
                    });
                } else if speed.abs() > SLOWEST {
                    self.coast = Some(Coast { key, speed });
                }
            }
            return;
        }
        let flick = if is_recent {
            self.flick
        } else {
            Point::default()
        };
        release(&held, Press::Ended, flick, events);
        let Some(target) = held.target else {
            if held.drag.is_none() {
                self.blur(events);
            }
            return;
        };
        if !held.pressed {
            return;
        }
        match target.wants {
            Use::Field => {
                self.focus_field(&target, point, events);
                self.tap_field(&target, point, held.had_menu);
            }
            Use::Touch(_) if self.press_command(target.key, events) => {}
            Use::Touch(_) if target.key.0 >= FIRST_SYSTEM_KEY => {
                let stroke = self
                    .board
                    .as_mut()
                    .and_then(|board| board.press(target.key));
                match self.board.map(Board::script) {
                    Some(Script::Plain) => self.telex = false,
                    Some(Script::Telex) => self.telex = true,
                    Some(Script::Fixed) | None => {}
                }
                if let Some(stroke) = stroke {
                    self.edit(&stroke, events);
                }
            }
            Use::Touch(uses) if uses.includes(TouchUse::TAPS) => {
                let count = self.count_tap(target.key, point);
                events.push(Event::Tap(target.key, count, target.inside(point)));
                let others = self.scene.along(point, target.key);
                events
                    .extend(others.map(|other| Event::Tap(other.key, count, other.inside(point))));
            }
            Use::Touch(_) | Use::Scroll { .. } => {}
        }
    }

    fn focus_field(&mut self, target: &Target, point: Point, events: &mut Vec<Event>) {
        let key = target.key;
        let writing = self.scene.writings.iter().find(|one| one.key == key);
        let caret = writing.map_or(0, |writing| {
            writing.raw_place(writing.place_at(&self.type_setter, point))
        });
        self.open_field(key, caret, events);
        self.focus = Some(Focus::at(key, caret));
    }

    fn open_field(&mut self, key: Key, caret: usize, events: &mut Vec<Event>) {
        if self.focus.is_some_and(|focus| focus.key == key) {
            return;
        }
        self.blur(events);
        events.push(Event::Focus(key, true));
        self.board = find_field(&mut self.view, key).map(|field| {
            let before = field.text.get(..caret).unwrap_or_default();
            Board::new(field, before, self.telex)
        });
        self.focus = Some(Focus::at(key, caret));
        if let Some(target) = self.scene.target(key).copied() {
            self.reveal(&target);
        }
    }

    fn follow_focus(&mut self) {
        let mut wishes = BTreeMap::new();
        collect_wishes(&self.view, &mut wishes);
        let before = core::mem::replace(&mut self.wishes, wishes);
        let mut events = Vec::new();
        let changed: Vec<(Key, bool)> = self
            .wishes
            .iter()
            .filter(|&(key, wish)| before.get(key).copied().unwrap_or(false) != *wish)
            .map(|(&key, &wish)| (key, wish))
            .collect();
        for &(key, wish) in &changed {
            let is_field = find_field(&mut self.view, key).is_some();
            if !is_field {
                let has_ring = self.ring.and_then(|ring| self.ring_owner(ring)) == Some(key);
                if wish && !has_ring {
                    self.blur(&mut events);
                    self.move_ring(self.ring_inside(key), &mut events);
                } else if !wish && has_ring {
                    self.move_ring(None, &mut events);
                }
                continue;
            }
            let has_focus = self.focus.is_some_and(|focus| focus.key == key);
            if wish && !has_focus {
                let end = find_field(&mut self.view, key).map_or(0, |field| field.text.len());
                self.open_field(key, end, &mut events);
            } else if !wish && has_focus && !changed.iter().any(|&(_, wish)| wish) {
                self.blur(&mut events);
            }
        }
        if !events.is_empty() {
            self.waiting.extend(events);
            self.refresh();
        }
    }

    fn reveal(&mut self, target: &Target) {
        let bottom = target.area.origin.y + target.area.size.height + FIELD_MARGIN;
        let hidden = bottom - (self.size.height - self.insets.bottom - Board::HEIGHT);
        let middle = Point {
            x: target.area.origin.x + target.area.size.width * 0.5,
            y: target.visible.origin.y + target.visible.size.height * 0.5,
        };
        let scroll = self
            .scene
            .mover(middle, Axis::Down)
            .filter(|target| matches!(target.wants, Use::Scroll { .. }));
        if let (Some(target), true) = (scroll, hidden > 0.0) {
            *self.scrolled.entry(target.key).or_insert(0.0) += hidden;
        }
    }

    fn blur(&mut self, events: &mut Vec<Event>) {
        self.has_menu = false;
        if let Some(focus) = self.focus.take() {
            events.push(Event::Focus(focus.key, false));
        }
        self.board = None;
    }

    fn edit(&mut self, stroke: &Stroke, events: &mut Vec<Event>) {
        let Some(focus) = self.focus else {
            return;
        };
        self.has_menu = false;
        let key = focus.key;
        let (first, caret) = focus.range();
        let has_choice = first < caret;
        let Some(field) = find_field(&mut self.view, key) else {
            return;
        };
        let before = field.text.get(..caret).unwrap_or_default();
        let previous = before.char_indices().next_back().map_or(0, |(at, _)| at);
        let telex = self.telex && field.takes_words() && !has_choice;
        let word = telex.then(|| written(before, stroke)).flatten();
        let typed = match stroke {
            Stroke::Text(_) if let Some((_, word)) = &word => word.as_str(),
            Stroke::Text(text) => text.as_str(),
            Stroke::Return if field.multiline => "\n",
            Stroke::Return => {
                events.push(Event::Submit(key));
                self.blur(events);
                return;
            }
            Stroke::Left => {
                let to = if has_choice { first } else { previous };
                self.focus = Some(Focus::at(key, to));
                return;
            }
            Stroke::Right => {
                let after = field.text.get(caret..).unwrap_or_default();
                let step = after.chars().next().map_or(0, char::len_utf8);
                let step = if has_choice { 0 } else { step };
                self.focus = Some(Focus::at(key, caret + step));
                return;
            }
            Stroke::Delete => "",
        };
        let start = if let Some((start, _)) = word {
            start
        } else if has_choice {
            first
        } else if *stroke == Stroke::Delete {
            previous
        } else {
            caret
        };
        if field.text.len() + typed.len() > LONGEST_TEXT || !field.text.is_char_boundary(caret) {
            return;
        }
        if start == caret && typed.is_empty() {
            return;
        }
        field.text.replace_range(start..caret, typed);
        if let Some(board) = &mut self.board {
            let end = start + typed.len();
            board.follow(field.text.get(..end).unwrap_or_default());
        }
        events.push(Event::Text(key, field.text.clone()));
        self.focus = Some(Focus::at(key, start + typed.len()));
        self.view.forget_sizes();
    }

    fn furthest(&self, key: Key) -> f32 {
        match self.scene.target(key) {
            Some(Target {
                wants: Use::Scroll { furthest, .. },
                ..
            }) => *furthest,
            _ => 0.0,
        }
    }

    fn layout(&self) -> Layout<'_> {
        Layout {
            type_setter: &self.type_setter,
            theme: self.theme,
            scale: self.scale,
            text_scale: self.text_scale,
            comfort: self.comfort,
            seek: None,
            moving: self.moving(),
            scrolled: &self.scrolled,
            focus: self.focus,
            picked: self.picked,
            motion: &self.motion,
            pictures: &self.pictures,
            work: Cell::new(usize::MAX),
        }
    }

    fn edges(&self) -> Edges {
        let whole = Rect {
            origin: Point::default(),
            size: self.size,
        };
        let safe = whole.shrink(self.insets);
        if self.board.is_none() {
            return Edges { safe, whole };
        }
        let bottom = Insets {
            bottom: Board::HEIGHT,
            ..Insets::default()
        };
        let safe = safe.shrink(bottom);
        let height = safe.origin.y + safe.size.height;
        Edges {
            safe,
            whole: Rect {
                size: Size {
                    height,
                    ..self.size
                },
                ..whole
            },
        }
    }

    fn pace(&self, key: Key) -> Pace {
        let dragged = self.held.and_then(|held| held.scroll);
        if dragged.is_some_and(|target| target.key == key) {
            Pace::Dragged
        } else if self.coast.is_some_and(|coast| coast.key == key) {
            Pace::Coasting
        } else if self.glide.is_some_and(|glide| glide.key == key) || self.pulled == Some(key) {
            Pace::Gliding
        } else {
            Pace::Still
        }
    }

    fn moving(&self) -> Option<Key> {
        let held = self.held.and_then(|held| held.scroll);
        held.map(|target| target.key)
            .or_else(|| self.coast.map(|coast| coast.key))
            .or_else(|| self.glide.map(|glide| glide.key))
    }

    fn follow_ends(&mut self, scene: &Scene) -> bool {
        let mut followed = false;
        for target in &scene.targets {
            let Use::Scroll { furthest, uses, .. } = target.wants else {
                continue;
            };
            if !uses.includes(TouchUse::STARTS_LAST) {
                continue;
            }
            let before = self.scrolled.get(&target.key).copied();
            let was_last = before.is_none_or(|offset| offset >= self.furthest(target.key) - 1.0);
            if was_last && before != Some(furthest) && self.moving().is_none() {
                self.scrolled.insert(target.key, furthest);
                followed = true;
            }
        }
        followed
    }

    fn refresh(&mut self) {
        let edges = self.edges();
        let layout = self.layout();
        let scene = layout.scene(&self.view, edges, self.size, false);
        let followed = self.follow_ends(&scene);
        let layout = self.layout();
        let mut scene = if followed {
            layout.scene(&self.view, edges, self.size, false)
        } else {
            scene
        };
        if !self.motion.is_idle() {
            let below = self.motion.ghost_marks(true, self.scale);
            scene.marks.splice(1..1, below);
            scene
                .marks
                .extend(self.motion.ghost_marks(false, self.scale));
        }
        scene.marks.extend(self.ring_mark(&scene));
        if let Some(board) = self.board {
            let Rect { origin, size } = edges.safe;
            let origin = Point {
                y: origin.y + size.height,
                ..origin
            };
            let size = Size {
                height: Board::HEIGHT,
                ..size
            };
            scene.edges = Edges {
                safe: Rect { origin, size },
                whole: Rect {
                    origin: Point {
                        x: 0.0,
                        y: origin.y,
                    },
                    size: Size {
                        height: self.size.height - origin.y,
                        ..self.size
                    },
                },
            };
            layout.add(
                &board.view(self.language),
                Rect { origin, size },
                &mut scene,
            );
        }
        self.scene.writings = core::mem::take(&mut scene.writings);
        self.scene.chosen = scene.chosen;
        if let Some((menu, place)) = self.edit_menu() {
            self.layout().add(&menu, place, &mut scene);
        }
        scene.writings = core::mem::take(&mut self.scene.writings);
        let changed = self
            .scene
            .changed_area(&scene)
            .intersect(self.canvas.bounds());
        for target in &scene.targets {
            if let (Use::Scroll { furthest, .. }, Some(offset)) =
                (target.wants, self.scrolled.get_mut(&target.key))
            {
                *offset = offset.clamp(-FURTHEST_PULL, furthest);
            }
        }
        self.scene = scene;
        self.canvas
            .paint(&self.scene, &mut self.type_setter, self.scale, changed);
        self.damage = self.damage.union(changed);
    }
}

fn written(before: &str, stroke: &Stroke) -> Option<(usize, String)> {
    let Stroke::Text(text) = stroke else {
        return None;
    };
    let mut letters = text.chars();
    let key = letters.next().filter(char::is_ascii_alphabetic)?;
    let start = telex::word_start(before);
    let word = before.get(start..).filter(|_| letters.next().is_none())?;
    Some((start, telex::typed(word, key)))
}

impl Target {
    const fn takes(&self, wanted: TouchUse) -> bool {
        matches!(self.wants, Use::Touch(uses) if uses.includes(wanted))
    }

    const fn drag(&self, phase: Press, point: Point, speed: Point) -> Event {
        Event::Drag {
            key: self.key,
            phase,
            at: self.inside(point),
            size: self.area.size,
            speed,
        }
    }

    const fn inside(&self, point: Point) -> Point {
        Point {
            x: point.x - self.area.origin.x,
            y: point.y - self.area.origin.y,
        }
    }
}

impl Pinch {
    fn event(&self, phase: Press) -> Event {
        Event::Pinch {
            key: self.target.key,
            phase,
            from: self.from.map(|point| self.target.inside(point)),
            to: self.to.map(|point| self.target.inside(point)),
        }
    }
}

fn release(held: &Held, phase: Press, speed: Point, events: &mut Vec<Event>) {
    if let Some(pinch) = held.pinch {
        events.push(pinch.event(phase));
    }
    if let Some(target) = held.drag {
        events.push(target.drag(phase, held.last, speed));
    }
    if let Some(target) = held.target
        && held.pressed
        && target.takes(TouchUse::PRESSES)
    {
        events.push(Event::Press(target.key, false));
    }
}

fn collect_jumps(view: &View, jumps: &mut Vec<(Key, Axis, Jump)>) {
    if let (Kind::Scroll(axis), Some(key), Some(jump)) =
        (&view.kind, view.style.key, view.style.jump)
    {
        jumps.push((key, *axis, jump));
    }
    for child in view.parts() {
        collect_jumps(child, jumps);
    }
}

fn find_snap(view: &View, key: Key) -> Option<(Snap, f32)> {
    if view.style.key == Some(key) {
        return Some((view.style.snap, view.style.gap));
    }
    view.parts().find_map(|child| find_snap(child, key))
}

fn collect_wishes(view: &View, wishes: &mut BTreeMap<Key, bool>) {
    if let (Some(key), Some(wish)) = (view.style.key, view.style.focus) {
        wishes.insert(key, wish);
    }
    for child in view.parts() {
        collect_wishes(child, wishes);
    }
}

fn collect_keys(view: &View, keys: &mut BTreeSet<Key>) {
    keys.extend(view.style.key);
    for child in view.parts() {
        collect_keys(child, keys);
    }
}

fn find_field(view: &mut View, key: Key) -> Option<&mut Field> {
    match &mut view.kind {
        Kind::Field(field) if view.style.key == Some(key) => Some(field),
        Kind::Offstage => None,
        _ => view
            .children
            .iter_mut()
            .chain(&mut view.layers)
            .find_map(|child| find_field(child, key)),
    }
}
