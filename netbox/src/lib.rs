#![no_std]
#![forbid(unsafe_code)]

use choscormobile_internet::connection::Read;
use choscormobile_internet::internet::{Addresses, Reach};
use choscormobile_internet::lines::{Problem, State, Wanted};
use choscormobile_internet::places::Ticket;
use choscormobile_internet::time::{Milliseconds, Moment};
use choscormobile_internet::wire::{
    LONGEST_HOST, MOST_BYTES_AT_ONCE, Request, Words, addresses_from_words, count_from_words,
    opened_from_words, read_from_words, state_from_words,
};
use choscormobile_kcore::system::{Message, Status};
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::kernel::{Slot, call_or_exit};
use choscormobile_user::layout::{FROM_NETWORK, TO_NETWORK};
use choscormobile_user::shared::Shared;

const MILLISECONDS_PER_SECOND: Milliseconds = 1_000;
const PATIENCE_IN_SECONDS: u64 = 10;
pub const LONGEST_SLEEP: Milliseconds = 24 * 60 * 60 * MILLISECONDS_PER_SECOND;

pub struct NetworkService {
    endpoint: Slot,
    to_network: Shared,
    from_network: Shared,
}

impl NetworkService {
    #[must_use]
    pub const fn new(endpoint: Slot) -> Self {
        Self {
            endpoint,
            to_network: Shared::new(TO_NETWORK, MOST_BYTES_AT_ONCE),
            from_network: Shared::new(FROM_NETWORK, MOST_BYTES_AT_ONCE),
        }
    }

    #[must_use]
    pub fn addresses(&self) -> Option<Addresses> {
        let [v4, first, second, _] = self.ask(Request::Describe)?;
        Some(addresses_from_words([v4, first, second]))
    }

    pub fn open(&mut self, owner: u64, wanted: Wanted<'_>) -> Result<Ticket, Problem> {
        let Wanted { host, port, reach } = wanted;
        if host.len() > LONGEST_HOST {
            return Err(Problem::NoSuchName);
        }
        self.to_network.store(0, host.as_bytes());
        let request = Request::Open {
            owner,
            port,
            reach,
            host_bytes: host.len(),
        };
        self.ask(request)
            .and_then(opened_from_words)
            .unwrap_or(Err(Problem::NoNetwork))
    }

    #[must_use]
    pub fn state(&self, owner: u64, line: Ticket) -> Option<State> {
        self.ask(Request::State { owner, line })
            .and_then(state_from_words)
    }

    pub fn write(&mut self, owner: u64, line: Ticket, bytes: &[u8]) -> Option<usize> {
        let count = bytes.len().min(MOST_BYTES_AT_ONCE);
        self.to_network.store(0, &bytes[..count]);
        self.ask(Request::Write { owner, line, count })
            .and_then(count_from_words)
            .filter(|taken| *taken <= count)
    }

    pub fn read(&mut self, owner: u64, line: Ticket, into: &mut [u8]) -> Option<Read> {
        let room = into.len().min(MOST_BYTES_AT_ONCE);
        let read = self
            .ask(Request::Read { owner, line, room })
            .and_then(read_from_words)?;
        if let Read::Bytes(count) = read {
            self.from_network.load(into.get_mut(..count)?);
        }
        Some(read)
    }

    pub fn finish(&mut self, owner: u64, line: Ticket) {
        self.ask(Request::Finish { owner, line });
    }

    pub fn close(&mut self, owner: u64, line: Ticket) {
        self.ask(Request::Close { owner, line });
    }

    pub fn close_all(&mut self, owner: u64) {
        self.ask(Request::CloseAll { owner });
    }

    fn ask(&self, request: Request) -> Option<Words> {
        let answer = call_or_exit(
            PATIENCE_IN_SECONDS,
            self.endpoint,
            Message(request.to_words()),
        );
        (answer.status == Status::Completed).then_some(answer.message.0)
    }
}

#[must_use]
pub const fn on_the_internet(host: &str, port: u16) -> Wanted<'_> {
    Wanted {
        host,
        port,
        reach: Reach::Internet,
    }
}

#[must_use]
pub fn now() -> Moment {
    let per_millisecond = (ticks_per_second() / MILLISECONDS_PER_SECOND).max(1);
    Moment(ticks() / per_millisecond)
}

#[must_use]
pub fn ticks_at(moment: Moment) -> u64 {
    let per_millisecond = (ticks_per_second() / MILLISECONDS_PER_SECOND).max(1);
    moment.0.saturating_mul(per_millisecond)
}
