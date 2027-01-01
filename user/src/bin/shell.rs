#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_shell::{
    AppId, Area, Edges, Effect, Phase as Contact, Report, Request, Shell, Slot as AppSlot, Surface,
    Touch as Contacted,
};
use choscormobile_user::clock::{ticks, ticks_per_second, ticks_to_ns};
use choscormobile_user::kernel::{Received, is_stopped};
use choscormobile_user::kernel::{Slot, notify, receive_until, reply, restart, stop};
use choscormobile_user::layout::SURFACES_TO_READ;
use choscormobile_user::screen::{HEIGHT, Rectangle, Screen, WIDTH};
use choscormobile_user::shell::{
    APPS, BAR, CLOSE, DISMISS, DREW, Event, GO_HOME, LAUNCH, NEXT, PLACE_BYTES_PER_MESSAGE,
    READ_PLACE, STRIP, SURFACE_SPACING, SURFACES,
};
use choscormobile_user::touch::{Phase, TimedTouch, Touch, TouchService};
use core::fmt::{self, Write as _};

const REQUESTS: Slot = Slot(0);
const DISPLAY: Slot = Slot(1);
const TOUCH: Slot = Slot(2);
const FIRST_SURFACE: u64 = 3;
const FIRST_SUPERVISED: u64 = FIRST_SURFACE + SURFACES as u64;
const BLANK: u32 = 0xFFFF_FFFF;
const LONGEST_SLEEP: u32 = 60_000;
const MILLISECONDS_PER_FRAME: u32 = 16;
const NANOSECONDS_PER_MILLISECOND: u64 = 1_000_000;
const WAITING_EVENTS: usize = 64;
const ROOM_FOR_ENDINGS: usize = 32;
const MOST_EFFECTS: usize = 64;
const LONGEST_PLACE: usize = 512;

choscormobile_user::program!(main);

struct Waiting {
    events: [Option<Event>; WAITING_EVENTS],
    first: usize,
    count: usize,
}

struct Place {
    bytes: [u8; LONGEST_PLACE],
    length: usize,
}

struct Effects {
    all: [Option<Effect>; MOST_EFFECTS],
    count: usize,
}

struct System {
    shell: Shell<APPS>,
    waiting: [Waiting; SURFACES],
    place: Place,
    home_runs: bool,
    damage: Option<Area>,
    now: u64,
    drawn_at: u64,
}

impl Waiting {
    const EMPTY: Self = Self {
        events: [None; WAITING_EVENTS],
        first: 0,
        count: 0,
    };

    const fn push(&mut self, event: Event) -> bool {
        let is_move = matches!(
            event,
            Event::Touch(TimedTouch {
                touch: Touch {
                    phase: Phase::Move,
                    ..
                },
                ..
            })
        );
        if is_move && self.count >= WAITING_EVENTS - ROOM_FOR_ENDINGS {
            return true;
        }
        if self.count == WAITING_EVENTS {
            return false;
        }
        self.events[(self.first + self.count) % WAITING_EVENTS] = Some(event);
        self.count += 1;
        true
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
        shell: Shell::new(edges, u8::MAX),
        waiting: [Waiting::EMPTY; SURFACES],
        place: Place {
            bytes: [0; LONGEST_PLACE],
            length: 0,
        },
        home_runs: true,
        damage: Some(edges.screen),
        now: milliseconds(),
        drawn_at: 0,
    };
    system.apply(Effect::Report);
    loop {
        system.turn();
    }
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
        if request.status == Status::Completed {
            self.respond(&request);
        }
        self.pass_time();
        if request.status == Status::Notified {
            self.collect_touches();
            self.notice_stopped();
        }
        self.show();
    }

    fn deadline(&self) -> u64 {
        let wanted = match self.shell.next_change() {
            Some(0) => MILLISECONDS_PER_FRAME,
            Some(change) => change.min(LONGEST_SLEEP),
            None => LONGEST_SLEEP,
        };
        let wanted = if self.damage.is_some() {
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

    fn pass_time(&mut self) {
        let now = milliseconds();
        let elapsed = u32::try_from(now - self.now).unwrap_or(u32::MAX);
        if elapsed > 0 {
            self.now = now;
            self.change(|shell, effects| shell.advance(elapsed, |effect| effects.push(effect)));
        }
    }

    fn respond(&mut self, request: &Received) {
        let Some(from) = surface(request.badge) else {
            reply(Message::default());
            return;
        };
        let [kind, first, second, _] = request.message.0;
        let app = u8::try_from(first).map(AppId).ok();
        let wanted = match kind {
            NEXT => {
                let event = self.waiting[number(from)].pop();
                if event.is_none() {
                    self.shell.answered(from);
                }
                reply(Event::to_message(event));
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
                reply(self.part_of_place(first));
                return;
            }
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

    fn part_of_place(&self, offset: u64) -> Message {
        let written = &self.place.bytes[..self.place.length];
        let rest = usize::try_from(offset)
            .ok()
            .and_then(|offset| written.get(offset..))
            .unwrap_or_default();
        let mut words = [self.place.length as u64, 0, 0, 0];
        for (position, byte) in rest.iter().take(PLACE_BYTES_PER_MESSAGE).enumerate() {
            words[1 + position / 8] |= u64::from(*byte) << (position % 8 * 8);
        }
        Message(words)
    }

    fn collect_touches(&mut self) {
        while let Some(TimedTouch { touch, .. }) = TouchService(TOUCH).next_touch() {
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
    }

    fn notice_stopped(&mut self) {
        if self.home_runs && is_stopped(process(Surface::Home)) {
            self.home_runs = false;
            self.stopped(Surface::Home);
        }
        for slot in (0..).map(AppSlot).take(APPS) {
            let surface = Surface::App(slot);
            if self.shell.app_in(slot).is_some() && is_stopped(process(surface)) {
                self.stopped(surface);
            }
        }
    }

    fn stopped(&mut self, surface: Surface) {
        self.change(|shell, effects| shell.stopped(surface, |effect| effects.push(effect)));
    }

    fn apply(&mut self, effect: Effect) {
        match effect {
            Effect::Start(slot, app) => {
                let surface = Surface::App(slot);
                self.waiting[number(surface)] = Waiting::EMPTY;
                start(surface, u64::from(app.0) + 1);
            }
            Effect::Stop(slot) => {
                stop(process(Surface::App(slot)));
            }
            Effect::Pause(slot) => self.send(Surface::App(slot), Event::Pause),
            Effect::Resume(slot) => self.send(Surface::App(slot), Event::Resume),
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
                self.home_runs = true;
            }
            Effect::Report => {
                self.place.length = 0;
                let _ = write!(self.place, "{}", Report(&self.shell));
                self.send(Surface::Home, Event::Place);
            }
            Effect::Draw(area) => {
                self.damage = Some(self.damage.map_or(area, |damage| damage.union(&area)));
            }
        }
    }

    fn send(&mut self, surface: Surface, event: Event) {
        if self.waiting[number(surface)].push(event) {
            notify(endpoint(surface));
        } else {
            stop(process(surface));
        }
    }

    fn show(&mut self) {
        let is_early = self.now < self.drawn_at + u64::from(MILLISECONDS_PER_FRAME);
        let Some(damage) = self.damage.filter(|_| !is_early) else {
            return;
        };
        self.damage = None;
        self.drawn_at = self.now;
        let mut screen = Screen(DISPLAY);
        self.shell.compose(damage, BLANK, pixel, |x, y, color| {
            if let (Ok(column), Ok(row)) = (usize::try_from(x), usize::try_from(y)) {
                screen.draw(column, row, color);
            }
        });
        let side = |pixels: i32| usize::try_from(pixels).unwrap_or(0);
        screen.show(Rectangle {
            left: side(damage.left),
            top: side(damage.top),
            right: side(damage.right),
            bottom: side(damage.bottom),
        });
    }
}
