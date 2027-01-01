use crate::address::Address;
use crate::desk::Desk;
use crate::journal::Files;
use crate::outbox::State;
use crate::service::NotSent;
use crate::text::characters;
use alloc::borrow::ToOwned as _;
use alloc::string::{String, ToString as _};
use alloc::vec::Vec;

pub const MOST_WRITTEN_BYTES: usize = 4096;
pub const WRITTEN_PER_REQUEST: usize = 2 * WORD;
pub const READ_PER_REQUEST: usize = 3 * WORD;
const WORD: usize = size_of::<u64>();
const WRITE: u64 = 1;
const SEND: u64 = 2;
const STATE: u64 = 3;
const NEXT: u64 = 4;
const READ: u64 = 5;
const KEEP: u64 = 6;
const DONE: u64 = 1;
const REFUSED: u64 = 0;
const STATES: [State; 5] = [
    State::Waiting,
    State::Sent,
    State::Delivered,
    State::Failed,
    State::Unsure,
];

type Words = [u64; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heading {
    pub length: usize,
    pub key: u32,
    pub unix_seconds: i64,
    pub is_whole: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Write { place: u64, part: [u64; 2] },
    Send { number_bytes: u64, all_bytes: u64 },
    State(u32),
    Next,
    Read { offset: u64 },
    Keep(u32),
}

impl Request {
    pub fn to_words(self) -> Words {
        match self {
            Self::Write {
                place,
                part: [first, second],
            } => [WRITE, place, first, second],
            Self::Send {
                number_bytes,
                all_bytes,
            } => [SEND, number_bytes, all_bytes, 0],
            Self::State(number) => [STATE, number.into(), 0, 0],
            Self::Next => [NEXT, 0, 0, 0],
            Self::Read { offset } => [READ, offset, 0, 0],
            Self::Keep(key) => [KEEP, key.into(), 0, 0],
        }
    }

    pub fn from_words([kind, first, second, third]: Words) -> Option<Self> {
        let number = || u32::try_from(first).ok();
        Some(match kind {
            WRITE => Self::Write {
                place: first,
                part: [second, third],
            },
            SEND => Self::Send {
                number_bytes: first,
                all_bytes: second,
            },
            STATE => Self::State(number()?),
            NEXT => Self::Next,
            READ => Self::Read { offset: first },
            KEEP => Self::Keep(number()?),
            _ => return None,
        })
    }
}

pub fn sent_from([done, number, ..]: Words) -> Option<u32> {
    u32::try_from(number).ok().filter(|_| done == DONE)
}

pub fn state_from([place, ..]: Words) -> Option<State> {
    let place = usize::try_from(place.checked_sub(1)?).ok()?;
    STATES.get(place).copied()
}

pub fn heading_from([length, key, unix_seconds, is_whole]: Words) -> Option<Heading> {
    Some(Heading {
        length: usize::try_from(length).ok().filter(|length| *length > 0)?,
        key: u32::try_from(key).ok()?,
        unix_seconds: unix_seconds.cast_signed(),
        is_whole: is_whole != 0,
    })
}

pub const fn is_done([done, ..]: Words) -> bool {
    done == DONE
}

#[derive(Debug, Default)]
pub struct Counter {
    written: Vec<u8>,
    shown: Vec<u8>,
}

impl Counter {
    pub fn answer(
        &mut self,
        request: Request,
        now: i64,
        desk: &mut Desk,
        files: &mut impl Files,
    ) -> Words {
        match request {
            Request::Write { place, part } => [u64::from(self.write(place, part)), 0, 0, 0],
            Request::Send {
                number_bytes,
                all_bytes,
            } => {
                let sent = self
                    .letter(number_bytes, all_bytes)
                    .ok_or(NotSent::NotKept)
                    .and_then(|(to, text)| desk.send(to, &text, files));
                self.written.clear();
                sent.map_or([REFUSED; 4], |number| [DONE, number.into(), 0, 0])
            }
            Request::State(number) => {
                let state = desk.state_of(number);
                let place = STATES.iter().position(|known| Some(*known) == state);
                [place.map_or(0, |place| place as u64 + 1), 0, 0, 0]
            }
            Request::Next => self.show_next(now, desk),
            Request::Read { offset } => self.read(offset),
            Request::Keep(key) => {
                let text = desk.next_text(now).filter(|text| text.key() == Some(key));
                let is_kept = text.is_some_and(|text| desk.forget(&text, files));
                [u64::from(is_kept), 0, 0, 0]
            }
        }
    }

    fn write(&mut self, place: u64, part: [u64; 2]) -> bool {
        if place == 0 {
            self.written.clear();
        }
        let is_next = usize::try_from(place) == Ok(self.written.len() / WRITTEN_PER_REQUEST);
        if !is_next || self.written.len() + WRITTEN_PER_REQUEST > MOST_WRITTEN_BYTES {
            return false;
        }
        for word in part {
            self.written.extend_from_slice(&word.to_le_bytes());
        }
        true
    }

    fn letter(&self, number_bytes: u64, all_bytes: u64) -> Option<(Address, String)> {
        let written = self.written.get(..usize::try_from(all_bytes).ok()?)?;
        let (number, text) = written.split_at_checked(usize::try_from(number_bytes).ok()?)?;
        let to = Address::parse(str::from_utf8(number).ok()?)?;
        Some((to, str::from_utf8(text).ok()?.to_owned()))
    }

    fn show_next(&mut self, now: i64, desk: &Desk) -> Words {
        self.shown.clear();
        let Some(text) = desk.next_text(now) else {
            return [0; 4];
        };
        let Some(first) = text.parts.first() else {
            return [0; 4];
        };
        let bodies = text.parts.iter().map(|part| &part.message.body);
        let words: String = characters(bodies).collect();
        self.shown
            .extend_from_slice(first.message.from.to_string().as_bytes());
        self.shown.push(b'\n');
        self.shown.extend_from_slice(words.as_bytes());
        let sent_at = first.message.sent_at;
        [
            self.shown.len() as u64,
            first.record.into(),
            sent_at.map_or(now, |at| at.unix_seconds).cast_unsigned(),
            text.is_whole.into(),
        ]
    }

    fn read(&self, offset: u64) -> Words {
        let rest = usize::try_from(offset)
            .ok()
            .and_then(|offset| self.shown.get(offset..))
            .unwrap_or_default();
        let mut words = [rest.len() as u64, 0, 0, 0];
        for (word, bytes) in words.iter_mut().skip(1).zip(rest.chunks(WORD)) {
            let mut whole = [0; WORD];
            for (place, byte) in whole.iter_mut().zip(bytes) {
                *place = *byte;
            }
            *word = u64::from_le_bytes(whole);
        }
        words
    }
}
