#![no_std]
#![no_main]

extern crate alloc;

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use choscormobile_kcore::system::{Message, Status};
use choscormobile_modem::wire::{self, News};
use choscormobile_sms::client::{Counter, Request};
use choscormobile_sms::desk::Desk;
use choscormobile_sms::journal::Files;
use choscormobile_sms::line::{Arrival, Event, Kept, Line};
use choscormobile_sms::outbox::State;
use choscormobile_sms::transfer::Encoded;
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{Received, Slot, call_within, receive_until, reply, unix_time_ns};
use choscormobile_user::layout::{MODEM_PAGE, PAGE_SIZE, STORE_WINDOW};
use choscormobile_user::shared::Shared;
use choscormobile_user::shell::tell_about_texts;
use choscormobile_user::store::{Answer, MOST_DEPOSITED_BYTES, StoreService, WINDOW_BYTES};
use choscormobile_user::text::Console;
use choscormobile_user::texts::{
    ARRIVING, CLIENT, MOST_MODEM_OCTETS, SENDING, claim_texts_store, report_silent_modem,
};
use core::fmt::Write as _;

const REQUESTS: Slot = Slot(0);
const MODEM: Slot = Slot(1);
const KEEPER: Slot = Slot(2);
const SHELL: Slot = Slot(3);
const CONSOLE: Slot = Slot(4);
const LONGEST_SLEEP: i64 = 24 * 60 * 60;
const SECONDS_BEFORE_ANOTHER_TRY: i64 = 15;
const NANOSECONDS_PER_SECOND: u64 = 1_000_000_000;
const SECONDS_OF_REST: u64 = 1;
const LONGEST_NAME: usize = 64;
const PATIENCE_IN_SECONDS: u64 = 5;

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

struct Modem {
    page: Shared,
    start: Option<u64>,
    lost_it: bool,
}

impl Modem {
    fn ask(&mut self, request: wire::Request) -> Option<[u64; 3]> {
        let [first, second, third] = request.to_words();
        let request = Message([first, second, third, 0]);
        let answer = call_within(PATIENCE_IN_SECONDS, MODEM, request);
        if answer.status == Status::DeadlinePassed {
            report_silent_modem(KEEPER);
        }
        let [start, words @ ..] = answer.message.0;
        if answer.status != Status::Completed {
            self.lost_it |= self.start.take().is_some();
            return None;
        }
        self.lost_it |= self
            .start
            .replace(start)
            .is_some_and(|known| known != start);
        Some(words)
    }
}

impl Line for Modem {
    fn submit(&mut self, message: &Encoded) -> bool {
        if self.lost_it || self.start.is_none() {
            return false;
        }
        self.page.store(SENDING, message.octets());
        let length = message.octets().len();
        self.ask(wire::Request::Submit { length })
            .is_none_or(|[is_taken, ..]| is_taken == 1)
    }

    fn next_event(&mut self) -> Option<Event> {
        let words = self.ask(wire::Request::Next)?;
        match News::from_words(words)? {
            News::Answered(answer) => Some(Event::Answered(answer)),
            News::Arrived { arrival, length } => {
                let mut octets = [0; MOST_MODEM_OCTETS];
                let message = octets.get_mut(..length).and_then(|octets| {
                    Shared::new(MODEM_PAGE + ARRIVING, MOST_MODEM_OCTETS).load(octets);
                    Encoded::from_octets(octets)
                });
                Some(Event::Arrived(
                    arrival,
                    message.unwrap_or(Encoded::UNREADABLE),
                ))
            }
        }
    }

    fn acknowledge(&mut self, arrival: Arrival, outcome: Kept) {
        self.ask(wire::Request::Acknowledge(arrival, outcome));
    }
}

struct Stored(StoreService);

impl Files for Stored {
    fn names(&mut self) -> Option<Vec<String>> {
        let mut names = Vec::new();
        let mut name = [0; LONGEST_NAME];
        loop {
            match self.0.list(names.len() as u64, &mut name) {
                Ok((used, _)) => names.push(String::from_utf8_lossy(&name[..used]).into_owned()),
                Err(Answer::NotFound) => return Some(names),
                Err(_) => return None,
            }
        }
    }

    fn load(&mut self, name: &str) -> Option<Vec<u8>> {
        let mut contents = vec![0; WINDOW_BYTES];
        let (length, copied) = self.0.read(name.as_bytes(), 0, &mut contents).ok()?;
        contents.truncate(copied);
        contents.shrink_to_fit();
        (length == copied as u64).then_some(contents)
    }

    fn save(&mut self, name: &str, contents: &[u8]) -> bool {
        self.0.save(name.as_bytes(), contents).is_ok()
    }

    fn remove(&mut self, name: &str) {
        let _ = self.0.remove(name.as_bytes());
    }

    fn deposit(&mut self, contents: &[u8]) -> bool {
        self.0.deposit(contents).is_ok()
    }

    fn deposits(&mut self) -> Option<Vec<Vec<u8>>> {
        let mut deposits = Vec::new();
        let mut contents = [0; MOST_DEPOSITED_BYTES];
        loop {
            match self.0.read_deposit(deposits.len() as u64, &mut contents) {
                Ok(length) => deposits.push(contents[..length].to_vec()),
                Err(Answer::NotFound) => return Some(deposits),
                Err(_) => return None,
            }
        }
    }

    fn clear_deposits(&mut self) -> bool {
        self.0.clear_deposits().is_ok()
    }
}

#[derive(PartialEq, Eq)]
struct Told {
    is_locked: bool,
    waiting: usize,
    states: Vec<(u32, State)>,
}

#[derive(Default)]
struct Teller(Option<Told>);

impl Teller {
    fn tell(&mut self, desk: &Desk) {
        let news = Told {
            is_locked: desk.is_locked(),
            waiting: desk.waiting(),
            states: desk.states().collect(),
        };
        if !desk.has_started() || self.0.as_ref() == Some(&news) {
            return;
        }
        let Told {
            waiting, states, ..
        } = self.0.insert(news);
        tell_about_texts(SHELL, *waiting as u64);
        let is_delivered = |(_, state): &&(u32, State)| *state == State::Delivered;
        let delivered = states.iter().filter(is_delivered).count();
        let _ = writeln!(
            Console(CONSOLE),
            "texts: {waiting} waiting, {delivered} delivered"
        );
    }
}

fn main(_: u64) {
    let mut modem = Modem {
        page: Shared::new(MODEM_PAGE, PAGE_SIZE),
        start: None,
        lost_it: false,
    };
    let mut store = None;
    let mut desk = Desk::default();
    let mut counter = Counter::default();
    let mut teller = Teller::default();
    let mut rests_until: Option<u64> = None;
    loop {
        if store.is_none() {
            store = claim_texts_store(KEEPER)
                .map(|right| Stored(StoreService::new(right, STORE_WINDOW)));
        }
        let mut wakes_at = now() + LONGEST_SLEEP;
        if let Some(store) = &mut store {
            if !follows_the_lock(&mut desk, store) {
                wakes_at = now() + SECONDS_BEFORE_ANOTHER_TRY;
            }
            if rests_until.is_none_or(|until| until <= ticks()) {
                let mut has_more = desk.work(now(), &mut modem, store);
                if core::mem::take(&mut modem.lost_it) {
                    desk.lost_the_line(store);
                    has_more = desk.work(now(), &mut modem, store);
                }
                rests_until = has_more.then(|| ticks() + SECONDS_OF_REST * ticks_per_second());
            }
            if let Some(tries_at) = desk.wakes_at() {
                wakes_at = wakes_at.min(tries_at);
            }
        } else {
            wakes_at = now() + SECONDS_BEFORE_ANOTHER_TRY;
        }
        teller.tell(&desk);
        let request = receive_until(REQUESTS, rests_until.unwrap_or_else(|| ticks_at(wakes_at)));
        if request.status == Status::Completed {
            reply(Message(answer(
                &request,
                &mut counter,
                &mut desk,
                &mut store,
            )));
            teller.tell(&desk);
        }
    }
}

fn answer(
    request: &Received,
    counter: &mut Counter,
    desk: &mut Desk,
    store: &mut Option<Stored>,
) -> [u64; 4] {
    let request = Request::from_words(request.message.0).filter(|_| request.badge == CLIENT);
    match (request, store) {
        (Some(request), Some(store)) => counter.answer(request, now(), desk, store),
        _ => [0; 4],
    }
}

fn follows_the_lock(desk: &mut Desk, store: &mut Stored) -> bool {
    let is_open = store.0.state().is_ok();
    if !is_open {
        desk.lock();
    }
    !is_open || desk.unlock(store)
}

fn now() -> i64 {
    (unix_time_ns() / NANOSECONDS_PER_SECOND).cast_signed()
}

fn ticks_at(unix_seconds: i64) -> u64 {
    let left = u64::try_from(unix_seconds - now()).unwrap_or(0);
    ticks() + left * ticks_per_second()
}
