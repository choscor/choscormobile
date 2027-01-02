use crate::dhcp::{Answer, Lease, Request};
use crate::random::Random;
use crate::time::{Milliseconds, Moment};

const SECOND: Milliseconds = 1_000;
const FIRST_WAIT: Milliseconds = 2 * SECOND;
const LONGEST_WAIT: Milliseconds = 300 * SECOND;
const SHORTEST_BETWEEN_RENEWALS: Milliseconds = 60 * SECOND;
const MOST_TRIES_TO_ACCEPT: u32 = 4;
const SHORTEST_LEASE: u32 = 120;
const FOREVER: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Asking,
    Accepting(Lease),
    Holding {
        lease: Lease,
        ends_at: Option<Moment>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leasing {
    state: State,
    number: Option<u32>,
    tries: u32,
    next_at: Option<Moment>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sent {
    pub request: Request,
    pub number: u32,
    pub to_server_only: bool,
}

impl Leasing {
    #[must_use]
    pub const fn start(now: Moment) -> Self {
        Self {
            state: State::Asking,
            number: None,
            tries: 0,
            next_at: Some(now),
        }
    }

    #[must_use]
    pub const fn lease(&self) -> Option<&Lease> {
        match &self.state {
            State::Holding { lease, .. } => Some(lease),
            State::Asking | State::Accepting(_) => None,
        }
    }

    #[must_use]
    pub const fn number(&self) -> Option<u32> {
        self.number
    }

    #[must_use]
    pub const fn wakes_at(&self) -> Option<Moment> {
        self.next_at
    }

    pub fn receive(&mut self, answer: &Answer, now: Moment) {
        match (self.state, answer) {
            _ if self.number.is_none() => {}
            (State::Asking, Answer::Offer(lease)) => {
                self.state = State::Accepting(*lease);
                self.tries = 0;
                self.next_at = Some(now);
            }
            (State::Accepting(before), Answer::Agree(lease)) if lease.server == before.server => {
                self.hold(*lease, now);
            }
            (State::Holding { .. }, Answer::Agree(lease)) => self.hold(*lease, now),
            (State::Accepting(_) | State::Holding { .. }, Answer::Refuse) => {
                *self = Self::start(now.after(SECOND));
            }
            _ => {}
        }
    }

    fn hold(&mut self, lease: Lease, now: Moment) {
        let length = Milliseconds::from(lease.seconds.max(SHORTEST_LEASE)) * SECOND;
        let ends_at = (lease.seconds != FOREVER).then(|| now.after(length));
        *self = Self {
            state: State::Holding { lease, ends_at },
            number: None,
            tries: 0,
            next_at: ends_at.map(|_| now.after(length / 2)),
        };
    }

    pub fn next_request(&mut self, now: Moment, random: &mut impl Random) -> Option<Sent> {
        if self.next_at.is_none_or(|at| at > now) {
            return None;
        }
        let gives_up = match self.state {
            State::Asking => false,
            State::Accepting(_) => self.tries >= MOST_TRIES_TO_ACCEPT,
            State::Holding { ends_at, .. } => ends_at.is_some_and(|end| end <= now),
        };
        if gives_up {
            *self = Self::start(now);
        }
        let is_first = self.tries == 0;
        if is_first && !matches!(self.state, State::Accepting(_)) {
            self.number = Some(random.four());
        }
        let number = self.number?;
        let wait = FIRST_WAIT
            .checked_shl(self.tries)
            .map_or(LONGEST_WAIT, |wait| wait.min(LONGEST_WAIT));
        self.tries = (self.tries + 1).min(Milliseconds::BITS / 2);
        let wait = now.after(wait + Milliseconds::from(random.two() % 1_024));
        let (request, next_at, to_server_only) = match self.state {
            State::Asking => (Request::Discover, wait, false),
            State::Accepting(Lease {
                address, server, ..
            }) => (Request::Accept { address, server }, wait, false),
            State::Holding { lease, ends_at } => {
                let end = ends_at?;
                let left = end.since(now);
                let next = now
                    .after((left / 2).max(SHORTEST_BETWEEN_RENEWALS))
                    .min(end);
                let request = Request::Renew {
                    address: lease.address,
                };
                let whole = Milliseconds::from(lease.seconds) * SECOND;
                (request, next, left > whole / 8)
            }
        };
        self.next_at = Some(next_at);
        Some(Sent {
            request,
            number,
            to_server_only,
        })
    }
}
