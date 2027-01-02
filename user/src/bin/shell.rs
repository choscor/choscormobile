#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_shell::{
    Alarms, AppId, Area, Attempt, Background, CONTACTS, Care, Chime, Edges, Effect, FILES, Guard,
    Key, Latest, Light, MESSAGES, NewTexts, Outcome, PHOTOS, Phase as Contact, Preferences, Report,
    Request, Ringer, Shell, Slot as AppSlot, Surface, Touch as Contacted, Turn, is_passcode,
};
use choscormobile_user::button::ButtonService;
use choscormobile_user::clock::{minute_of_day, ticks, ticks_per_second, ticks_to_ns};
use choscormobile_user::kernel::{
    NoAnswer, Received, Slot, freeze, is_stopped, notify, random_words, receive_until, reply,
    restart, stop, thaw, unix_time_ns,
};
use choscormobile_user::layout::SURFACES_TO_READ;
use choscormobile_user::screen::{HEIGHT, Rectangle, Screen, WIDTH};
use choscormobile_user::shell::{
    APPS, ASK_TO_REMOVE, BAR, CANCEL_ALARM, CANT_OPEN, CHANGE_PASSCODE, CHANGE_SETTINGS, CLOSE,
    COPIED, DARK_BARS, DECIDE_TO_CONNECT, DECLINE, DISMISS, DREW, END_PICK, Event, GIVE,
    GIVES_FILE, GO_HOME, Grant, HIDE_LIVE, INSTALL, KEEP_PASSCODE, KEEPER, KEEPS_FILE, KNOWN_ALARM,
    KNOWN_SETTINGS, LAUNCH, LISTED, LOCK, LONGEST_PICKED, MAKE_ROOM, NEXT, NEXT_ORDER, OPEN_WIDGET,
    Order, PICK, PICKING, PLACE_WIDGET, Passcode, READ_OFFERED, READ_PICKED, READ_PLACE,
    READ_SETTINGS, READY, REMOVE, REPORT, SET_ALARM, SILENCE, STORE_CLOSED, STRIP, SURFACE_SPACING,
    SURFACES, TAKE_WIDGET, TEXTS, Ticket, UNLOCK, WANTS_TO_CONNECT, outcome_from, part_of,
};
use choscormobile_user::sound::{SpeakerService, Tone};
use choscormobile_user::touch::{Phase, TimedTouch, Touch, TouchService};
use core::fmt::{self, Write as _};
use core::mem::take;

const REQUESTS: Slot = Slot(0);
const DISPLAY: Slot = Slot(1);
const TOUCH: Slot = Slot(2);
const FIRST_SURFACE: u64 = 3;
const FIRST_SUPERVISED: u64 = FIRST_SURFACE + SURFACES as u64;
const KEEPER_ENDPOINT: Slot = Slot(FIRST_SUPERVISED + SURFACES as u64);
const KEEPER_PROCESS: Slot = Slot(KEEPER_ENDPOINT.0 + 1);
const BUTTON: Slot = Slot(KEEPER_PROCESS.0 + 1);
const SPEAKER: Slot = Slot(BUTTON.0 + 1);
const SPEAKER_PROCESS: Slot = Slot(SPEAKER.0 + 1);
const DISPLAY_PROCESS: Slot = Slot(SPEAKER_PROCESS.0 + 1);
const TOUCH_PROCESS: Slot = Slot(DISPLAY_PROCESS.0 + 1);
const BUTTON_PROCESS: Slot = Slot(TOUCH_PROCESS.0 + 1);
const MOST_TOUCHES_PER_TURN: usize = 128;
const REST_BETWEEN_PRESSES: u64 = 150;
const BLANK: u32 = 0xFFFF_FFFF;
const DARK_PAPER: u32 = 0xFF00_0000;
const LONGEST_SLEEP: u32 = 60_000;
const LONGEST_DARKNESS: u32 = 3_600_000;
const MILLISECONDS_PER_FRAME: u32 = 16;
const NANOSECONDS_PER_MILLISECOND: u64 = 1_000_000;
const WAITING_EVENTS: usize = 64;
const ROOM_FOR_ENDINGS: usize = 32;
const MOST_EFFECTS: usize = 64;
const LONGEST_PLACE: usize = 768;
const ALARMS: usize = 16;
const PICKERS: [AppId; 3] = [CONTACTS, PHOTOS, FILES];

choscormobile_user::program!(main);

struct Waiting {
    events: [Option<Event>; WAITING_EVENTS],
    first: usize,
    count: usize,
    ignored_fingers: u32,
}

struct Place {
    bytes: [u8; LONGEST_PLACE],
    length: usize,
}

#[derive(Clone, Copy)]
enum Pass {
    Gives(AppId),
    Keeps(AppId),
}

struct Picked {
    bytes: [u8; LONGEST_PICKED],
    length: usize,
    reader: Option<AppSlot>,
    passes: Option<Pass>,
}

struct Effects {
    all: [Option<Effect>; MOST_EFFECTS],
    count: usize,
}

#[derive(Default)]
enum HandOver {
    #[default]
    Nothing,
    Wanted(Order),
    Started,
}

#[derive(Default)]
struct Orders {
    must_lock: bool,
    must_check: bool,
    settings: Option<u64>,
    alarms: [Option<u64>; ALARMS],
    attempt: Option<(Attempt, Passcode)>,
    must_list: bool,
    change: Option<Order>,
    decision: Option<Order>,
    must_disconnect: [bool; APPS],
    copy: HandOver,
    grants: [Option<Grant>; APPS],
}

struct System {
    guard: Guard,
    light: Light,
    preferences: Preferences,
    orders: Orders,
    tickets: [Option<Ticket>; APPS],
    shell: Shell<APPS>,
    background: Background<APPS>,
    background_rested_at: u64,
    waiting: [Waiting; SURFACES],
    place: Place,
    picked: Picked,
    offered: Picked,
    offered_by: Option<AppSlot>,
    alarms: Alarms<ALARMS>,
    kept_alarms: [u64; ALARMS],
    ringer: Ringer,
    speaker_plays: bool,
    chime: Chime,
    waiting_texts: Latest,
    texts: NewTexts,
    home_runs: bool,
    damage: Option<Area>,
    display: Care,
    touch: Care,
    button: Care,
    storage: Care,
    stalled: u32,
    has_more_touches: bool,
    pressed_at: u64,
    now: u64,
    drawn_at: u64,
}

impl Waiting {
    const EMPTY: Self = Self {
        events: [None; WAITING_EVENTS],
        first: 0,
        count: 0,
        ignored_fingers: 0,
    };

    const fn push(&mut self, event: Event) -> bool {
        if let Event::Touch(timed) = event
            && self.ignores(timed.touch)
        {
            return true;
        }
        if self.has_news_already(event) {
            return true;
        }
        if self.undoes_the_last(event) {
            self.count -= 1;
            self.events[(self.first + self.count) % WAITING_EVENTS] = None;
            return true;
        }
        if self.count == WAITING_EVENTS {
            return false;
        }
        self.events[(self.first + self.count) % WAITING_EVENTS] = Some(event);
        self.count += 1;
        true
    }

    const fn undoes_the_last(&self, event: Event) -> bool {
        if self.count == 0 {
            return false;
        }
        let last = self.events[(self.first + self.count - 1) % WAITING_EVENTS];
        matches!(
            (last, event),
            (Some(Event::Pause), Event::Resume) | (Some(Event::Resume), Event::Pause)
        )
    }

    const fn has_news_already(&mut self, event: Event) -> bool {
        let mut nth = 0;
        while nth < self.count {
            let place = &mut self.events[(self.first + nth) % WAITING_EVENTS];
            match (&place, event) {
                (Some(Event::Settings(_)), Event::Settings(_)) => {
                    *place = Some(event);
                    return true;
                }
                (Some(Event::Place), Event::Place)
                | (Some(Event::List), Event::List)
                | (Some(Event::Texts), Event::Texts) => return true,
                _ => nth += 1,
            }
        }
        false
    }

    const fn ignores(&mut self, touch: Touch) -> bool {
        let is_crowded = self.count >= WAITING_EVENTS - ROOM_FOR_ENDINGS;
        let finger = 1_u32.unbounded_shl(touch.finger as u32);
        if matches!(touch.phase, Phase::Down) {
            self.ignored_fingers &= !finger;
            if is_crowded {
                self.ignored_fingers |= finger;
            }
        }
        let is_ignored = self.ignored_fingers & finger != 0;
        is_ignored || (is_crowded && matches!(touch.phase, Phase::Move))
    }

    const fn pop(&mut self) -> Option<Event> {
        let event = self.events[self.first].take();
        if event.is_some() {
            self.first = (self.first + 1) % WAITING_EVENTS;
            self.count -= 1;
        }
        event
    }
}

impl Orders {
    fn next(&mut self) -> Option<Order> {
        if take(&mut self.must_lock) {
            return Some(Order::Lock);
        }
        if let Some((attempt, passcode)) = self.attempt.take() {
            return Some(match attempt {
                Attempt::Create => Order::Create(passcode),
                Attempt::Unlock => Order::Unlock(passcode),
                Attempt::Renew => Order::Renew(passcode),
            });
        }
        if take(&mut self.must_check) {
            return Some(Order::Check);
        }
        if let Some(word) = self.settings.take() {
            return Some(Order::KeepSettings(word));
        }
        for (place, word) in (0..).zip(&mut self.alarms) {
            if let Some(word) = word.take() {
                return Some(Order::KeepAlarm { place, word });
            }
        }
        if let Some(decision) = self.decision.take() {
            return Some(decision);
        }
        for (slot, must_disconnect) in (0..).zip(&mut self.must_disconnect) {
            if take(must_disconnect) {
                return Some(Order::Disconnect(slot));
            }
        }
        if let HandOver::Wanted(order) = self.copy {
            self.copy = HandOver::Started;
            return Some(order);
        }
        if let Some(change) = self.change.take() {
            return Some(change);
        }
        if take(&mut self.must_list) {
            return Some(Order::List);
        }
        let mut grants = self.grants.iter_mut();
        grants.find_map(Option::take).map(Order::Grant)
    }
}

impl Picked {
    const EMPTY: Self = Self {
        bytes: [0; LONGEST_PICKED],
        length: 0,
        reader: None,
        passes: None,
    };

    fn seen_by(&self, surface: Surface) -> &[u8] {
        if self.reader.map(Surface::App) == Some(surface) {
            &self.bytes[..self.length]
        } else {
            &[]
        }
    }

    fn take(&mut self, place: u64, words: [u64; 2]) {
        let [first, second] = words.map(u64::to_le_bytes);
        let part = [first, second];
        let part = part.as_flattened();
        let room = usize::try_from(place)
            .ok()
            .and_then(|place| self.bytes.chunks_exact_mut(part.len()).nth(place));
        if let Some(room) = room {
            room.copy_from_slice(part);
        }
    }

    fn end(&mut self, length: u64) {
        let length = usize::try_from(length).unwrap_or(usize::MAX);
        self.length = if length > LONGEST_PICKED { 0 } else { length };
    }
}

impl fmt::Write for Place {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.length + text.len();
        let room = self.bytes.get_mut(self.length..end).ok_or(fmt::Error)?;
        room.copy_from_slice(text.as_bytes());
        self.length = end;
        Ok(())
    }
}

impl Effects {
    const fn new() -> Self {
        Self {
            all: [None; MOST_EFFECTS],
            count: 0,
        }
    }

    const fn push(&mut self, effect: Effect) {
        self.all[self.count] = Some(effect);
        self.count += 1;
    }
}

fn main(_: u64) {
    let side = |pixels: usize| i32::try_from(pixels).unwrap_or(0);
    let edges = Edges::new(side(WIDTH), side(HEIGHT), side(BAR), side(STRIP));
    let mut system = System {
        guard: Guard::NEW,
        light: Light::On {
            left: Preferences::NEW.screen_time(),
        },
        preferences: Preferences::NEW,
        orders: Orders::default(),
        tickets: [None; APPS],
        shell: Shell::new(edges).locked(),
        background: Background::EMPTY,
        background_rested_at: milliseconds(),
        waiting: [Waiting::EMPTY; SURFACES],
        place: Place {
            bytes: [0; LONGEST_PLACE],
            length: 0,
        },
        picked: Picked::EMPTY,
        offered: Picked::EMPTY,
        offered_by: None,
        alarms: Alarms::NONE,
        kept_alarms: [0; ALARMS],
        ringer: Ringer::Quiet,
        speaker_plays: false,
        chime: Chime::rested(),
        waiting_texts: Latest::NONE,
        texts: NewTexts::NONE,
        home_runs: true,
        damage: Some(edges.screen),
        display: Care::HEALTHY,
        touch: Care::HEALTHY,
        button: Care::HEALTHY,
        storage: Care::HEALTHY,
        stalled: 0,
        has_more_touches: false,
        pressed_at: 0,
        now: milliseconds(),
        drawn_at: 0,
    };
    system.apply(Effect::Report);
    loop {
        system.turn();
    }
}

fn unix_milliseconds() -> u64 {
    unix_time_ns() / 1_000_000
}

fn milliseconds() -> u64 {
    ticks_to_ns(ticks()) / NANOSECONDS_PER_MILLISECOND
}

const fn number(surface: Surface) -> usize {
    match surface {
        Surface::Home => 0,
        Surface::App(slot) => slot.0 as usize + 1,
    }
}

fn surface(badge: u64) -> Option<Surface> {
    let number = u8::try_from(badge).ok()?;
    match number {
        0 => Some(Surface::Home),
        _ if usize::from(number) < SURFACES => Some(Surface::App(AppSlot(number - 1))),
        _ => None,
    }
}

const fn endpoint(surface: Surface) -> Slot {
    Slot(FIRST_SURFACE + number(surface) as u64)
}

const fn process(surface: Surface) -> Slot {
    Slot(FIRST_SUPERVISED + number(surface) as u64)
}

fn start(surface: Surface, argument: u64) {
    stop(process(surface));
    restart(process(surface), argument);
}

fn start_again(driver: Slot) {
    stop(driver);
    restart(driver, 0);
}

fn play(tone: Tone) -> bool {
    if is_stopped(SPEAKER_PROCESS) {
        restart(SPEAKER_PROCESS, 0);
    }
    has_answered(SpeakerService(SPEAKER).play(tone))
}

fn has_answered(answer: Option<bool>) -> bool {
    if answer.is_none() {
        stop(SPEAKER_PROCESS);
    }
    answer.is_some()
}

fn area(rectangle: Rectangle) -> Area {
    let side = |pixels: usize| i32::try_from(pixels).unwrap_or(0);
    Area {
        left: side(rectangle.left),
        top: side(rectangle.top),
        right: side(rectangle.right),
        bottom: side(rectangle.bottom),
    }
}

fn pixel(surface: Surface, x: i32, y: i32) -> u32 {
    let (Ok(column), Ok(row)) = (usize::try_from(x), usize::try_from(y)) else {
        return BLANK;
    };
    if column >= WIDTH || row >= HEIGHT {
        return BLANK;
    }
    let picture = SURFACES_TO_READ + number(surface) * SURFACE_SPACING;
    let pixel = (picture as *const u32).wrapping_add(row * WIDTH + column);
    unsafe { pixel.read_volatile() }
}

impl System {
    fn turn(&mut self) {
        let request = receive_until(REQUESTS, self.deadline());
        if request.status == Status::Completed && request.badge == TEXTS {
            reply(Message::default());
            let waiting = u32::try_from(request.message.0[1]).unwrap_or(u32::MAX);
            self.waiting_texts.learn(waiting);
        } else if request.status == Status::Completed {
            self.respond(&request);
        }
        self.pass_time();
        if request.status == Status::Notified || self.has_more_touches {
            self.collect_touches();
            self.notice_button();
            self.notice_stopped();
        }
        self.revive_drivers();
        self.rest_background();
        self.hear_about_texts();
        self.keep_alarms();
        self.sound();
        self.show();
    }

    fn hear_about_texts(&mut self) {
        let Some(waiting) = self.waiting_texts.take() else {
            return;
        };
        if self.texts.count(waiting)
            && !self.ringer.is_loud()
            && self.chime.may_sound(milliseconds())
        {
            play(Tone::Message);
        }
        self.apply(Effect::Report);
        self.tell_messages();
    }

    fn keep_alarms(&mut self) {
        let words = self.alarms.to_words(unix_milliseconds());
        let places = self.kept_alarms.iter_mut().zip(&mut self.orders.alarms);
        for ((kept, order), word) in places.zip(words) {
            if *kept != word {
                *kept = word;
                *order = Some(word);
                notify(KEEPER_ENDPOINT);
            }
        }
    }

    fn deadline(&self) -> u64 {
        let is_on = self.light.is_on();
        let changes = [
            self.shell.next_change(),
            self.guard.next_change().filter(|_| is_on),
            self.light.next_change(),
            self.alarms.next_change(),
            self.ringer.next_change(),
            self.background.next_change(),
            self.waiting_texts.next_change(),
            self.display.next_change(),
            self.touch.next_change(),
            self.button.next_change(),
            self.storage.next_change(),
        ];
        if self.has_more_touches {
            return ticks();
        }
        let longest = if is_on {
            LONGEST_SLEEP
        } else {
            LONGEST_DARKNESS
        };
        let wanted = match changes.into_iter().flatten().min() {
            Some(0) => MILLISECONDS_PER_FRAME,
            Some(change) => change.min(longest),
            None => longest,
        };
        let wanted = if is_on && self.damage.is_some() && !self.display.is_broken() {
            wanted.min(MILLISECONDS_PER_FRAME)
        } else {
            wanted
        };
        ticks() + u64::from(wanted) * ticks_per_second() / 1000
    }

    fn change(&mut self, work: impl FnOnce(&mut Shell<APPS>, &mut Effects)) {
        let mut effects = Effects::new();
        work(&mut self.shell, &mut effects);
        for effect in effects.all.into_iter().flatten() {
            self.apply(effect);
        }
    }

    fn rest_background(&mut self) {
        let elapsed = u32::try_from(self.now - self.background_rested_at).unwrap_or(u32::MAX);
        self.background_rested_at = self.now;
        self.background
            .advance(&self.shell, elapsed, |turn| match turn {
                Turn::Freeze(slot) => {
                    freeze(process(Surface::App(slot)));
                }
                Turn::Thaw(slot) => {
                    thaw(process(Surface::App(slot)));
                }
            });
    }

    fn pass_time(&mut self) {
        let now = milliseconds();
        let elapsed = u32::try_from(now - self.now).unwrap_or(u32::MAX);
        if elapsed > 0 {
            self.now = now;
            let waited = elapsed.saturating_sub(take(&mut self.stalled));
            self.change(|shell, effects| shell.advance(waited, |effect| effects.push(effect)));
            self.ringer.advance(elapsed);
            self.waiting_texts.advance(elapsed);
            self.display.advance(elapsed);
            self.touch.advance(elapsed);
            self.button.advance(elapsed);
            self.storage.advance(elapsed);
            let has_rung = self.alarms.advance(elapsed);
            if self.guard.advance(elapsed) | has_rung {
                self.apply(Effect::Report);
            }
            if self.light.advance(elapsed) {
                self.darken();
            }
            if has_rung {
                self.ringer.start();
                self.wake();
            }
        }
    }

    fn darken(&mut self) {
        self.light.darken();
        self.lock();
        self.change(|shell, effects| shell.darken(|effect| effects.push(effect)));
        self.turn_display(false);
    }

    fn turn_display(&mut self, is_on: bool) {
        let answer = self.ask_driver(|| Screen(DISPLAY).turn(is_on));
        if answer.is_err() {
            self.display.broke();
        }
    }

    fn ask_driver<Answer>(&mut self, ask: impl FnOnce() -> Answer) -> Answer {
        let asked_at = milliseconds();
        let answer = ask();
        let waited = u32::try_from(milliseconds() - asked_at).unwrap_or(u32::MAX);
        self.stalled = self.stalled.saturating_add(waited);
        answer
    }

    fn check_storage_again(&mut self) {
        if is_stopped(KEEPER_PROCESS) {
            restart(KEEPER_PROCESS, 0);
        } else {
            self.orders.must_check = true;
            notify(KEEPER_ENDPOINT);
        }
    }

    fn revive_drivers(&mut self) {
        if self.display.must_revive() {
            start_again(DISPLAY_PROCESS);
            self.turn_display(self.light.is_on());
            self.damage = Some(self.shell.edges().screen);
        }
        if self.touch.must_revive() {
            start_again(TOUCH_PROCESS);
            self.change(|shell, effects| shell.forget_fingers(|effect| effects.push(effect)));
        }
        if self.button.must_revive() {
            start_again(BUTTON_PROCESS);
        }
        if self.storage.must_revive() {
            self.check_storage_again();
        }
    }

    fn wake(&mut self) {
        if self.light.wake() {
            self.change(|shell, effects| shell.wake(|effect| effects.push(effect)));
        }
    }

    fn notice_button(&mut self) {
        if self.button.is_broken() {
            return;
        }
        let Ok(presses) = self.ask_driver(|| ButtonService(BUTTON).take_presses()) else {
            self.button.broke();
            return;
        };
        if presses == 0 || self.now < self.pressed_at + REST_BETWEEN_PRESSES {
            return;
        }
        self.pressed_at = self.now;
        let was_loud = self.ringer.mute();
        if self.light == Light::Off {
            self.wake();
        } else if !was_loud {
            self.darken();
        }
    }

    fn sound(&mut self) {
        if self.alarms.ringing().next().is_none() {
            self.ringer.mute();
        }
        let is_loud = self.ringer.is_loud();
        if is_loud
            && self.speaker_plays
            && is_stopped(SPEAKER_PROCESS)
            && self.ringer.may_revive_speaker()
        {
            self.speaker_plays = false;
        }
        if is_loud == self.speaker_plays {
            return;
        }
        self.speaker_plays = is_loud;
        if !is_loud {
            has_answered(SpeakerService(SPEAKER).silence());
        } else if !play(Tone::Alarm) {
            self.ringer.speaker_did_not_answer();
        }
    }

    fn must_draw_again(&mut self) -> bool {
        if !self.light.home_answered(self.preferences.screen_time()) {
            return false;
        }
        let is_drawn = self.light.is_on();
        if is_drawn {
            self.turn_display(true);
        } else {
            notify(endpoint(Surface::Home));
        }
        !is_drawn
    }

    fn respond(&mut self, request: &Received) {
        if request.badge == KEEPER {
            self.respond_to_keeper(request);
            return;
        }
        let Some(from) = surface(request.badge) else {
            reply(Message::default());
            return;
        };
        let [kind, first, second, third] = request.message.0;
        let app = u32::try_from(first).map(AppId).ok();
        if from == Surface::Home
            && let Some(is_done) = self.serve_home(kind, [first, second, third])
        {
            reply(Message([u64::from(is_done), 0, 0, 0]));
            return;
        }
        let wanted = match kind {
            NEXT => {
                let event = self.waiting[number(from)].pop();
                reply(Event::to_message(event));
                if event.is_some() {
                    self.shell.took_event(from);
                } else if from != Surface::Home || !self.must_draw_again() {
                    self.shell.answered(from);
                }
                return;
            }
            DREW => {
                reply(Message::default());
                if let Some(changed) = Rectangle::from_words(first, second) {
                    self.change(|shell, effects| {
                        shell.drew(from, area(changed), |effect| effects.push(effect));
                    });
                }
                return;
            }
            READ_PLACE if from == Surface::Home => {
                reply(part_of(&self.place.bytes[..self.place.length], first));
                return;
            }
            READ_SETTINGS | CHANGE_SETTINGS | CHANGE_PASSCODE | KEEP_PASSCODE => {
                let answer = self.use_settings(from, kind, first);
                reply(Message([answer, 0, 0, 0]));
                return;
            }
            DECIDE_TO_CONNECT => {
                let is_done = app.is_some_and(|app| self.decide_to_connect(from, app, second == 1));
                reply(Message([u64::from(is_done), 0, 0, 0]));
                return;
            }
            STORE_CLOSED => {
                reply(Message::default());
                if self.guard.is_open() {
                    self.orders.must_check = true;
                    notify(KEEPER_ENDPOINT);
                }
                return;
            }
            READ_PICKED => {
                reply(part_of(self.picked.seen_by(from), first));
                return;
            }
            READ_OFFERED => {
                reply(part_of(self.offered.seen_by(from), first));
                return;
            }
            SET_ALARM | CANCEL_ALARM | SILENCE => {
                let is_done = self.change_alarms(kind, from, first);
                reply(Message([u64::from(is_done), 0, 0, 0]));
                return;
            }
            GIVE => {
                reply(Message::default());
                self.take_part(from, first, [second, third]);
                return;
            }
            END_PICK => {
                self.end_pick(from, first, second);
                Some(Request::EndPick)
            }
            PICK => self.wanted_picker(from, first, second),
            MAKE_ROOM => Some(Request::MakeRoom),
            DARK_BARS => Some(Request::DarkBars(first == 1)),
            ASK_TO_REMOVE => app.map(Request::AskToRemove),
            LAUNCH => app.map(Request::Open),
            CLOSE => app.map(Request::Close),
            GO_HOME => Some(Request::GoHome),
            DISMISS => Some(Request::Dismiss),
            _ => None,
        };
        let mut is_allowed = false;
        self.change(|shell, effects| {
            is_allowed = wanted
                .is_some_and(|wanted| shell.request(from, wanted, |effect| effects.push(effect)));
        });
        reply(Message([u64::from(is_allowed), 0, 0, 0]));
    }

    fn serve_home(&mut self, kind: u64, words: [u64; 3]) -> Option<bool> {
        Some(match kind {
            LOCK => self.shell.in_front() == Surface::Home && self.lock(),
            UNLOCK => self.unlock(words),
            INSTALL | DECLINE | REMOVE => {
                self.change_apps(kind, u32::try_from(words[0]).map(AppId).ok())
            }
            PLACE_WIDGET | TAKE_WIDGET | OPEN_WIDGET | HIDE_LIVE => self.use_widgets(kind, words),
            _ => return None,
        })
    }

    fn respond_to_keeper(&mut self, request: &Received) {
        let [kind, first, second, _] = request.message.0;
        if kind == NEXT_ORDER {
            reply(Order::to_message(self.orders.next()));
            return;
        }
        if kind == READ_OFFERED {
            reply(part_of(&self.offered.bytes[..self.offered.length], first));
            return;
        }
        reply(Message::default());
        if kind == REPORT
            && let Some(outcome) = outcome_from(first)
        {
            self.learn(outcome, u8::try_from(second).unwrap_or(u8::MAX));
            return;
        }
        if kind == KNOWN_SETTINGS {
            if let Some(preferences) = Preferences::from_word(first)
                && self.orders.settings.is_none()
            {
                self.follow(preferences);
            }
            return;
        }
        if kind == KNOWN_ALARM {
            if let Ok(place) = usize::try_from(first)
                && let Some(kept) = self.kept_alarms.get_mut(place)
            {
                *kept = second;
                self.alarms.restore(place, second, unix_milliseconds());
            }
            return;
        }
        if kind == LISTED {
            self.send(Surface::Home, Event::List);
            return;
        }
        if kind == WANTS_TO_CONNECT {
            if let (Ok(slot), Ok(app)) = (u8::try_from(first), u32::try_from(second)) {
                let from = Surface::App(AppSlot(slot));
                self.change(|shell, effects| {
                    shell.request(from, Request::AskToConnect(AppId(app)), |effect| {
                        effects.push(effect);
                    });
                });
            }
            return;
        }
        if kind == COPIED {
            self.orders.copy = HandOver::Nothing;
            if first != 1 {
                self.picked.length = 0;
            }
            if let Some(reader) = self.picked.reader {
                self.send(Surface::App(reader), Event::Picked);
            }
            return;
        }
        let Ok(slot) = u8::try_from(first) else {
            return;
        };
        let Some(place) = self.tickets.get_mut(usize::from(slot)) else {
            return;
        };
        let Some(ticket) = place.take_if(|ticket| ticket.0 == second) else {
            return;
        };
        let surface = Surface::App(AppSlot(slot));
        if kind == READY {
            self.send(surface, Event::Storage(ticket));
            let is_quiet = self.alarms.ringing().next().is_none();
            self.change(|shell, effects| {
                shell.go_back(AppSlot(slot), is_quiet, |effect| effects.push(effect));
            });
        } else if kind == CANT_OPEN {
            stop(process(surface));
            self.stopped(surface);
        }
    }

    fn tell_messages(&mut self) {
        for slot in (0..).map(AppSlot).take(APPS) {
            if self.shell.app_in(slot) == Some(MESSAGES) {
                self.send(Surface::App(slot), Event::Texts);
            }
        }
    }

    fn take_part(&mut self, from: Surface, place: u64, words: [u64; 2]) {
        if self.is_picker(from) {
            self.picked.take(place, words);
        } else if let Surface::App(slot) = from
            && self.shell.in_front() == from
            && matches!(self.orders.copy, HandOver::Nothing)
        {
            if self.offered_by != Some(slot) {
                self.offered = Picked::EMPTY;
                self.offered_by = Some(slot);
            }
            self.offered.take(place, words);
        }
    }

    fn wanted_picker(&mut self, from: Surface, picker: u64, offered: u64) -> Option<Request> {
        let picker = *PICKERS.get(usize::try_from(picker).ok()?)?;
        let is_busy = !matches!(self.orders.copy, HandOver::Nothing);
        if is_busy || self.shell.in_front() != from || self.is_picker(from) {
            return None;
        }
        self.offered.reader = None;
        self.offered.end(offered);
        let is_own = self.offered_by.map(Surface::App) == Some(from);
        (offered == 0 || is_own && self.offered.length > 0).then_some(Request::Pick(picker))
    }

    fn end_pick(&mut self, from: Surface, length: u64, passes: u64) {
        let Surface::App(slot) = from else { return };
        if !self.is_picker(from) {
            return;
        }
        let picker = self.shell.app_in(slot);
        let passes = match (passes, self.offered.length > 0) {
            (0, false) => None,
            (GIVES_FILE, false) => picker.map(Pass::Gives),
            (KEEPS_FILE, true) => picker.map(Pass::Keeps),
            _ => {
                self.picked.end(0);
                return;
            }
        };
        self.picked.end(length);
        self.picked.passes = passes;
    }

    fn use_settings(&mut self, from: Surface, kind: u64, word: u64) -> u64 {
        match kind {
            READ_SETTINGS => self.preferences.to_word(),
            CHANGE_SETTINGS => u64::from(self.change_settings(from, word)),
            CHANGE_PASSCODE => u64::from(self.change_passcode(from)),
            _ => u64::from(self.keep_passcode(from)),
        }
    }

    fn change_settings(&mut self, from: Surface, word: u64) -> bool {
        let wanted = Preferences::from_word(word);
        let Some(wanted) = wanted.filter(|_| self.shell.may_change_settings(from)) else {
            return false;
        };
        if wanted != self.preferences {
            self.follow(wanted);
            self.orders.settings = Some(word);
            notify(KEEPER_ENDPOINT);
        }
        true
    }

    fn follow(&mut self, preferences: Preferences) {
        self.preferences = preferences;
        self.light.touched(preferences.screen_time());
        self.send(Surface::Home, Event::Settings(preferences));
        for slot in (0..).map(AppSlot).take(APPS) {
            if self.shell.app_in(slot).is_some() {
                self.send(Surface::App(slot), Event::Settings(preferences));
            }
        }
    }

    fn change_passcode(&mut self, from: Surface) -> bool {
        let is_allowed = self.shell.may_change_settings(from) && self.guard.renew();
        if is_allowed {
            self.hide_everything();
        }
        is_allowed
    }

    fn keep_passcode(&mut self, from: Surface) -> bool {
        let is_kept = from == Surface::Home && self.guard.keep_passcode();
        if is_kept {
            self.show_everything();
        }
        is_kept
    }

    fn change_alarms(&mut self, kind: u64, from: Surface, value: u64) -> bool {
        self.pass_time();
        let value = u32::try_from(value).ok();
        if kind != SILENCE {
            let wait = value.filter(|_| kind == SET_ALARM);
            return self.alarms.set(&self.shell, from, wait);
        }
        if from != Surface::Home {
            return false;
        }
        if let Some(app) = value.map(AppId) {
            self.alarms.silence(app);
            self.apply(Effect::Report);
        }
        true
    }

    fn change_apps(&mut self, kind: u64, app: Option<AppId>) -> bool {
        let may_change = !self.shell.is_locked()
            && self.shell.in_front() == Surface::Home
            && self.orders.change.is_none();
        if !may_change {
            return false;
        }
        self.orders.change = match (kind, app) {
            (INSTALL, app) => {
                if let Some(app) = app {
                    self.close(app);
                }
                Some(Order::Install)
            }
            (DECLINE, _) => Some(Order::Decline),
            (_, Some(app)) => {
                self.alarms.forget(app);
                self.close(app);
                Some(Order::Remove(app.0))
            }
            _ => return false,
        };
        notify(KEEPER_ENDPOINT);
        true
    }

    fn decide_to_connect(&mut self, from: Surface, app: AppId, is_allowed: bool) -> bool {
        if self.orders.decision.is_some() || !self.shell.may_decide(from, app) {
            return false;
        }
        self.orders.decision = Some(Order::DecideToConnect {
            app: app.0,
            is_allowed,
        });
        notify(KEEPER_ENDPOINT);
        self.change(|shell, effects| {
            shell.request(from, Request::LetConnect(app), |effect| {
                effects.push(effect);
            });
        });
        true
    }

    fn use_widgets(&mut self, kind: u64, words: [u64; 3]) -> bool {
        let [first, index, extent] = words;
        let is_free = !self.shell.is_locked() && self.shell.in_front() == Surface::Home;
        let Some(number) = u32::try_from(first).ok().filter(|_| is_free) else {
            return false;
        };
        if kind == OPEN_WIDGET {
            return self.open_widget(AppId(number), Event::Widget { index, extent });
        }
        if self.orders.change.is_some() {
            return false;
        }
        self.orders.change = Some(match kind {
            PLACE_WIDGET => Order::PlaceWidget {
                app: number,
                index,
                extent,
            },
            TAKE_WIDGET => Order::TakeWidget(number),
            _ => Order::HideLive(number),
        });
        notify(KEEPER_ENDPOINT);
        true
    }

    fn open_widget(&mut self, app: AppId, event: Event) -> bool {
        self.change(|shell, effects| {
            shell.request(Surface::Home, Request::Open(app), |effect| {
                effects.push(effect);
            });
        });
        let Surface::App(slot) = self.shell.in_front() else {
            return false;
        };
        let is_open = self.shell.app_in(slot) == Some(app);
        if is_open {
            self.send(Surface::App(slot), event);
        }
        is_open
    }

    fn close(&mut self, app: AppId) {
        self.change(|shell, effects| {
            shell.request(Surface::Home, Request::Close(app), |effect| {
                effects.push(effect);
            });
        });
    }

    fn order_store(&mut self, slot: u8, AppId(app): AppId, is_new: bool) {
        let Some([first, ..]) = random_words() else {
            return;
        };
        let ticket = Ticket(first);
        self.tickets[usize::from(slot)] = Some(ticket);
        let place = &mut self.orders.grants[usize::from(slot)];
        let needs_package = is_new || place.is_some_and(|grant| grant.needs_package);
        *place = Some(Grant {
            slot,
            app,
            ticket,
            needs_package,
        });
        notify(KEEPER_ENDPOINT);
    }

    fn forget_store(&mut self, slot: u8) {
        self.tickets[usize::from(slot)] = None;
        self.orders.grants[usize::from(slot)] = None;
        self.orders.must_disconnect[usize::from(slot)] = true;
        notify(KEEPER_ENDPOINT);
    }

    fn lock(&mut self) -> bool {
        let is_done = self.guard.close();
        if is_done {
            self.hide_everything();
        }
        is_done
    }

    fn hide_everything(&mut self) {
        self.orders.must_lock = true;
        notify(KEEPER_ENDPOINT);
        self.change(|shell, effects| shell.lock(|effect| effects.push(effect)));
    }

    fn show_everything(&mut self) {
        self.change(|shell, effects| shell.unlock(|effect| effects.push(effect)));
        for slot in (0..).take(APPS) {
            if let Some(app) = self.shell.app_in(AppSlot(slot)) {
                self.order_store(slot, app, false);
            }
        }
    }

    fn unlock(&mut self, words: [u64; 3]) -> bool {
        let Some(passcode) = Passcode::from_words(words) else {
            return false;
        };
        if !is_passcode(passcode.bytes()) {
            return false;
        }
        let Some(attempt) = self.guard.attempt() else {
            return false;
        };
        self.orders.attempt = Some((attempt, passcode));
        notify(KEEPER_ENDPOINT);
        self.apply(Effect::Report);
        true
    }

    fn learn(&mut self, outcome: Outcome, wrong_tries: u8) {
        let was_open = self.guard.is_open();
        self.guard.learn(outcome);
        self.guard.recall(wrong_tries);
        if self.guard.key() == Key::Failed {
            self.storage.broke();
        }
        if self.guard.has_opened_store() && !self.light.is_on() {
            self.lock();
        } else if self.guard.is_open() && !was_open {
            self.show_everything();
        } else if was_open && !self.guard.is_open() {
            self.change(|shell, effects| shell.lock(|effect| effects.push(effect)));
        } else {
            self.apply(Effect::Report);
        }
    }

    fn is_picker(&self, surface: Surface) -> bool {
        matches!(surface, Surface::App(slot) if self.shell.picks_for(slot).is_some())
    }

    fn start_app(&mut self, slot: AppSlot, app: AppId, purpose: u64) {
        let surface = Surface::App(slot);
        if self.picked.reader == Some(slot) || purpose == PICKING {
            self.picked = Picked::EMPTY;
        }
        self.waiting[number(surface)] = Waiting::EMPTY;
        start(surface, (u64::from(app.0) + 1) | purpose);
        self.order_store(slot.0, app, true);
    }

    fn collect_touches(&mut self) {
        self.has_more_touches = false;
        if self.touch.is_broken() {
            return;
        }
        for _ in 0..MOST_TOUCHES_PER_TURN {
            let touch = match self.ask_driver(|| TouchService(TOUCH).next_touch()) {
                Ok(Some(TimedTouch { touch, .. })) => touch,
                Ok(None) => return,
                Err(NoAnswer) => {
                    self.touch.broke();
                    return;
                }
            };
            if !self.light.is_on() {
                continue;
            }
            self.light.touched(self.preferences.screen_time());
            let contact = Contacted {
                finger: touch.finger,
                phase: match touch.phase {
                    Phase::Down => Contact::Down,
                    Phase::Move => Contact::Move,
                    Phase::Up => Contact::Up,
                    Phase::Cancel => Contact::Cancel,
                },
                x: i32::try_from(touch.x).unwrap_or(0),
                y: i32::try_from(touch.y).unwrap_or(0),
            };
            self.change(|shell, effects| shell.touch(contact, |effect| effects.push(effect)));
        }
        self.has_more_touches = true;
    }

    fn notice_stopped(&mut self) {
        if self.home_runs && is_stopped(process(Surface::Home)) {
            self.home_runs = false;
            self.stopped(Surface::Home);
        }
        for (driver, care) in [
            (DISPLAY_PROCESS, &mut self.display),
            (TOUCH_PROCESS, &mut self.touch),
            (BUTTON_PROCESS, &mut self.button),
        ] {
            if is_stopped(driver) {
                care.broke();
            }
        }
        if is_stopped(KEEPER_PROCESS) {
            self.learn(Outcome::Failed, 0);
        }
        for slot in (0..).map(AppSlot).take(APPS) {
            let surface = Surface::App(slot);
            if self.shell.app_in(slot).is_some() && is_stopped(process(surface)) {
                self.stopped(surface);
            }
        }
    }

    fn stopped(&mut self, surface: Surface) {
        if let Surface::App(slot) = surface {
            self.forget_store(slot.0);
        }
        self.change(|shell, effects| shell.stopped(surface, |effect| effects.push(effect)));
    }

    fn apply(&mut self, effect: Effect) {
        match effect {
            Effect::Start(slot, app) => self.start_app(slot, app, 0),
            Effect::StartPicker(slot, app) => {
                self.offered.reader = Some(slot);
                self.start_app(slot, app, PICKING);
            }
            Effect::PickEnded(asker) => {
                self.picked.reader = Some(asker);
                let order = self.shell.app_in(asker).and_then(|AppId(asker)| {
                    Some(match self.picked.passes.take()? {
                        Pass::Gives(AppId(from)) => Order::Copy {
                            from,
                            to: asker,
                            is_offer: false,
                        },
                        Pass::Keeps(AppId(to)) => Order::Copy {
                            from: asker,
                            to,
                            is_offer: true,
                        },
                    })
                });
                if let Some(order) = order {
                    self.orders.copy = HandOver::Wanted(order);
                    notify(KEEPER_ENDPOINT);
                } else {
                    self.send(Surface::App(asker), Event::Picked);
                }
            }
            Effect::Stop(slot) => {
                stop(process(Surface::App(slot)));
                self.forget_store(slot.0);
            }
            Effect::Pause(surface) => self.send(surface, Event::Pause),
            Effect::Resume(surface) => self.send(surface, Event::Resume),
            Effect::Touch(surface, touch) => {
                let side = |pixels: i32| u32::try_from(pixels).unwrap_or(0);
                let touch = Touch {
                    finger: touch.finger,
                    phase: match touch.phase {
                        Contact::Down => Phase::Down,
                        Contact::Move => Phase::Move,
                        Contact::Up => Phase::Up,
                        Contact::Cancel => Phase::Cancel,
                    },
                    x: side(touch.x),
                    y: side(touch.y),
                };
                let milliseconds = self.now;
                self.send(
                    surface,
                    Event::Touch(TimedTouch {
                        touch,
                        milliseconds,
                    }),
                );
            }
            Effect::StopHome => {
                self.home_runs = false;
                stop(process(Surface::Home));
            }
            Effect::StartHome => {
                self.waiting[number(Surface::Home)] = Waiting::EMPTY;
                start(Surface::Home, 0);
                if self.light == Light::Off {
                    self.send(Surface::Home, Event::Pause);
                }
                self.home_runs = true;
                self.orders.must_list = true;
                notify(KEEPER_ENDPOINT);
            }
            Effect::Report => {
                self.alarms.silence_seen(&self.shell);
                self.texts.see(&self.shell);
                self.place.length = 0;
                let _ = write!(
                    self.place,
                    "{}",
                    Report(&self.shell, &self.guard, &self.alarms, &self.texts)
                );
                self.send(Surface::Home, Event::Place);
            }
            Effect::Draw(area) => {
                self.damage = Some(self.damage.map_or(area, |damage| damage.union(&area)));
            }
        }
    }

    fn send(&mut self, surface: Surface, event: Event) {
        if surface == Surface::Home {
            self.light.home_has_news();
        }
        if let Surface::App(slot) = surface
            && self.background.has_news(slot)
        {
            thaw(process(surface));
        }
        if self.waiting[number(surface)].push(event) {
            notify(endpoint(surface));
        } else {
            stop(process(surface));
        }
    }

    fn show(&mut self) {
        let is_hidden = !self.light.is_on()
            || self.display.is_broken()
            || self.now < self.drawn_at + u64::from(MILLISECONDS_PER_FRAME);
        let Some(damage) = self.damage.filter(|_| !is_hidden) else {
            return;
        };
        self.damage = None;
        self.drawn_at = self.now;
        let mut screen = Screen(DISPLAY);
        let paper = if self.preferences.colors.are_dark(minute_of_day()) {
            DARK_PAPER
        } else {
            BLANK
        };
        self.shell.compose(damage, paper, pixel, |x, y, color| {
            if let (Ok(column), Ok(row)) = (usize::try_from(x), usize::try_from(y)) {
                screen.draw(column, row, color);
            }
        });
        let side = |pixels: i32| usize::try_from(pixels).unwrap_or(0);
        let changed = Rectangle {
            left: side(damage.left),
            top: side(damage.top),
            right: side(damage.right),
            bottom: side(damage.bottom),
        };
        if self.ask_driver(|| screen.show(changed)).is_err() {
            self.display.broke();
        }
    }
}
