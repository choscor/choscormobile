use crate::channel::Failure;
use crate::lines::{MOST_PLACES, Pass, Read, Reason, State};
use choscormobile_internet::internet::Reach;
use choscormobile_internet::lines::Problem;
use choscormobile_internet::places::Ticket;
pub use choscormobile_internet::wire::{
    LONGEST_HOST, MOST_BYTES_AT_ONCE, Words, count_from_words, count_to_words,
};
use choscormobile_internet::wire::{PROBLEMS, named, number_of};

const OPEN: u64 = 1;
const STATE: u64 = 2;
const WRITE: u64 = 3;
const READ: u64 = 4;
const FINISH: u64 = 5;
const CLOSE: u64 = 6;
const CLOSE_ALL: u64 = 7;
const ALLOW: u64 = 1;
const FORBID: u64 = 2;
const IS_OPEN: u64 = 1;
const OPENING: u64 = 2;
const BYTES: u64 = 3;
const NOTHING_YET: u64 = 4;
const FINISHED: u64 = 5;
const NETWORK_FAILED: u64 = 6;
const ENCRYPTION_FAILED: u64 = 7;
const UNKNOWN: Words = [0; 4];

const FAILURES: [Failure; 6] = [
    Failure::NotTrusted,
    Failure::WrongName,
    Failure::OutOfDate,
    Failure::TooOld,
    Failure::Broken,
    Failure::CutOff,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Open { port: u16, host_bytes: usize },
    State { line: Ticket },
    Write { line: Ticket, count: usize },
    Read { line: Ticket, room: usize },
    Finish { line: Ticket },
    Close { line: Ticket },
    CloseAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Allow {
        place: usize,
        reach: Reach,
        pass: Pass,
    },
    Forbid {
        place: usize,
    },
}

impl Request {
    #[must_use]
    pub const fn to_words(self, Pass(pass): Pass) -> Words {
        let [kind, first, second] = self.parts();
        [kind, first, second, pass]
    }

    const fn parts(self) -> [u64; 3] {
        match self {
            Self::Open { port, host_bytes } => [OPEN, port as u64, host_bytes as u64],
            Self::State { line } => [STATE, line.0 as u64, 0],
            Self::Write { line, count } => [WRITE, line.0 as u64, count as u64],
            Self::Read { line, room } => [READ, line.0 as u64, room as u64],
            Self::Finish { line } => [FINISH, line.0 as u64, 0],
            Self::Close { line } => [CLOSE, line.0 as u64, 0],
            Self::CloseAll => [CLOSE_ALL, 0, 0],
        }
    }

    #[must_use]
    pub fn from_words(words: Words) -> Option<(Self, Pass)> {
        let [kind, first, second, pass] = words;
        Some((Self::from_parts([kind, first, second])?, Pass(pass)))
    }

    fn from_parts([kind, first, second]: [u64; 3]) -> Option<Self> {
        let count = |most| usize::try_from(second).ok().filter(|count| *count <= most);
        if kind == OPEN {
            return Some(Self::Open {
                port: u16::try_from(first).ok()?,
                host_bytes: count(LONGEST_HOST)?,
            });
        }
        let line = Ticket(u32::try_from(first).ok()?);
        Some(match kind {
            STATE => Self::State { line },
            WRITE => Self::Write {
                line,
                count: count(MOST_BYTES_AT_ONCE)?,
            },
            READ => Self::Read {
                line,
                room: count(MOST_BYTES_AT_ONCE)?,
            },
            FINISH => Self::Finish { line },
            CLOSE => Self::Close { line },
            CLOSE_ALL => Self::CloseAll,
            _ => return None,
        })
    }
}

impl Permission {
    #[must_use]
    pub const fn to_words(self) -> Words {
        match self {
            Self::Allow {
                place,
                reach,
                pass: Pass(pass),
            } => {
                let is_wide = matches!(reach, Reach::NearbyToo);
                [ALLOW, place as u64, is_wide as u64, pass]
            }
            Self::Forbid { place } => [FORBID, place as u64, 0, 0],
        }
    }

    #[must_use]
    pub fn from_words([kind, place, reach, pass]: Words) -> Option<Self> {
        let place = usize::try_from(place).ok();
        let place = place.filter(|place| *place < MOST_PLACES)?;
        match (kind, reach) {
            (ALLOW, 0) => Some(Self::Allow {
                place,
                reach: Reach::Internet,
                pass: Pass(pass),
            }),
            (ALLOW, 1) => Some(Self::Allow {
                place,
                reach: Reach::NearbyToo,
                pass: Pass(pass),
            }),
            (FORBID, _) => Some(Self::Forbid { place }),
            _ => None,
        }
    }
}

fn reason_to_words(reason: Reason) -> Words {
    match reason {
        Reason::Network(problem) => [NETWORK_FAILED, number_of(&PROBLEMS, &problem), 0, 0],
        Reason::Encryption(failure) => [ENCRYPTION_FAILED, number_of(&FAILURES, &failure), 0, 0],
    }
}

fn reason_from_words([kind, why, ..]: Words) -> Option<Reason> {
    match kind {
        NETWORK_FAILED => named(&PROBLEMS, why).map(Reason::Network),
        ENCRYPTION_FAILED => named(&FAILURES, why).map(Reason::Encryption),
        _ => None,
    }
}

#[must_use]
pub fn opened_to_words(opened: Result<Ticket, Problem>) -> Words {
    opened.map_or_else(
        |problem| reason_to_words(Reason::Network(problem)),
        |line| [IS_OPEN, line.0.into(), 0, 0],
    )
}

#[must_use]
pub fn opened_from_words(words: Words) -> Option<Result<Ticket, Problem>> {
    if let [IS_OPEN, line, ..] = words {
        return Some(Ok(Ticket(u32::try_from(line).ok()?)));
    }
    match reason_from_words(words)? {
        Reason::Network(problem) => Some(Err(problem)),
        Reason::Encryption(_) => None,
    }
}

#[must_use]
pub fn state_to_words(state: Option<State>) -> Words {
    match state {
        None => UNKNOWN,
        Some(State::Opening) => [OPENING, 0, 0, 0],
        Some(State::Open) => [IS_OPEN, 0, 0, 0],
        Some(State::Failed(reason)) => reason_to_words(reason),
    }
}

#[must_use]
pub fn state_from_words(words: Words) -> Option<State> {
    match words[0] {
        OPENING => Some(State::Opening),
        IS_OPEN => Some(State::Open),
        _ => reason_from_words(words).map(State::Failed),
    }
}

#[must_use]
pub fn read_to_words(read: Option<Read>) -> Words {
    match read {
        None => UNKNOWN,
        Some(Read::Bytes(count)) => [BYTES, count as u64, 0, 0],
        Some(Read::NothingYet) => [NOTHING_YET, 0, 0, 0],
        Some(Read::Finished) => [FINISHED, 0, 0, 0],
        Some(Read::Failed(reason)) => reason_to_words(reason),
    }
}

#[must_use]
pub fn read_from_words(words: Words) -> Option<Read> {
    match words[0] {
        BYTES => {
            let count = usize::try_from(words[1]).ok();
            let count = count.filter(|count| *count <= MOST_BYTES_AT_ONCE);
            count.map(Read::Bytes)
        }
        NOTHING_YET => Some(Read::NothingYet),
        FINISHED => Some(Read::Finished),
        _ => reason_from_words(words).map(Read::Failed),
    }
}
