use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::canvas::Canvas;
use crate::color::Theme;
use crate::geometry::{PixelRect, Point, Rect, Size};
use crate::keyboard::{Board, Press as Stroke};
use crate::layout::{Focus, Layout};
use crate::motion::Motion;
use crate::num::round;
use crate::scene::{Scene, Target, Use};
use crate::text::Typesetter;
use crate::view::{Axis, Field, Key, Kind, TouchUse, View};
use crate::wire::FIRST_SYSTEM_KEY;

const SLOP: f32 = 8.0;
const SLOWDOWN: f32 = 0.997;
const SLOWEST: f32 = 0.02;
const LONGEST_STEP: u32 = 64;
const STALE_MOVE: u32 = 60;
const LONGEST_TEXT: usize = 100_000;
const FIELD_MARGIN: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Down(Point),
    Move(Point),
    Up(Point),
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
    Tap(Key),
    Press(Key, bool),
    Drag {
        key: Key,
        phase: Press,
        at: Point,
        size: Size,
    },
    Text(Key, String),
    Submit(Key),
    Focus(Key, bool),
    Rows {
        key: Key,
        offset: f32,
        viewport: f32,
        sizes: Vec<f32>,
    },
}

#[derive(Clone, Copy)]
struct Held {
    start: Point,
    last: Point,
    target: Option<Target>,
    pressed: bool,
    scroll: Option<(Key, Axis, f32)>,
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
    damage: PixelRect,
    reported: BTreeMap<Key, Report>,
    motion: Motion,
    has_shown: bool,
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
    const fn along(self, point: Point) -> f32 {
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
            damage: PixelRect::default(),
            reported: BTreeMap::new(),
            motion: Motion::default(),
            has_shown: false,
        };
        screen.refresh();
        screen
    }

    pub const fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn is_moving(&self) -> bool {
        self.coast.is_some() || !self.motion.is_idle()
    }

    pub const fn is_typing(&self) -> bool {
        self.focus.is_some()
    }

    pub fn take_damage(&mut self) -> PixelRect {
        core::mem::take(&mut self.damage)
    }

    pub fn show(&mut self, view: View) {
        let anchors = self.anchors();
        let moves =
            self.has_shown && (view.can_move() || self.view.can_move() || !self.motion.is_idle());
        self.has_shown = true;
        let before = moves.then(|| {
            self.layout()
                .scene(&self.view, self.room(), self.size, true)
        });
        self.view = view;
        let mut keys = BTreeSet::new();
        collect_keys(&self.view, &mut keys);
        self.scrolled.retain(|key, _| keys.contains(key));
        self.reported.retain(|key, _| keys.contains(key));
        self.restore(&anchors);
        if let Some(focus) = self.focus {
            if let Some(field) = find_field(&mut self.view, focus.key) {
                let caret = field.text.floor_char_boundary(focus.caret);
                self.focus = Some(Focus { caret, ..focus });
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
                .scene(&self.view, self.room(), self.size, true);
            self.motion
                .change(&before, &marks, &after.sight.unwrap_or_default());
        }
        self.refresh();
    }

    pub fn advance(&mut self, milliseconds: u32) {
        self.since_move = self.since_move.saturating_add(milliseconds);
        let animates = !self.motion.is_idle();
        self.motion.advance(milliseconds);
        let Some(Coast { key, mut speed }) = self.coast else {
            if animates {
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

    pub fn touch(&mut self, touch: Touch) -> Vec<Event> {
        let mut events = Vec::new();
        match touch {
            Touch::Down(point) => self.touch_down(point, &mut events),
            Touch::Move(point) => self.touch_move(point, &mut events),
            Touch::Up(point) => {
                self.touch_move(point, &mut events);
                self.touch_up(point, &mut events);
            }
            Touch::Cancel => {
                if let Some(held) = self.held.take() {
                    release(&held, Press::Cancelled, &mut events);
                }
            }
        }
        self.refresh();
        events
    }

    pub fn type_key(&mut self, stroke: &Stroke) -> Vec<Event> {
        let mut events = Vec::new();
        self.edit(stroke, &mut events);
        self.refresh();
        events
    }

    pub fn take_reports(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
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
        events
    }

    fn reporting(&self) -> Vec<(Key, Axis, Size)> {
        let targets = self.scene.targets.iter();
        targets
            .filter_map(|target| match target.wants {
                Use::Scroll {
                    axis,
                    reports: true,
                    ..
                } => Some((target.key, axis, target.area.size)),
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

    fn touch_down(&mut self, point: Point, events: &mut Vec<Event>) {
        if let Some(held) = self.held.take() {
            release(&held, Press::Cancelled, events);
        }
        let was_moving = self.coast.take().is_some();
        self.speed = 0.0;
        self.since_move = 0;
        let target = self.scene.touched(point).copied().filter(|_| !was_moving);
        let held = Held {
            start: point,
            last: point,
            target,
            pressed: target.is_some(),
            scroll: None,
        };
        if let Some(Target {
            key,
            wants: Use::Touch(uses),
            area,
            ..
        }) = target
        {
            if uses.includes(TouchUse::PRESSES) {
                events.push(Event::Press(key, true));
            }
            if uses.includes(TouchUse::DRAGS) {
                events.push(drag(key, Press::Began, point, area));
            }
        }
        self.held = Some(held);
    }

    fn touch_move(&mut self, point: Point, events: &mut Vec<Event>) {
        let Some(mut held) = self.held else { return };
        let moved = Point {
            x: point.x - held.start.x,
            y: point.y - held.start.y,
        };
        let drags = held.target.is_some_and(
            |target| matches!(target.wants, Use::Touch(uses) if uses.includes(TouchUse::DRAGS)),
        );
        let axis = if moved.x.abs() > moved.y.abs() {
            Axis::Across
        } else {
            Axis::Down
        };
        if held.scroll.is_none() && !drags && axis.along(moved).abs() > SLOP {
            held.scroll = self
                .scene
                .scrolls_at(held.start)
                .find(|&(_, along, furthest)| along == axis && furthest > 0.0);
            if held.scroll.is_some() {
                release(&held, Press::Cancelled, events);
                held.target = None;
                held.pressed = false;
            }
        }
        if let Some((key, axis, furthest)) = held.scroll {
            let step = axis.along(held.last) - axis.along(point);
            let offset = self.scrolled.entry(key).or_insert(0.0);
            *offset = (*offset + step).clamp(0.0, furthest);
            let elapsed = crate::num::to_f32(i32::try_from(self.since_move.max(1)).unwrap_or(1));
            if step.abs() > 0.0 {
                self.speed = f32::midpoint(self.speed, step / elapsed);
                self.since_move = 0;
            }
        } else if let Some(target) = held.target {
            let inside = target.area.contains(point);
            if let Use::Touch(uses) = target.wants {
                if uses.includes(TouchUse::PRESSES) && inside != held.pressed {
                    events.push(Event::Press(target.key, inside));
                }
                if uses.includes(TouchUse::DRAGS) && point != held.last {
                    events.push(drag(target.key, Press::Moved, point, target.area));
                }
            }
            held.pressed = inside;
        }
        held.last = point;
        self.held = Some(held);
    }

    fn touch_up(&mut self, point: Point, events: &mut Vec<Event>) {
        let Some(held) = self.held.take() else { return };
        if let Some((key, ..)) = held.scroll {
            if self.since_move < STALE_MOVE && self.speed.abs() > SLOWEST {
                self.coast = Some(Coast {
                    key,
                    speed: self.speed,
                });
            }
            return;
        }
        release(&held, Press::Ended, events);
        let Some(target) = held.target else {
            self.blur(events);
            return;
        };
        if !held.pressed {
            return;
        }
        match target.wants {
            Use::Field => self.focus_field(&target, point, events),
            Use::Touch(_) if target.key.0 >= FIRST_SYSTEM_KEY => {
                let stroke = self
                    .board
                    .as_mut()
                    .and_then(|board| board.press(target.key));
                if let Some(stroke) = stroke {
                    self.edit(&stroke, events);
                }
            }
            Use::Touch(uses) if uses.includes(TouchUse::TAPS) => {
                events.push(Event::Tap(target.key));
            }
            Use::Touch(_) | Use::Scroll { .. } => {}
        }
    }

    fn focus_field(&mut self, target: &Target, point: Point, events: &mut Vec<Event>) {
        let key = target.key;
        let caret = self
            .layout()
            .field_place(&self.view, key, target.area, point)
            .unwrap_or(0);
        if self.focus.is_none_or(|focus| focus.key != key) {
            self.blur(events);
            events.push(Event::Focus(key, true));
            let kind = find_field(&mut self.view, key)
                .map_or_else(Default::default, |field| field.keyboard);
            self.board = Some(Board::new(kind));
            self.reveal(target);
        }
        self.focus = Some(Focus { key, caret });
    }

    fn reveal(&mut self, target: &Target) {
        let bottom = target.area.origin.y + target.area.size.height + FIELD_MARGIN;
        let hidden = bottom - (self.size.height - Board::HEIGHT);
        let middle = Point {
            x: target.area.origin.x + target.area.size.width * 0.5,
            y: target.visible.origin.y + target.visible.size.height * 0.5,
        };
        let scroll = self
            .scene
            .scrolls_at(middle)
            .find(|&(_, axis, _)| axis == Axis::Down);
        if let (Some((key, ..)), true) = (scroll, hidden > 0.0) {
            *self.scrolled.entry(key).or_insert(0.0) += hidden;
        }
    }

    fn blur(&mut self, events: &mut Vec<Event>) {
        if let Some(focus) = self.focus.take() {
            events.push(Event::Focus(focus.key, false));
        }
        self.board = None;
    }

    fn edit(&mut self, stroke: &Stroke, events: &mut Vec<Event>) {
        let Some(Focus { key, caret }) = self.focus else {
            return;
        };
        let Some(field) = find_field(&mut self.view, key) else {
            return;
        };
        let before = field.text.get(..caret).unwrap_or_default();
        let previous = before.char_indices().next_back().map_or(0, |(at, _)| at);
        let typed = match stroke {
            Stroke::Text(text) => text.as_str(),
            Stroke::Return if field.multiline => "\n",
            Stroke::Return => {
                events.push(Event::Submit(key));
                self.blur(events);
                return;
            }
            Stroke::Left => {
                self.focus = Some(Focus {
                    key,
                    caret: previous,
                });
                return;
            }
            Stroke::Right => {
                let after = field.text.get(caret..).unwrap_or_default();
                let step = after.chars().next().map_or(0, char::len_utf8);
                self.focus = Some(Focus {
                    key,
                    caret: caret + step,
                });
                return;
            }
            Stroke::Delete => "",
        };
        let start = if *stroke == Stroke::Delete {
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
        events.push(Event::Text(key, field.text.clone()));
        self.focus = Some(Focus {
            key,
            caret: start + typed.len(),
        });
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

    const fn layout(&self) -> Layout<'_> {
        Layout {
            type_setter: &self.type_setter,
            theme: self.theme,
            scale: self.scale,
            scrolled: &self.scrolled,
            focus: self.focus,
            motion: &self.motion,
        }
    }

    fn room(&self) -> Size {
        let board = if self.board.is_some() {
            Board::HEIGHT
        } else {
            0.0
        };
        Size {
            height: (self.size.height - board).max(0.0),
            ..self.size
        }
    }

    fn refresh(&mut self) {
        let room = self.room();
        let layout = self.layout();
        let mut scene = layout.scene(&self.view, room, self.size, false);
        if !self.motion.is_idle() {
            let below = self.motion.ghost_marks(true, self.scale);
            scene.marks.splice(1..1, below);
            scene
                .marks
                .extend(self.motion.ghost_marks(false, self.scale));
        }
        if let Some(board) = self.board {
            let origin = Point {
                x: 0.0,
                y: room.height,
            };
            let size = Size {
                width: room.width,
                height: Board::HEIGHT,
            };
            layout.add(&board.view(), Rect { origin, size }, &mut scene);
        }
        let changed = self
            .scene
            .changed_area(&scene)
            .intersect(self.canvas.bounds());
        for target in &scene.targets {
            if let (Use::Scroll { furthest, .. }, Some(offset)) =
                (target.wants, self.scrolled.get_mut(&target.key))
            {
                *offset = offset.clamp(0.0, furthest);
            }
        }
        self.scene = scene;
        self.canvas
            .paint(&self.scene, &mut self.type_setter, self.scale, changed);
        self.damage = self.damage.union(changed);
    }
}

const fn drag(key: Key, phase: Press, point: Point, area: Rect) -> Event {
    let at = Point {
        x: point.x - area.origin.x,
        y: point.y - area.origin.y,
    };
    Event::Drag {
        key,
        phase,
        at,
        size: area.size,
    }
}

fn release(held: &Held, phase: Press, events: &mut Vec<Event>) {
    let Some(Target {
        key,
        wants: Use::Touch(uses),
        area,
        ..
    }) = held.target
    else {
        return;
    };
    if uses.includes(TouchUse::DRAGS) {
        events.push(drag(key, phase, held.last, area));
    }
    if uses.includes(TouchUse::PRESSES) && held.pressed {
        events.push(Event::Press(key, false));
    }
}

fn collect_keys(view: &View, keys: &mut BTreeSet<Key>) {
    keys.extend(view.style.key);
    for child in &view.children {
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
            .find_map(|child| find_field(child, key)),
    }
}
