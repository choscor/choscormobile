use crate::kernel::{Slot, call};
use crate::layout::{PAGE_SIZE, SURFACE};
use crate::screen::{HEIGHT, Rectangle, WIDTH};
use crate::touch::TimedTouch;
use choscormobile_kcore::system::{MESSAGE_WORDS, Message, Status};
use choscormobile_shell::{LONGEST_PASSCODE, Outcome, Preferences};

pub const BAR: usize = 32;
pub const STRIP: usize = 24;
pub const APPS: usize = 6;
pub const SURFACES: usize = APPS + 1;
pub const SURFACE_SPACING: usize = (WIDTH * HEIGHT * size_of::<u32>()).next_multiple_of(PAGE_SIZE);

pub const NEXT: u64 = 0;
pub const DREW: u64 = 1;
pub const LAUNCH: u64 = 2;
pub const CLOSE: u64 = 3;
pub const GO_HOME: u64 = 4;
pub const DISMISS: u64 = 5;
pub const READ_PLACE: u64 = 6;
pub const UNLOCK: u64 = 7;
pub const LOCK: u64 = 8;
pub const STORE_CLOSED: u64 = 9;
pub const NEXT_ORDER: u64 = 10;
pub const REPORT: u64 = 11;
pub const READY: u64 = 12;
pub const LISTED: u64 = 13;
pub const CANT_OPEN: u64 = 14;
pub const INSTALL: u64 = 15;
pub const DECLINE: u64 = 16;
pub const REMOVE: u64 = 17;
pub const PICK: u64 = 18;
pub const GIVE: u64 = 19;
pub const END_PICK: u64 = 20;
pub const READ_PICKED: u64 = 21;
pub const COPIED: u64 = 22;
pub const SET_ALARM: u64 = 23;
pub const CANCEL_ALARM: u64 = 24;
pub const SILENCE: u64 = 25;
pub const MAKE_ROOM: u64 = 26;
pub const TEXTS_WAITING: u64 = 28;
pub const DARK_BARS: u64 = 29;
pub const READ_OFFERED: u64 = 27;
pub const READ_SETTINGS: u64 = 34;
pub const CHANGE_SETTINGS: u64 = 30;
pub const CHANGE_PASSCODE: u64 = 31;
pub const KEEP_PASSCODE: u64 = 32;
pub const KNOWN_SETTINGS: u64 = 33;
pub const ASK_TO_REMOVE: u64 = 35;
pub const PLACE_WIDGET: u64 = 36;
pub const TAKE_WIDGET: u64 = 37;
pub const OPEN_WIDGET: u64 = 38;
pub const HIDE_LIVE: u64 = 39;
pub const KNOWN_ALARM: u64 = 40;
pub const DECIDE_TO_CONNECT: u64 = 41;
pub const WANTS_TO_CONNECT: u64 = 42;
pub const LIVE: &[u8] = b"live";
pub const WIDGETS: &[u8] = b"widgets";
pub const GIVES_FILE: u64 = 1;
pub const KEEPS_FILE: u64 = 2;
pub const FILE: &[u8] = b"file/";
pub const GIVEN: &[u8] = b"given";
pub const TAKEN: &[u8] = b"taken";
pub const LONGEST_PICKED: usize = 256;
pub const PICKING: u64 = 1 << 32;
pub const KEEPER: u64 = SURFACES as u64;
pub const TEXTS: u64 = KEEPER + 1;
pub const INTERNET: u64 = TEXTS + 1;
pub const INSTALLER: u64 = INTERNET + 1;
pub const NO_PASS: u64 = 0;
pub const STORE_WINDOWS_IN_USE: u64 = SURFACES as u64 + 2;
pub const NO_APP: u64 = u64::MAX;

const ABOUT_APPS: u64 = 2;
const NEW_WIDGETS: u64 = 3;
const NEW_LIVE: u64 = 4;
const CONNECT: u64 = 5;
const FRESH_PAGES: u64 = 6;
const MAY_CONNECT: u64 = 1;
const MAY_NOT_CONNECT: u64 = 2;
const IS_UNDECIDED: u64 = 3;
const NOTHING: u64 = 0;
const PAUSE: u64 = 5;
const RESUME: u64 = 6;
const PLACE: u64 = 7;
const STORAGE: u64 = 8;
const LIST: u64 = 9;
const PICKED: u64 = 10;
const TEXTS_CHANGED: u64 = 11;
const SETTINGS_CHANGED: u64 = 12;
const WIDGET_OPENED: u64 = 13;
const GIVEN_WORDS: usize = MESSAGE_WORDS - 2;
const ORDER_CREATE: u64 = 1;
const ORDER_UNLOCK: u64 = 2;
const ORDER_LOCK: u64 = 3;
const ORDER_CHECK: u64 = 4;
const ORDER_GRANT: u64 = 5;
const ORDER_LIST: u64 = 6;
const ORDER_INSTALL: u64 = 7;
const ORDER_DECLINE: u64 = 8;
const ORDER_REMOVE: u64 = 9;
const ORDER_COPY: u64 = 10;
const ORDER_RENEW: u64 = 11;
const ORDER_KEEP_SETTINGS: u64 = 12;
const ORDER_PLACE_WIDGET: u64 = 13;
const ORDER_TAKE_WIDGET: u64 = 14;
const ORDER_HIDE_LIVE: u64 = 15;
const ORDER_KEEP_ALARM: u64 = 16;
const ORDER_DECIDE: u64 = 17;
const ORDER_DISCONNECT: u64 = 18;
const NEEDS_PACKAGE: u64 = 1 << 32;
const OUTCOMES: [Outcome; 5] = [
    Outcome::Missing,
    Outcome::Closed,
    Outcome::Opened,
    Outcome::Wrong,
    Outcome::Failed,
];
const PLACE_BYTES_PER_MESSAGE: usize = (MESSAGE_WORDS - 1) * size_of::<u64>();

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Ticket(pub u64);

#[derive(Clone, Copy)]
pub enum Event {
    Touch(TimedTouch),
    Pause,
    Resume,
    Place,
    Storage(Ticket),
    List,
    Picked,
    Texts,
    Settings(Preferences),
    Widget { index: u64, extent: u64 },
}

impl Event {
    pub fn to_message(event: Option<Self>) -> Message {
        match event {
            None => Message([NOTHING, 0, 0, 0]),
            Some(Self::Touch(touch)) => touch.to_message(),
            Some(Self::Pause) => Message([PAUSE, 0, 0, 0]),
            Some(Self::Resume) => Message([RESUME, 0, 0, 0]),
            Some(Self::Place) => Message([PLACE, 0, 0, 0]),
            Some(Self::List) => Message([LIST, 0, 0, 0]),
            Some(Self::Picked) => Message([PICKED, 0, 0, 0]),
            Some(Self::Texts) => Message([TEXTS_CHANGED, 0, 0, 0]),
            Some(Self::Settings(settings)) => Message([SETTINGS_CHANGED, settings.to_word(), 0, 0]),
            Some(Self::Widget { index, extent }) => Message([WIDGET_OPENED, index, extent, 0]),
            Some(Self::Storage(Ticket(ticket))) => Message([STORAGE, ticket, 0, 0]),
        }
    }

    fn from_message(message: Message) -> Option<Self> {
        match message.0[0] {
            PAUSE => Some(Self::Pause),
            RESUME => Some(Self::Resume),
            PLACE => Some(Self::Place),
            LIST => Some(Self::List),
            PICKED => Some(Self::Picked),
            TEXTS_CHANGED => Some(Self::Texts),
            SETTINGS_CHANGED => Preferences::from_word(message.0[1]).map(Self::Settings),
            WIDGET_OPENED => Some(Self::Widget {
                index: message.0[1],
                extent: message.0[2],
            }),
            STORAGE => Some(Self::Storage(Ticket(message.0[1]))),
            _ => TimedTouch::from_message(message).map(Self::Touch),
        }
    }
}

pub struct ShellService(pub Slot);

impl ShellService {
    pub fn next_event(&self) -> Option<Event> {
        let answer = call(self.0, Message([NEXT, 0, 0, 0]));
        (answer.status == Status::Completed)
            .then(|| Event::from_message(answer.message))
            .flatten()
    }

    pub fn draw(&mut self, column: usize, row: usize, color: u32) {
        assert!(column < WIDTH && row < HEIGHT);
        let pixel = (SURFACE as *mut u32).wrapping_add(row * WIDTH + column);
        unsafe { pixel.write_volatile(color) };
    }

    pub fn drew(&self, area: Rectangle) {
        let [start, end] = area.to_words();
        call(self.0, Message([DREW, start, end, 0]));
    }

    pub fn ask(&self, request: u64, app: u64) -> bool {
        let answer = call(self.0, Message([request, app, 0, 0]));
        answer.status == Status::Completed && answer.message.0[0] == 1
    }

    pub fn ask_about_widget(&self, request: u64, [app, index, extent]: [u64; 3]) {
        call(self.0, Message([request, app, index, extent]));
    }

    pub fn decide_to_connect(&self, app: u64, is_allowed: bool) -> bool {
        let words = [DECIDE_TO_CONNECT, app, is_allowed.into(), 0];
        let answer = call(self.0, Message(words));
        answer.status == Status::Completed && answer.message.0[0] == 1
    }

    pub fn settings(&self) -> Option<Preferences> {
        let answer = call(self.0, Message([READ_SETTINGS, 0, 0, 0]));
        (answer.status == Status::Completed)
            .then(|| Preferences::from_word(answer.message.0[0]))
            .flatten()
    }

    pub fn unlock(&self, passcode: &[u8]) -> bool {
        let Some(passcode) = Passcode::new(passcode) else {
            return false;
        };
        let [first, second, third] = passcode.to_words();
        let answer = call(self.0, Message([UNLOCK, first, second, third]));
        answer.status == Status::Completed && answer.message.0[0] == 1
    }

    pub fn finish_picking(&self, picked: &[u8], passes: u64) {
        self.give(picked);
        let length = picked.len() as u64;
        call(self.0, Message([END_PICK, length, passes, 0]));
    }

    pub fn offer(&self, picker: u64, name: &[u8]) -> bool {
        self.give(name);
        let answer = call(self.0, Message([PICK, picker, name.len() as u64, 0]));
        answer.status == Status::Completed && answer.message.0[0] == 1
    }

    fn give(&self, text: &[u8]) {
        for (place, part) in text.chunks(GIVEN_WORDS * size_of::<u64>()).enumerate() {
            let mut words = [GIVE, place as u64, 0, 0];
            for (word, bytes) in words[2..].iter_mut().zip(part.chunks(size_of::<u64>())) {
                let mut whole = [0; size_of::<u64>()];
                whole[..bytes.len()].copy_from_slice(bytes);
                *word = u64::from_le_bytes(whole);
            }
            call(self.0, Message(words));
        }
    }

    pub fn read_place(&self, take: impl FnMut(&[u8])) {
        self.read(READ_PLACE, take);
    }

    pub fn read_picked(&self, take: impl FnMut(&[u8])) {
        self.read(READ_PICKED, take);
    }

    pub fn read_offered(&self, take: impl FnMut(&[u8])) {
        self.read(READ_OFFERED, take);
    }

    fn read(&self, kind: u64, take: impl FnMut(&[u8])) {
        read(self.0, kind, take);
    }
}

fn read(shell: Slot, kind: u64, take: impl FnMut(&[u8])) {
    read_with(shell, |offset| [kind, offset, 0, 0], take);
}

fn read_with(service: Slot, ask: impl Fn(u64) -> [u64; 4], mut take: impl FnMut(&[u8])) {
    let mut offset = 0;
    loop {
        let answer = call(service, Message(ask(offset)));
        let [length, words @ ..] = answer.message.0;
        if answer.status != Status::Completed || offset >= length {
            return;
        }
        for word in words {
            let left = usize::try_from(length - offset).unwrap_or(0);
            let bytes = word.to_le_bytes();
            take(&bytes[..left.min(bytes.len())]);
            offset = length.min(offset + bytes.len() as u64);
        }
    }
}

#[derive(Clone, Copy)]
pub struct Passcode {
    bytes: [u8; LONGEST_PASSCODE],
    length: u8,
}

impl Passcode {
    pub fn new(passcode: &[u8]) -> Option<Self> {
        let mut bytes = [0; LONGEST_PASSCODE];
        bytes.get_mut(..passcode.len())?.copy_from_slice(passcode);
        let length = u8::try_from(passcode.len()).ok()?;
        Some(Self { bytes, length })
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.length)]
    }

    pub fn from_words(words: [u64; 3]) -> Option<Self> {
        let mut all = [0; LONGEST_PASSCODE + 1];
        for (chunk, word) in all.chunks_mut(size_of::<u64>()).zip(words) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        let [length, bytes @ ..] = all;
        Self::new(bytes.get(..usize::from(length))?)
    }

    pub fn to_words(self) -> [u64; 3] {
        let mut words = [u64::from(self.length), 0, 0];
        for (place, byte) in (1..).zip(self.bytes) {
            words[place / 8] |= u64::from(byte) << (place % 8 * 8);
        }
        words
    }
}

#[derive(Clone, Copy)]
pub struct Grant {
    pub slot: u8,
    pub app: u32,
    pub ticket: Ticket,
    pub needs_package: bool,
}

#[derive(Clone, Copy)]
pub enum Order {
    Create(Passcode),
    Unlock(Passcode),
    Renew(Passcode),
    KeepSettings(u64),
    KeepAlarm { place: u64, word: u64 },
    Lock,
    Check,
    Grant(Grant),
    List,
    Install,
    Decline,
    Remove(u32),
    PlaceWidget { app: u32, index: u64, extent: u64 },
    TakeWidget(u32),
    HideLive(u32),
    Copy { from: u32, to: u32, is_offer: bool },
    DecideToConnect { app: u32, is_allowed: bool },
    Disconnect(u8),
}

impl Order {
    pub fn to_message(order: Option<Self>) -> Message {
        let with = |kind, [first, second, third]: [u64; 3]| Message([kind, first, second, third]);
        match order {
            None => Message::default(),
            Some(Self::Create(passcode)) => with(ORDER_CREATE, passcode.to_words()),
            Some(Self::Unlock(passcode)) => with(ORDER_UNLOCK, passcode.to_words()),
            Some(Self::Renew(passcode)) => with(ORDER_RENEW, passcode.to_words()),
            Some(Self::KeepSettings(word)) => with(ORDER_KEEP_SETTINGS, [word, 0, 0]),
            Some(Self::KeepAlarm { place, word }) => with(ORDER_KEEP_ALARM, [place, word, 0]),
            Some(Self::Lock) => with(ORDER_LOCK, [0; 3]),
            Some(Self::Check) => with(ORDER_CHECK, [0; 3]),
            Some(Self::Grant(grant)) => {
                let needs_package = if grant.needs_package {
                    NEEDS_PACKAGE
                } else {
                    0
                };
                let slot = u64::from(grant.slot) | needs_package;
                with(ORDER_GRANT, [slot, grant.app.into(), grant.ticket.0])
            }
            Some(Self::List) => with(ORDER_LIST, [0; 3]),
            Some(Self::Install) => with(ORDER_INSTALL, [0; 3]),
            Some(Self::Decline) => with(ORDER_DECLINE, [0; 3]),
            Some(Self::Remove(app)) => with(ORDER_REMOVE, [app.into(), 0, 0]),
            Some(Self::PlaceWidget { app, index, extent }) => {
                with(ORDER_PLACE_WIDGET, [app.into(), index, extent])
            }
            Some(Self::HideLive(app)) => with(ORDER_HIDE_LIVE, [app.into(), 0, 0]),
            Some(Self::TakeWidget(number)) => with(ORDER_TAKE_WIDGET, [number.into(), 0, 0]),
            Some(Self::DecideToConnect { app, is_allowed }) => {
                with(ORDER_DECIDE, [app.into(), is_allowed.into(), 0])
            }
            Some(Self::Disconnect(slot)) => with(ORDER_DISCONNECT, [slot.into(), 0, 0]),
            Some(Self::Copy { from, to, is_offer }) => {
                with(ORDER_COPY, [from.into(), to.into(), is_offer.into()])
            }
        }
    }

    fn from_message(Message([kind, first, second, third]): Message) -> Option<Self> {
        let passcode = || Passcode::from_words([first, second, third]);
        match kind {
            ORDER_CREATE => passcode().map(Self::Create),
            ORDER_UNLOCK => passcode().map(Self::Unlock),
            ORDER_RENEW => passcode().map(Self::Renew),
            ORDER_KEEP_SETTINGS => Some(Self::KeepSettings(first)),
            ORDER_KEEP_ALARM => Some(Self::KeepAlarm {
                place: first,
                word: second,
            }),
            ORDER_LOCK => Some(Self::Lock),
            ORDER_CHECK => Some(Self::Check),
            ORDER_GRANT => Some(Self::Grant(Grant {
                slot: u8::try_from(first & !NEEDS_PACKAGE).ok()?,
                app: u32::try_from(second).ok()?,
                ticket: Ticket(third),
                needs_package: first & NEEDS_PACKAGE != 0,
            })),
            ORDER_LIST => Some(Self::List),
            ORDER_INSTALL => Some(Self::Install),
            ORDER_DECLINE => Some(Self::Decline),
            ORDER_REMOVE => u32::try_from(first).ok().map(Self::Remove),
            ORDER_PLACE_WIDGET => Some(Self::PlaceWidget {
                app: u32::try_from(first).ok()?,
                index: second,
                extent: third,
            }),
            ORDER_HIDE_LIVE => u32::try_from(first).ok().map(Self::HideLive),
            ORDER_TAKE_WIDGET => u32::try_from(first).ok().map(Self::TakeWidget),
            ORDER_DECIDE => Some(Self::DecideToConnect {
                app: u32::try_from(first).ok()?,
                is_allowed: second == 1,
            }),
            ORDER_DISCONNECT => u8::try_from(first).ok().map(Self::Disconnect),
            ORDER_COPY => Some(Self::Copy {
                from: u32::try_from(first).ok()?,
                to: u32::try_from(second).ok()?,
                is_offer: third == 1,
            }),
            _ => None,
        }
    }
}

pub struct KeeperService(pub Slot);

impl KeeperService {
    pub fn next_order(&self) -> Option<Order> {
        let answer = call(self.0, Message([NEXT_ORDER, 0, 0, 0]));
        (answer.status == Status::Completed)
            .then(|| Order::from_message(answer.message))
            .flatten()
    }

    pub fn report(&self, outcome: Outcome, wrong_tries: u8) {
        call(
            self.0,
            Message([REPORT, outcome as u64, wrong_tries.into(), 0]),
        );
    }

    pub fn knows_settings(&self, word: u64) {
        call(self.0, Message([KNOWN_SETTINGS, word, 0, 0]));
    }

    pub fn knows_alarm(&self, place: u64, word: u64) {
        call(self.0, Message([KNOWN_ALARM, place, word, 0]));
    }

    pub fn is_ready(&self, slot: u8, ticket: Ticket) {
        call(self.0, Message([READY, slot.into(), ticket.0, 0]));
    }

    pub fn cant_open(&self, slot: u8, ticket: Ticket) {
        call(self.0, Message([CANT_OPEN, slot.into(), ticket.0, 0]));
    }

    pub fn read_offered(&self, take: impl FnMut(&[u8])) {
        read(self.0, READ_OFFERED, take);
    }

    pub fn copied(&self, is_done: bool) {
        call(self.0, Message([COPIED, is_done.into(), 0, 0]));
    }

    pub fn wants_to_connect(&self, slot: u8, app: u32) {
        call(
            self.0,
            Message([WANTS_TO_CONNECT, slot.into(), app.into(), 0]),
        );
    }

    pub fn listed(&self) {
        call(self.0, Message([LISTED, 0, 0, 0]));
    }
}

pub fn read_about_apps(keeper: Slot, ticket: Ticket, take: impl FnMut(&[u8])) {
    read_with(keeper, |offset| [ticket.0, ABOUT_APPS, offset, 0], take);
}

pub fn tell_about_widgets(keeper: Slot, ticket: Ticket, are_live: bool) {
    let kind = if are_live { NEW_LIVE } else { NEW_WIDGETS };
    call(keeper, Message([ticket.0, kind, 0, 0]));
}

pub fn start_pages_afresh(keeper: Slot, ticket: Ticket) -> bool {
    let answer = call(keeper, Message([ticket.0, FRESH_PAGES, 0, 0]));
    answer.status == Status::Completed && answer.message.0[0] == 1
}

pub const fn wants_fresh_pages(message: [u64; 4]) -> Option<Ticket> {
    let [ticket, kind, ..] = message;
    if kind == FRESH_PAGES {
        Some(Ticket(ticket))
    } else {
        None
    }
}

pub const fn has_new_widgets(message: [u64; 4]) -> Option<(Ticket, bool)> {
    let [ticket, kind, ..] = message;
    match kind {
        NEW_WIDGETS => Some((Ticket(ticket), false)),
        NEW_LIVE => Some((Ticket(ticket), true)),
        _ => None,
    }
}

pub fn read_passes(
    keeper: Slot,
    [v4, first_half, second_half]: [u64; 3],
    passes: &mut [u64],
) -> bool {
    (0..)
        .step_by(MESSAGE_WORDS)
        .zip(passes.chunks_mut(MESSAGE_WORDS))
        .all(|(first, passes)| {
            let answer = call(keeper, Message([first, v4, first_half, second_half]));
            passes.copy_from_slice(&answer.message.0[..passes.len()]);
            answer.status == Status::Completed
        })
}

pub fn passes_from(passes: &[u64], first: u64) -> Message {
    let mut words = [NO_PASS; MESSAGE_WORDS];
    let asked = usize::try_from(first)
        .ok()
        .and_then(|first| passes.get(first..));
    for (word, pass) in words.iter_mut().zip(asked.unwrap_or_default()) {
        *word = *pass;
    }
    Message(words)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    Allowed { pass: u64 },
    Refused,
    Undecided,
}

impl Permission {
    pub const fn to_message(permission: Option<Self>) -> Message {
        Message(match permission {
            Some(Self::Allowed { pass }) => [MAY_CONNECT, pass, 0, 0],
            Some(Self::Refused) => [MAY_NOT_CONNECT, 0, 0, 0],
            Some(Self::Undecided) => [IS_UNDECIDED, 0, 0, 0],
            None => [0; MESSAGE_WORDS],
        })
    }

    pub const fn from_message(Message([kind, pass, ..]): Message) -> Option<Self> {
        match kind {
            MAY_CONNECT => Some(Self::Allowed { pass }),
            MAY_NOT_CONNECT => Some(Self::Refused),
            IS_UNDECIDED => Some(Self::Undecided),
            _ => None,
        }
    }
}

pub fn ask_to_connect(keeper: Slot, ticket: Ticket, asks_person: bool) -> Option<Permission> {
    let answer = call(keeper, Message([ticket.0, CONNECT, asks_person.into(), 0]));
    (answer.status == Status::Completed)
        .then(|| Permission::from_message(answer.message))
        .flatten()
}

pub const fn asked_to_connect(message: [u64; 4]) -> Option<(Ticket, bool)> {
    let [ticket, kind, asks_person, _] = message;
    if kind == CONNECT {
        Some((Ticket(ticket), asks_person == 1))
    } else {
        None
    }
}

pub const fn asked_about_apps(message: [u64; 4]) -> Option<(Ticket, u64)> {
    let [ticket, kind, offset, _] = message;
    if kind == ABOUT_APPS {
        Some((Ticket(ticket), offset))
    } else {
        None
    }
}

pub fn part_of(written: &[u8], offset: u64) -> Message {
    let rest = usize::try_from(offset)
        .ok()
        .and_then(|offset| written.get(offset..))
        .unwrap_or_default();
    let mut words = [written.len() as u64, 0, 0, 0];
    for (position, byte) in rest.iter().take(PLACE_BYTES_PER_MESSAGE).enumerate() {
        words[1 + position / 8] |= u64::from(*byte) << (position % 8 * 8);
    }
    Message(words)
}

pub fn outcome_from(number: u64) -> Option<Outcome> {
    OUTCOMES
        .into_iter()
        .find(|outcome| *outcome as u64 == number)
}

pub fn tell_about_texts(shell: Slot, waiting: u64) {
    call(shell, Message([TEXTS_WAITING, waiting, 0, 0]));
}

pub fn claim_store(keeper: Slot, ticket: Ticket) -> Option<Slot> {
    let answer = call(keeper, Message([ticket.0, 0, 0, 0]));
    (answer.status == Status::Completed)
        .then(|| answer.right())
        .flatten()
}
