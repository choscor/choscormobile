use crate::{MANAGER, WINDOW_BYTES};
use alloc::vec;
use alloc::vec::Vec;
use choscormobile_internet::connection;
use choscormobile_internet::internet::Reach;
use choscormobile_internet::lines::{self, Problem, Wanted};
use choscormobile_internet::places::Ticket;
use choscormobile_internet::wire::addresses_to_words;
use choscormobile_kcore::system::{Message, Status};
use choscormobile_netbox::{LONGEST_SLEEP, NetworkService, now, ticks_at};
use choscormobile_tls::channel::Trust;
use choscormobile_tls::lines::{Lines, MOST_PLACES, Network, Pass, Read};
use choscormobile_tls::wire::{
    Permission, Request, Words, count_to_words, opened_to_words, read_to_words, state_to_words,
};
use choscormobile_user::clock::ticks;
use choscormobile_user::kernel::{Slot, notify, random_words, receive_until, reply, unix_time_ns};
use choscormobile_user::layout::WINDOWS_OF_INTERNET;
use choscormobile_user::shared::Shared;
use choscormobile_user::shell::{NO_PASS, read_passes};

const REQUESTS: Slot = Slot(0);
const NETWORK: Slot = Slot(1);
const KEEPER: Slot = Slot(10);
const FIRST_CLIENT: u64 = 2;
const WORD_BYTES: usize = 8;
const NANOSECONDS_PER_SECOND: u64 = 1_000_000_000;
const NOT_DONE: Words = [0; 4];

struct Service(NetworkService);

impl Network for Service {
    fn open(&mut self, owner: u64, wanted: Wanted<'_>) -> Result<Ticket, Problem> {
        self.0.open(owner, wanted)
    }

    fn state(&mut self, owner: u64, line: Ticket) -> Option<lines::State> {
        self.0.state(owner, line)
    }

    fn write(&mut self, owner: u64, line: Ticket, bytes: &[u8]) -> Option<usize> {
        self.0.write(owner, line, bytes)
    }

    fn read(&mut self, owner: u64, line: Ticket, into: &mut [u8]) -> Option<connection::Read> {
        self.0.read(owner, line, into)
    }

    fn finish(&mut self, owner: u64, line: Ticket) {
        self.0.finish(owner, line);
    }

    fn close(&mut self, owner: u64, line: Ticket) {
        self.0.close(owner, line);
    }

    fn close_all(&mut self, owner: u64) {
        self.0.close_all(owner);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Manager {
    Keeper(Reach),
    Checks,
}

struct Desk {
    manager: Manager,
    lines: Lines<Service>,
    bytes: Vec<u8>,
}

pub fn serve(test_authority: &[u8], manager: Manager) {
    let trust = Trust::in_known_authorities_and(test_authority, fill, unix_seconds);
    let Some(trust) = trust else {
        return;
    };
    let mut desk = Desk {
        manager,
        lines: Lines::new(Service(NetworkService::new(NETWORK)), trust),
        bytes: vec![0; WINDOW_BYTES],
    };
    desk.ask_keeper();
    loop {
        let has_more = desk.lines.work(now());
        for (place, client) in (0..MOST_PLACES).zip(FIRST_CLIENT..) {
            if desk.lines.take_news(place) {
                notify(Slot(client));
            }
        }
        let latest = now().after(LONGEST_SLEEP);
        let wakes_at = desk.lines.wakes_at().map_or(latest, |at| at.min(latest));
        let until = if has_more {
            ticks()
        } else {
            ticks_at(wakes_at)
        };
        let request = receive_until(REQUESTS, until);
        if request.status == Status::Completed {
            let answer = desk.answer(request.badge, request.message.0);
            reply(Message(answer.unwrap_or(NOT_DONE)));
        } else if request.status == Status::Notified {
            desk.ask_keeper();
        }
    }
}

impl Desk {
    fn ask_keeper(&mut self) {
        let Manager::Keeper(reach) = self.manager else {
            return;
        };
        let addresses = NetworkService::new(NETWORK).addresses();
        let addresses = addresses_to_words(addresses.unwrap_or_default());
        let mut passes = [NO_PASS; MOST_PLACES];
        if !read_passes(KEEPER, addresses, &mut passes) {
            return;
        }
        for (place, pass) in passes.into_iter().enumerate() {
            let pass = (pass != NO_PASS).then_some(Pass(pass));
            if pass != self.lines.pass(place) {
                match pass {
                    Some(pass) => self.lines.allow(place, reach, pass),
                    None => self.lines.forbid(place),
                }
                self.clear(place);
            }
        }
    }

    fn clear(&mut self, place: usize) {
        self.bytes.fill(0);
        window_of(place).clear(WINDOW_BYTES);
    }

    fn answer(&mut self, badge: u64, words: Words) -> Option<Words> {
        if badge == MANAGER && self.manager == Manager::Checks {
            let place = match Permission::from_words(words)? {
                Permission::Allow { place, reach, pass } => {
                    self.lines.allow(place, reach, pass);
                    place
                }
                Permission::Forbid { place } => {
                    self.lines.forbid(place);
                    place
                }
            };
            self.clear(place);
            return Some(count_to_words(Some(0)));
        }
        let place = usize::try_from(badge.checked_sub(1)?).ok()?;
        if place >= MOST_PLACES {
            return None;
        }
        let (request, pass) = Request::from_words(words)?;
        if !self.lines.is_allowed(place, pass) {
            self.ask_keeper();
        }
        let mut window = window_of(place);
        let lines = &mut self.lines;
        if !lines.is_allowed(place, pass) {
            return Some(opened_to_words(Err(Problem::NotAllowed)));
        }
        Some(match request {
            Request::Open { port, host_bytes } => {
                let host = &mut self.bytes[..host_bytes];
                window.load(host);
                let host = core::str::from_utf8(host).map_err(|_| Problem::NoSuchName);
                opened_to_words(host.and_then(|host| lines.open(place, host, port, now())))
            }
            Request::State { line } => state_to_words(lines.state(place, line)),
            Request::Write { line, count } => {
                let bytes = &mut self.bytes[..count];
                window.load(bytes);
                count_to_words(lines.write(place, line, bytes))
            }
            Request::Read { line, room } => {
                let read = lines.read(place, line, &mut self.bytes[..room]);
                if let Some(Read::Bytes(count)) = read {
                    window.store(0, &self.bytes[..count]);
                }
                read_to_words(read)
            }
            Request::Finish { line } => {
                lines.finish(place, line);
                NOT_DONE
            }
            Request::Close { line } => {
                lines.close(place, line);
                NOT_DONE
            }
            Request::CloseAll => {
                lines.close_all(place);
                NOT_DONE
            }
        })
    }
}

const fn window_of(place: usize) -> Shared {
    Shared::new(WINDOWS_OF_INTERNET + place * WINDOW_BYTES, WINDOW_BYTES)
}

fn fill(bytes: &mut [u8]) -> bool {
    bytes.chunks_mut(4 * WORD_BYTES).all(|part| {
        let Some(words) = random_words() else {
            return false;
        };
        for (chunk, word) in part.chunks_mut(WORD_BYTES).zip(words) {
            chunk.copy_from_slice(&word.to_le_bytes()[..chunk.len()]);
        }
        true
    })
}

fn unix_seconds() -> u64 {
    unix_time_ns() / NANOSECONDS_PER_SECOND
}
