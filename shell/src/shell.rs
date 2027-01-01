use crate::area::{Area, Edges};
use crate::motion::{Fade, Motion};

pub const WAIT_FOR_ANSWER: u32 = 4000;
const REST_OF_HOME: u32 = 1000;
const FINGERS: usize = 10;
const SMALLER: i32 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AppId(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Slot(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Home,
    App(Slot),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    Home,
    App(Slot),
    Switcher,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Touch {
    pub finger: u8,
    pub phase: Phase,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Request {
    Open(AppId),
    Close(AppId),
    GoHome,
    Dismiss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trouble {
    Stopped(AppId),
    NoAnswer(AppId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    Start(Slot, AppId),
    Stop(Slot),
    Pause(Slot),
    Resume(Slot),
    Touch(Surface, Touch),
    StopHome,
    StartHome,
    Report,
    Draw(Area),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Grip {
    Nobody,
    System { x: i32, y: i32 },
    Held { by: Surface, x: i32, y: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Running {
    app: AppId,
    has_picture: bool,
    unanswered: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shell<const SLOTS: usize> {
    edges: Edges,
    installed: u8,
    view: View,
    running: [Option<Running>; SLOTS],
    recent: [Option<Slot>; SLOTS],
    fingers: [Grip; FINGERS],
    motion: Option<Motion>,
    opened_at: (i32, i32),
    trouble: Option<Trouble>,
    home_runs: bool,
    home_unanswered: Option<u32>,
    home_rests: u32,
    is_locked: bool,
}

impl<const SLOTS: usize> Shell<SLOTS> {
    #[must_use]
    pub const fn new(edges: Edges, installed: u8) -> Self {
        assert!(SLOTS > 0 && SLOTS < u8::MAX as usize);
        Self {
            edges,
            installed,
            view: View::Home,
            running: [None; SLOTS],
            recent: [None; SLOTS],
            fingers: [Grip::Nobody; FINGERS],
            motion: None,
            opened_at: (edges.screen.right / 2, edges.screen.bottom / 2),
            trouble: None,
            home_runs: true,
            home_unanswered: None,
            home_rests: 0,
            is_locked: false,
        }
    }

    #[must_use]
    pub const fn locked(mut self) -> Self {
        self.is_locked = true;
        self
    }

    #[must_use]
    pub const fn is_locked(&self) -> bool {
        self.is_locked
    }

    #[must_use]
    pub const fn edges(&self) -> &Edges {
        &self.edges
    }

    #[must_use]
    pub const fn view(&self) -> View {
        self.view
    }

    #[must_use]
    pub const fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    #[must_use]
    pub const fn motion(&self) -> Option<&Motion> {
        self.motion.as_ref()
    }

    #[must_use]
    pub const fn in_front(&self) -> Surface {
        match self.view {
            View::App(slot) => Surface::App(slot),
            View::Home | View::Switcher => Surface::Home,
        }
    }

    #[must_use]
    pub fn app_in(&self, slot: Slot) -> Option<AppId> {
        self.slot(slot).map(|running| running.app)
    }

    pub fn recent(&self) -> impl Iterator<Item = (Slot, AppId)> {
        self.recent
            .iter()
            .flatten()
            .filter_map(|slot| Some((*slot, self.app_in(*slot)?)))
    }

    pub(crate) fn has_picture(&self, slot: Slot) -> bool {
        self.slot(slot).is_some_and(|running| running.has_picture)
    }

    pub fn cards(&self) -> impl Iterator<Item = (Slot, AppId, Area)> {
        self.recent()
            .enumerate()
            .map(|(place, (slot, app))| (slot, app, self.edges.card(place, SLOTS)))
    }

    #[must_use]
    pub fn next_change(&self) -> Option<u32> {
        if self.motion.is_some() {
            return Some(0);
        }
        let apps = self
            .running
            .iter()
            .flatten()
            .filter_map(|running| running.unanswered);
        let home = (!self.home_runs).then_some(self.home_rests);
        apps.chain(self.home_unanswered).chain(home).min()
    }

    pub fn lock(&mut self, mut effect: impl FnMut(Effect)) {
        self.show(View::Home, &mut effect);
        self.is_locked = true;
        self.motion = None;
        effect(Effect::Report);
        effect(Effect::Draw(self.edges.screen));
    }

    pub fn unlock(&mut self, mut effect: impl FnMut(Effect)) {
        self.is_locked = false;
        effect(Effect::Report);
    }

    pub fn request(
        &mut self,
        from: Surface,
        request: Request,
        mut effect: impl FnMut(Effect),
    ) -> bool {
        if self.is_locked || from != Surface::Home || self.in_front() != Surface::Home {
            return false;
        }
        match request {
            Request::Open(app) => self.open(app, &mut effect),
            Request::Close(app) => {
                let Some(slot) = self.slot_of(app) else {
                    return false;
                };
                self.close(slot, &mut effect);
                true
            }
            Request::GoHome => {
                self.show(View::Home, &mut effect);
                true
            }
            Request::Dismiss => {
                self.trouble = None;
                effect(Effect::Report);
                true
            }
        }
    }

    pub fn touch(&mut self, touch: Touch, mut effect: impl FnMut(Effect)) {
        let Some(&grip) = self.fingers.get(usize::from(touch.finger)) else {
            return;
        };
        match (touch.phase, grip) {
            (Phase::Down, Grip::Held { by, x, y }) => {
                self.deliver(by, touch.finger, Phase::Cancel, (x, y), &mut effect);
                self.press(touch, &mut effect);
            }
            (Phase::Down, _) => self.press(touch, &mut effect),
            (Phase::Move, Grip::Held { by, .. }) => {
                let (x, y) = self.inside(touch.x, touch.y);
                self.set_grip(touch.finger, Grip::Held { by, x, y });
                self.deliver(by, touch.finger, Phase::Move, (x, y), &mut effect);
            }
            (Phase::Move, _) => {}
            (Phase::Up | Phase::Cancel, Grip::Held { by, .. }) => {
                self.set_grip(touch.finger, Grip::Nobody);
                let place = self.inside(touch.x, touch.y);
                self.opened_at = place;
                self.deliver(by, touch.finger, touch.phase, place, &mut effect);
            }
            (Phase::Up, Grip::System { x, y }) => {
                self.set_grip(touch.finger, Grip::Nobody);
                self.finish_gesture(touch.x - x, touch.y - y, &mut effect);
            }
            (Phase::Up | Phase::Cancel, _) => self.set_grip(touch.finger, Grip::Nobody),
        }
    }

    pub fn drew(&mut self, surface: Surface, changed: Area, mut effect: impl FnMut(Effect)) {
        let edges = self.edges;
        match surface {
            Surface::Home => effect(Effect::Draw(changed.intersect(&edges.screen))),
            Surface::App(slot) => {
                let Some(running) = self.slot_mut(slot) else {
                    return;
                };
                let is_first = !core::mem::replace(&mut running.has_picture, true);
                let window = edges.window;
                if self.motion.is_some() || self.view == View::Switcher {
                    effect(Effect::Draw(window));
                } else if self.view == View::App(slot) {
                    let moved = Area {
                        left: changed.left.saturating_add(window.left),
                        top: changed.top.saturating_add(window.top),
                        right: changed.right.saturating_add(window.left),
                        bottom: changed.bottom.saturating_add(window.top),
                    };
                    let moved = if is_first { window } else { moved };
                    effect(Effect::Draw(moved.intersect(&window)));
                }
            }
        }
    }

    pub fn answered(&mut self, surface: Surface) {
        if let Some(unanswered) = self.unanswered(surface) {
            *unanswered = None;
        }
    }

    pub fn took_event(&mut self, surface: Surface) {
        if let Some(Some(left)) = self.unanswered(surface) {
            *left = WAIT_FOR_ANSWER;
        }
    }

    pub fn stopped(&mut self, surface: Surface, mut effect: impl FnMut(Effect)) {
        match surface {
            Surface::Home => self.rest_home(&mut effect),
            Surface::App(slot) => {
                if let Some(app) = self.app_in(slot) {
                    self.trouble = Some(Trouble::Stopped(app));
                    self.forget(slot, &mut effect);
                }
            }
        }
    }

    pub fn advance(&mut self, milliseconds: u32, mut effect: impl FnMut(Effect)) {
        if let Some(motion) = self.motion {
            self.motion = motion.after(milliseconds);
            effect(Effect::Draw(self.edges.window));
        }
        for number in 0..SLOTS {
            let slot = slot(number);
            let Some(running) = self.slot_mut(slot) else {
                continue;
            };
            let app = running.app;
            if has_waited(&mut running.unanswered, milliseconds) {
                self.trouble = Some(Trouble::NoAnswer(app));
                effect(Effect::Stop(slot));
                self.forget(slot, &mut effect);
            }
        }
        if !self.home_runs {
            self.home_rests = self.home_rests.saturating_sub(milliseconds);
            if self.home_rests == 0 {
                self.home_runs = true;
                effect(Effect::StartHome);
                effect(Effect::Report);
            }
        } else if has_waited(&mut self.home_unanswered, milliseconds) {
            effect(Effect::StopHome);
            self.rest_home(&mut effect);
        }
    }

    fn rest_home(&mut self, effect: &mut impl FnMut(Effect)) {
        self.home_runs = false;
        self.home_unanswered = None;
        self.home_rests = REST_OF_HOME;
        for grip in &mut self.fingers {
            if matches!(
                grip,
                Grip::Held {
                    by: Surface::Home,
                    ..
                }
            ) {
                *grip = Grip::Nobody;
            }
        }
        effect(Effect::Draw(self.edges.screen));
    }

    fn press(&mut self, touch: Touch, effect: &mut impl FnMut(Effect)) {
        let Touch { finger, x, y, .. } = touch;
        let owner = self.in_front();
        let accepts = self.motion.is_none() && (owner != Surface::Home || self.home_runs);
        let grip = if self.edges.strip().contains(x, y) {
            Grip::System { x, y }
        } else if accepts && self.edges.window.contains(x, y) {
            Grip::Held { by: owner, x, y }
        } else {
            Grip::Nobody
        };
        self.set_grip(finger, grip);
        if let Grip::Held { by, .. } = grip {
            self.deliver(by, finger, Phase::Down, (x, y), effect);
        }
    }

    fn finish_gesture(&mut self, across: i32, down: i32, effect: &mut impl FnMut(Effect)) {
        let far = self.edges.strip().height() * 2;
        let upward = down.saturating_neg();
        if self.is_locked {
            self.show(View::Home, effect);
        } else if upward >= far && upward >= across.saturating_abs() {
            let has_apps = self.recent().next().is_some();
            self.show(if has_apps { View::Switcher } else { View::Home }, effect);
        } else if across.saturating_abs() >= far {
            let here = self.view;
            let other = self
                .recent()
                .map(|(slot, _)| View::App(slot))
                .find(|view| *view != here);
            if let Some(other) = other {
                self.opened_at = (self.edges.window.width() / 2, self.edges.window.bottom);
                self.show(other, effect);
            }
        } else {
            self.show(View::Home, effect);
        }
    }

    fn open(&mut self, app: AppId, effect: &mut impl FnMut(Effect)) -> bool {
        if app.0 >= self.installed {
            return false;
        }
        if let Some(slot) = self.slot_of(app) {
            self.show(View::App(slot), effect);
            return true;
        }
        let free = (0..SLOTS)
            .map(slot)
            .find(|slot| self.slot(*slot).is_none())
            .or_else(|| {
                let oldest = self.recent.iter().rev().flatten().next().copied()?;
                effect(Effect::Stop(oldest));
                self.forget(oldest, effect);
                Some(oldest)
            });
        let Some(free) = free else { return false };
        self.running[usize::from(free.0)] = Some(Running {
            app,
            has_picture: false,
            unanswered: Some(WAIT_FOR_ANSWER),
        });
        effect(Effect::Start(free, app));
        self.show(View::App(free), effect);
        true
    }

    fn close(&mut self, slot: Slot, effect: &mut impl FnMut(Effect)) {
        effect(Effect::Stop(slot));
        self.forget(slot, effect);
    }

    fn forget(&mut self, slot: Slot, effect: &mut impl FnMut(Effect)) {
        for grip in &mut self.fingers {
            if matches!(grip, Grip::Held { by, .. } if *by == Surface::App(slot)) {
                *grip = Grip::Nobody;
            }
        }
        self.running[usize::from(slot.0)] = None;
        self.leave_recent(slot);
        if self.motion.is_some_and(|motion| motion.slot == slot) {
            self.motion = None;
        }
        let is_last = self.recent().next().is_none();
        if self.view == View::App(slot) || self.view == View::Switcher && is_last {
            self.view = View::Home;
        }
        effect(Effect::Report);
        effect(Effect::Draw(self.edges.screen));
    }

    fn show(&mut self, view: View, effect: &mut impl FnMut(Effect)) {
        let before = self.view;
        if before == view {
            return;
        }
        for finger in 0..FINGERS {
            if let Grip::Held { by, x, y } = self.fingers[finger] {
                self.fingers[finger] = Grip::Nobody;
                #[expect(clippy::cast_possible_truncation)]
                self.deliver(by, finger as u8, Phase::Cancel, (x, y), effect);
            }
        }
        if let View::App(slot) = before {
            self.ask(Surface::App(slot));
            effect(Effect::Pause(slot));
        }
        self.motion = self.motion_between(before, view);
        self.view = view;
        if let View::App(slot) = view {
            self.trouble = None;
            self.leave_recent(slot);
            self.recent.rotate_right(1);
            self.recent[0] = Some(slot);
            self.ask(Surface::App(slot));
            effect(Effect::Resume(slot));
        }
        effect(Effect::Report);
        effect(Effect::Draw(self.edges.screen));
    }

    fn motion_between(&self, before: View, after: View) -> Option<Motion> {
        let window = self.edges.window;
        let card = |slot| {
            self.cards()
                .find_map(|(other, _, area)| (other == slot).then_some(area))
        };
        match (before, after) {
            (View::Switcher, View::App(slot)) => {
                Some(Motion::new(slot, card(slot)?, window, Fade::Nothing))
            }
            (View::App(slot), View::Switcher) => {
                Some(Motion::new(slot, window, card(slot)?, Fade::Nothing))
            }
            (_, View::App(slot)) => {
                let (x, y) = self.opened_at;
                let from = window.toward(x, y, SMALLER);
                Some(Motion::new(slot, from, window, Fade::In))
            }
            (View::App(slot), View::Home) => {
                let to = window.toward(window.width() / 2, window.bottom, SMALLER);
                Some(Motion::new(slot, window, to, Fade::Out))
            }
            _ => None,
        }
    }

    fn leave_recent(&mut self, slot: Slot) {
        if let Some(place) = self.recent.iter().position(|other| *other == Some(slot)) {
            self.recent[place] = None;
            self.recent[place..].rotate_left(1);
        }
    }

    fn deliver(
        &mut self,
        to: Surface,
        finger: u8,
        phase: Phase,
        (x, y): (i32, i32),
        effect: &mut impl FnMut(Effect),
    ) {
        let origin = match to {
            Surface::Home => self.edges.screen,
            Surface::App(_) => self.edges.window,
        };
        self.ask(to);
        effect(Effect::Touch(
            to,
            Touch {
                finger,
                phase,
                x: x - origin.left,
                y: y - origin.top,
            },
        ));
    }

    fn ask(&mut self, surface: Surface) {
        if let Some(unanswered) = self.unanswered(surface) {
            unanswered.get_or_insert(WAIT_FOR_ANSWER);
        }
    }

    fn unanswered(&mut self, surface: Surface) -> Option<&mut Option<u32>> {
        match surface {
            Surface::Home => Some(&mut self.home_unanswered),
            Surface::App(slot) => self.slot_mut(slot).map(|running| &mut running.unanswered),
        }
    }

    fn inside(&self, x: i32, y: i32) -> (i32, i32) {
        let window = self.edges.window;
        (
            x.clamp(window.left, window.right - 1),
            y.clamp(window.top, window.bottom - 1),
        )
    }

    fn set_grip(&mut self, finger: u8, grip: Grip) {
        if let Some(place) = self.fingers.get_mut(usize::from(finger)) {
            *place = grip;
        }
    }

    fn slot(&self, slot: Slot) -> Option<&Running> {
        self.running.get(usize::from(slot.0))?.as_ref()
    }

    fn slot_mut(&mut self, slot: Slot) -> Option<&mut Running> {
        self.running.get_mut(usize::from(slot.0))?.as_mut()
    }

    fn slot_of(&self, app: AppId) -> Option<Slot> {
        (0..SLOTS)
            .map(slot)
            .find(|slot| self.app_in(*slot) == Some(app))
    }
}

#[expect(clippy::cast_possible_truncation)]
const fn slot(number: usize) -> Slot {
    Slot(number as u8)
}

const fn has_waited(unanswered: &mut Option<u32>, milliseconds: u32) -> bool {
    let Some(left) = unanswered else { return false };
    *left = left.saturating_sub(milliseconds);
    *left == 0
}
