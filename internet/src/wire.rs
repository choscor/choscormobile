use crate::connection::{End, Read};
use crate::internet::{Addresses, Reach};
use crate::lines::{Problem, State};
use crate::places::Ticket;
use core::net::{Ipv4Addr, Ipv6Addr};

pub const MOST_BYTES_AT_ONCE: usize = 16 << 10;
pub const LONGEST_HOST: usize = 253;

const DESCRIBE: u64 = 1;
const OPEN: u64 = 2;
const STATE: u64 = 3;
const WRITE: u64 = 4;
const READ: u64 = 5;
const FINISH: u64 = 6;
const CLOSE: u64 = 7;
const CLOSE_ALL: u64 = 8;
const NEARBY_TOO: u64 = 1 << 16;
const UNKNOWN: u64 = 0;
const DONE: u64 = 1;
const BYTES: u64 = 1;
const NOTHING_YET: u64 = 2;
const FINISHED: u64 = 3;
const ENDED: u64 = 4;
const OPENING: u64 = 1;
const IS_OPEN: u64 = 2;
const FAILED: u64 = 3;

const HAS_V4: u64 = 1 << 32;
const HAS_V6: u64 = 1 << 33;

pub const PROBLEMS: [Problem; 7] = [
    Problem::NoSuchName,
    Problem::NoNameServer,
    Problem::NoNetwork,
    Problem::NotAllowed,
    Problem::TooMany,
    Problem::NoAnswer,
    Problem::Refused,
];
const ENDS: [End; 6] = [
    End::Finished,
    End::Refused,
    End::NoAnswer,
    End::Reset,
    End::Lost,
    End::Abandoned,
];

pub type Words = [u64; 4];
pub type AddressWords = [u64; 3];

#[must_use]
#[expect(clippy::cast_possible_truncation)]
pub fn addresses_to_words(Addresses { v4, v6 }: Addresses) -> AddressWords {
    let known = v4.map_or(0, |_| HAS_V4) | v6.map_or(0, |_| HAS_V6);
    let v4 = v4.map_or(0, u32::from);
    let v6 = v6.map_or(0, u128::from);
    [known | u64::from(v4), (v6 >> u64::BITS) as u64, v6 as u64]
}

#[must_use]
#[expect(clippy::cast_possible_truncation)]
pub fn addresses_from_words([v4, first, second]: AddressWords) -> Addresses {
    let v6 = u128::from(first) << u64::BITS | u128::from(second);
    Addresses {
        v4: (v4 & HAS_V4 != 0).then(|| Ipv4Addr::from(v4 as u32)),
        v6: (v4 & HAS_V6 != 0).then(|| Ipv6Addr::from(v6)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Describe,
    Open {
        owner: u64,
        port: u16,
        reach: Reach,
        host_bytes: usize,
    },
    State {
        owner: u64,
        line: Ticket,
    },
    Write {
        owner: u64,
        line: Ticket,
        count: usize,
    },
    Read {
        owner: u64,
        line: Ticket,
        room: usize,
    },
    Finish {
        owner: u64,
        line: Ticket,
    },
    Close {
        owner: u64,
        line: Ticket,
    },
    CloseAll {
        owner: u64,
    },
}

impl Request {
    #[must_use]
    pub const fn to_words(self) -> Words {
        match self {
            Self::Describe => [DESCRIBE, 0, 0, 0],
            Self::Open {
                owner,
                port,
                reach,
                host_bytes,
            } => {
                let nearby = match reach {
                    Reach::Internet => 0,
                    Reach::NearbyToo => NEARBY_TOO,
                };
                [OPEN, owner, port as u64 | nearby, host_bytes as u64]
            }
            Self::State { owner, line } => [STATE, owner, line.0 as u64, 0],
            Self::Write { owner, line, count } => [WRITE, owner, line.0 as u64, count as u64],
            Self::Read { owner, line, room } => [READ, owner, line.0 as u64, room as u64],
            Self::Finish { owner, line } => [FINISH, owner, line.0 as u64, 0],
            Self::Close { owner, line } => [CLOSE, owner, line.0 as u64, 0],
            Self::CloseAll { owner } => [CLOSE_ALL, owner, 0, 0],
        }
    }

    #[must_use]
    pub fn from_words([kind, owner, second, third]: Words) -> Option<Self> {
        let line = || u32::try_from(second).ok().map(Ticket);
        let count = |most| usize::try_from(third).ok().filter(|count| *count <= most);
        Some(match kind {
            DESCRIBE => Self::Describe,
            OPEN => Self::Open {
                owner,
                port: u16::try_from(second & !NEARBY_TOO).ok()?,
                reach: if second & NEARBY_TOO == 0 {
                    Reach::Internet
                } else {
                    Reach::NearbyToo
                },
                host_bytes: count(LONGEST_HOST)?,
            },
            STATE => Self::State {
                owner,
                line: line()?,
            },
            WRITE => Self::Write {
                owner,
                line: line()?,
                count: count(MOST_BYTES_AT_ONCE)?,
            },
            READ => Self::Read {
                owner,
                line: line()?,
                room: count(MOST_BYTES_AT_ONCE)?,
            },
            FINISH => Self::Finish {
                owner,
                line: line()?,
            },
            CLOSE => Self::Close {
                owner,
                line: line()?,
            },
            CLOSE_ALL => Self::CloseAll { owner },
            _ => return None,
        })
    }
}

#[must_use]
pub fn opened_to_words(opened: Result<Ticket, Problem>) -> Words {
    match opened {
        Ok(line) => [IS_OPEN, line.0.into(), 0, 0],
        Err(problem) => [FAILED, number_of(&PROBLEMS, &problem), 0, 0],
    }
}

#[must_use]
pub fn opened_from_words([kind, value, ..]: Words) -> Option<Result<Ticket, Problem>> {
    match kind {
        IS_OPEN => Some(Ok(Ticket(u32::try_from(value).ok()?))),
        FAILED => Some(Err(named(&PROBLEMS, value)?)),
        _ => None,
    }
}

#[must_use]
pub fn state_to_words(state: Option<State>) -> Words {
    let [kind, why] = match state {
        None => [UNKNOWN, 0],
        Some(State::Opening) => [OPENING, 0],
        Some(State::Open) => [IS_OPEN, 0],
        Some(State::Failed(problem)) => [FAILED, number_of(&PROBLEMS, &problem)],
        Some(State::Ended(end)) => [ENDED, number_of(&ENDS, &end)],
    };
    [kind, why, 0, 0]
}

#[must_use]
pub fn state_from_words([kind, why, ..]: Words) -> Option<State> {
    Some(match kind {
        OPENING => State::Opening,
        IS_OPEN => State::Open,
        FAILED => State::Failed(named(&PROBLEMS, why)?),
        ENDED => State::Ended(named(&ENDS, why)?),
        _ => return None,
    })
}

#[must_use]
pub fn read_to_words(read: Option<Read>) -> Words {
    let [kind, value] = match read {
        None => [UNKNOWN, 0],
        Some(Read::Bytes(count)) => [BYTES, count as u64],
        Some(Read::NothingYet) => [NOTHING_YET, 0],
        Some(Read::Finished) => [FINISHED, 0],
        Some(Read::Ended(end)) => [ENDED, number_of(&ENDS, &end)],
    };
    [kind, value, 0, 0]
}

#[must_use]
pub fn read_from_words([kind, value, ..]: Words) -> Option<Read> {
    Some(match kind {
        BYTES => Read::Bytes(
            usize::try_from(value)
                .ok()
                .filter(|count| *count <= MOST_BYTES_AT_ONCE)?,
        ),
        NOTHING_YET => Read::NothingYet,
        FINISHED => Read::Finished,
        ENDED => Read::Ended(named(&ENDS, value)?),
        _ => return None,
    })
}

#[must_use]
pub fn count_to_words(count: Option<usize>) -> Words {
    count.map_or([UNKNOWN, 0, 0, 0], |count| [DONE, count as u64, 0, 0])
}

#[must_use]
pub fn count_from_words([kind, count, ..]: Words) -> Option<usize> {
    let count = usize::try_from(count).ok()?;
    (kind == DONE).then_some(count)
}

#[must_use]
pub fn number_of<Value: PartialEq>(all: &[Value], wanted: &Value) -> u64 {
    all.iter()
        .zip(0..)
        .find_map(|(value, number)| (value == wanted).then_some(number))
        .unwrap_or(u64::MAX)
}

#[must_use]
pub fn named<Value: Copy>(all: &[Value], number: u64) -> Option<Value> {
    all.get(usize::try_from(number).ok()?).copied()
}
