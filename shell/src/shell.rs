use crate::area::{Area, Edges};
use crate::motion::{Fade, Motion};

pub const CONTACTS: AppId = AppId(3);
pub const MESSAGES: AppId = AppId(5);
pub const PHOTOS: AppId = AppId(6);
pub const FILES: AppId = AppId(7);
pub const SETTINGS: AppId = AppId(8);
pub const WAIT_FOR_ANSWER: u32 = 4000;
const REST_OF_HOME: u32 = 1000;
const FINGERS: usize = 10;
const SMALLER: i32 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AppId(pub u32);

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
    Pick(AppId),
    EndPick,
    MakeRoom,
    DarkBars(bool),
    AskToRemove(AppId),
    AskToConnect(AppId),
    LetConnect(AppId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trouble {
    Stopped(AppId),
    NoAnswer(AppId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    Start(Slot, AppId),
    StartPicker(Slot, AppId),
    PickEnded(Slot),
    Stop(Slot),
    Pause(Surface),
    Resume(Surface),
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
    picks_for: Option<Slot>,
    has_picture: bool,
    has_dark_bars: bool,
    was_tapped: bool,
    unanswered: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shell<const SLOTS: usize> {
    edges: Edges,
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
    may_remove: Option<AppId>,
    may_connect: Option<AppId>,
    returns_to: Option<Slot>,
}

impl<const SLOTS: usize> Shell<SLOTS> {
    #[must_use]
    pub const fn new(edges: Edges) -> Self {
        assert!(SLOTS > 0 && SLOTS < u8::MAX as usize);
        Self {
            edges,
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
            may_remove: None,
            may_connect: None,
            returns_to: None,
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
    pub const fn may_remove(&self) -> Option<AppId> {
        self.may_remove
    }

    #[must_use]
    pub const fn may_connect(&self) -> Option<AppId> {
        self.may_connect
    }

    #[must_use]
    pub fn may_decide(&self, from: Surface, app: AppId) -> bool {
        let is_answer = from == Surface::Home
            && self.in_front() == from
            && !self.is_locked
            && self.may_connect == Some(app);
        is_answer || self.may_change_settings(from)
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

    #[must_use]
    pub fn may_change_settings(&self, from: Surface) -> bool {
        let Surface::App(slot) = from else {
            return false;
        };
        self.in_front() == from
            && self.app_in(slot) == Some(SETTINGS)
            && self.picks_for(slot).is_none()
    }

    #[must_use]
    pub fn picks_for(&self, slot: Slot) -> Option<Slot> {
        self.slot(slot)?.picks_for
    }

    #[must_use]
    pub fn was_tapped(&self, slot: Slot) -> bool {
        self.slot(slot).is_some_and(|running| running.was_tapped)
    }

    pub fn recent(&self) -> impl Iterator<Item = (Slot, AppId)> {
        self.recent
            .iter()
            .flatten()
            .filter_map(|slot| Some((*slot, self.app_in(*slot)?)))
    }

    #[must_use]
    pub fn has_dark_bars(&self) -> bool {
        match self.view {
            View::App(slot) => self.slot(slot).is_some_and(|running| running.has_dark_bars),
            View::Home | View::Switcher => false,
        }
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
        let returns_to = match self.view {
            View::App(slot) => Some(self.picks_for(slot).unwrap_or(slot)),
            View::Home | View::Switcher => self.returns_to,
        };
        self.show(View::Home, &mut effect);
        self.returns_to = returns_to;
        self.is_locked = true;
        self.may_remove = None;
        self.may_connect = None;
        self.motion = None;
        effect(Effect::Report);
        effect(Effect::Draw(self.edges.screen));
    }

    pub fn unlock(&mut self, mut effect: impl FnMut(Effect)) {
        self.is_locked = false;
        effect(Effect::Report);
    }

    #[must_use]
    pub const fn returns_to(&self) -> Option<Slot> {
        self.returns_to
    }

    pub fn go_back(&mut self, slot: Slot, is_wanted: bool, mut effect: impl FnMut(Effect)) {
        if self.is_locked || self.returns_to != Some(slot) {
            return;
        }
        self.returns_to = None;
        if is_wanted && self.trouble.is_none() {
            self.show(View::App(slot), &mut effect);
        }
    }

    pub fn darken(&mut self, mut effect: impl FnMut(Effect)) {
        self.release_fingers(&mut effect);
        self.turn_home(Effect::Pause, &mut effect);
    }

    pub fn wake(&mut self, mut effect: impl FnMut(Effect)) {
        self.turn_home(Effect::Resume, &mut effect);
        effect(Effect::Report);
        effect(Effect::Draw(self.edges.screen));
    }

    fn turn_home(&mut self, turned: fn(Surface) -> Effect, effect: &mut impl FnMut(Effect)) {
        if self.home_runs {
            self.ask(Surface::Home);
            effect(turned(Surface::Home));
        }
    }

    pub fn request(
        &mut self,
        from: Surface,
        request: Request,
        mut effect: impl FnMut(Effect),
    ) -> bool {
        match request {
            Request::Pick(app) => return self.pick(from, app, &mut effect),
            Request::EndPick => return self.end_pick(from, &mut effect),
            Request::MakeRoom => return self.close_another(from, &mut effect),
            Request::DarkBars(are_dark) => return self.turn_bars(from, are_dark, &mut effect),
            Request::AskToRemove(app) => {
                let is_asked = self.may_change_settings(from);
                if is_asked {
                    self.may_remove = Some(app);
                    self.show(View::Home, &mut effect);
                }
                return is_asked;
            }
            Request::AskToConnect(app) => return self.ask_to_connect(from, app, &mut effect),
            _ => {}
        }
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
            Request::LetConnect(app) => {
                let is_answer = self.may_connect.take() == Some(app);
                if is_answer && !self.open(app, &mut effect) {
                    effect(Effect::Report);
                }
                is_answer
            }
            Request::GoHome => {
                self.show(View::Home, &mut effect);
                true
            }
            Request::Dismiss => {
                self.trouble = None;
                self.may_remove = None;
                effect(Effect::Report);
                true
            }
            _ => false,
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
        if !self.is_locked {
            self.returns_to = None;
        }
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
        if let Some(slot) = self.slot_of(app) {
            self.show(View::App(slot), effect);
            return true;
        }
        let Some(free) = self.make_room(None, effect) else {
            return false;
        };
        self.place(free, app, None);
        effect(Effect::Start(free, app));
        self.show(View::App(free), effect);
        true
    }

    fn pick(&mut self, from: Surface, app: AppId, effect: &mut impl FnMut(Effect)) -> bool {
        let Surface::App(asker) = from else {
            return false;
        };
        let is_wanted =
            self.in_front() == from && self.picks_for(asker).is_none() && self.was_tapped(asker);
        if self.is_locked || !is_wanted {
            return false;
        }
        let Some(free) = self.make_room(Some(asker), effect) else {
            return false;
        };
        self.place(free, app, Some(asker));
        effect(Effect::StartPicker(free, app));
        self.show(View::App(free), effect);
        true
    }

    fn ask_to_connect(
        &mut self,
        from: Surface,
        app: AppId,
        effect: &mut impl FnMut(Effect),
    ) -> bool {
        let Surface::App(slot) = from else {
            return false;
        };
        let is_asked = self.in_front() == from
            && self.app_in(slot) == Some(app)
            && self.picks_for(slot).is_none();
        if is_asked {
            self.may_connect = Some(app);
            self.show(View::Home, effect);
        }
        is_asked
    }

    fn end_pick(&mut self, from: Surface, effect: &mut impl FnMut(Effect)) -> bool {
        let Surface::App(picker) = from else {
            return false;
        };
        let Some(asker) = self.picks_for(picker) else {
            return false;
        };
        self.show(View::App(asker), effect);
        true
    }

    const fn place(&mut self, slot: Slot, app: AppId, picks_for: Option<Slot>) {
        self.running[slot.0 as usize] = Some(Running {
            app,
            picks_for,
            has_picture: false,
            has_dark_bars: false,
            was_tapped: false,
            unanswered: Some(WAIT_FOR_ANSWER),
        });
    }

    fn make_room(&mut self, kept: Option<Slot>, effect: &mut impl FnMut(Effect)) -> Option<Slot> {
        let free = (0..SLOTS).map(slot).find(|slot| self.slot(*slot).is_none());
        if free.is_some() {
            return free;
        }
        let oldest = self.oldest_except([kept, None])?;
        self.close(oldest, effect);
        Some(oldest)
    }

    fn oldest_except(&self, kept: [Option<Slot>; 2]) -> Option<Slot> {
        let mut oldest_first = self.recent.iter().rev().flatten().copied();
        oldest_first.find(|slot| !kept.contains(&Some(*slot)))
    }

    fn turn_bars(
        &mut self,
        from: Surface,
        are_dark: bool,
        effect: &mut impl FnMut(Effect),
    ) -> bool {
        let Surface::App(slot) = from else {
            return false;
        };
        let Some(running) = self.slot_mut(slot) else {
            return false;
        };
        let were_dark = core::mem::replace(&mut running.has_dark_bars, are_dark);
        if were_dark != are_dark && self.view == View::App(slot) {
            effect(Effect::Report);
        }
        true
    }

    fn close_another(&mut self, from: Surface, effect: &mut impl FnMut(Effect)) -> bool {
        let Surface::App(asker) = from else {
            return false;
        };
        if self.is_locked || self.in_front() != from {
            return false;
        }
        let Some(oldest) = self.oldest_except([Some(asker), self.picks_for(asker)]) else {
            return false;
        };
        self.close(oldest, effect);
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
        let asker = self.picks_for(slot);
        self.running[usize::from(slot.0)] = None;
        self.returns_to.take_if(|returns_to| *returns_to == slot);
        self.leave_recent(slot);
        let picker = (0..SLOTS)
            .map(self::slot)
            .find(|picker| self.picks_for(*picker) == Some(slot));
        if picker.is_some() {
            self.show(View::Home, effect);
        }
        if self.motion.is_some_and(|motion| motion.slot == slot) {
            self.motion = None;
        }
        let is_last = self.recent().next().is_none();
        if self.view == View::App(slot) || self.view == View::Switcher && is_last {
            self.view = View::Home;
        }
        effect(Effect::Report);
        effect(Effect::Draw(self.edges.screen));
        if let Some(asker) = asker {
            effect(Effect::PickEnded(asker));
            self.show(View::App(asker), effect);
        }
    }

    fn show(&mut self, view: View, effect: &mut impl FnMut(Effect)) {
        if !self.is_locked {
            self.returns_to = None;
        }
        let before = self.view;
        if before == view {
            return;
        }
        self.release_fingers(effect);
        self.motion = self.motion_between(before, view);
        if let View::App(slot) = before {
            if let Some(asker) = self.picks_for(slot) {
                self.motion = None;
                self.running[usize::from(slot.0)] = None;
                effect(Effect::Stop(slot));
                if self.slot(asker).is_some() {
                    effect(Effect::PickEnded(asker));
                }
            } else {
                self.set_tapped(slot, false);
                self.ask(Surface::App(slot));
                effect(Effect::Pause(Surface::App(slot)));
            }
        }
        self.view = view;
        if let View::App(slot) = view {
            self.trouble = None;
            self.may_remove = None;
            self.may_connect = None;
            if self.picks_for(slot).is_none() {
                self.leave_recent(slot);
                self.recent.rotate_right(1);
                self.recent[0] = Some(slot);
            }
            self.ask(Surface::App(slot));
            effect(Effect::Resume(Surface::App(slot)));
        }
        effect(Effect::Report);
        effect(Effect::Draw(self.edges.screen));
    }

    pub fn forget_fingers(&mut self, mut effect: impl FnMut(Effect)) {
        self.release_fingers(&mut effect);
    }

    fn release_fingers(&mut self, effect: &mut impl FnMut(Effect)) {
        for finger in 0..FINGERS {
            let grip = core::mem::replace(&mut self.fingers[finger], Grip::Nobody);
            if let Grip::Held { by, x, y } = grip {
                #[expect(clippy::cast_possible_truncation)]
                self.deliver(by, finger as u8, Phase::Cancel, (x, y), effect);
            }
        }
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
        if let (Surface::App(slot), Phase::Up) = (to, phase) {
            self.set_tapped(slot, true);
        }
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

    fn set_tapped(&mut self, slot: Slot, was_tapped: bool) {
        if let Some(running) = self.slot_mut(slot) {
            running.was_tapped = was_tapped;
        }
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
            .find(|slot| self.app_in(*slot) == Some(app) && self.picks_for(*slot).is_none())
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
