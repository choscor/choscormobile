#![no_std]
#![forbid(unsafe_code)]

use choscormobile_internet::connection::Read;
use choscormobile_internet::internet::{Addresses, Reach};
use choscormobile_internet::lines::{Problem, State, Wanted};
use choscormobile_internet::places::Ticket;
use choscormobile_internet::time::{Milliseconds, Moment};
use choscormobile_internet::wire::{
    LONGEST_HOST, MOST_BYTES_AT_ONCE, Request, Words, count_from_words, opened_from_words,
    read_from_words, state_from_words,
};
use choscormobile_kcore::system::{Message, Status};
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::kernel::{Slot, call};
use choscormobile_user::layout::{FROM_NETWORK, TO_NETWORK};
use choscormobile_user::shared::Shared;
use core::net::{Ipv4Addr, Ipv6Addr};

const MILLISECONDS_PER_SECOND: Milliseconds = 1_000;
pub const LONGEST_SLEEP: Milliseconds = 24 * 60 * 60 * MILLISECONDS_PER_SECOND;
const HAS_V4: u64 = 1;
const HAS_V6: u64 = 2;

pub struct NetworkService {
    endpoint: Slot,
    to_network: Shared,
    from_network: Shared,
}

#[must_use]
#[expect(clippy::cast_possible_truncation)]
pub fn addresses_to_words(addresses: Addresses) -> Words {
    let Addresses { v4, v6 } = addresses;
    let known = if v4.is_some() { HAS_V4 } else { 0 } | if v6.is_some() { HAS_V6 } else { 0 };
    let v4 = v4.map_or(0, u32::from);
    let v6 = v6.map_or(0, u128::from);
    let first = (v6 >> u64::BITS) as u64;
    let second = v6 as u64;
    [known, v4.into(), first, second]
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
        let [known, v4, first, second] = self.ask(Request::Describe)?;
        let v4 = u32::try_from(v4).ok().map(Ipv4Addr::from);
        let v6 = u128::from(first) << u64::BITS | u128::from(second);
        Some(Addresses {
            v4: v4.filter(|_| known & HAS_V4 != 0),
            v6: (known & HAS_V6 != 0).then(|| Ipv6Addr::from(v6)),
        })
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
        let answer = call(self.endpoint, Message(request.to_words()));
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
