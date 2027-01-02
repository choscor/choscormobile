#![no_std]
#![no_main]

use choscormobile_internet::connection::Read;
use choscormobile_internet::ethernet::Station;
use choscormobile_internet::lines::{Lines, Problem, Wanted};
use choscormobile_internet::random::Random;
use choscormobile_internet::time::Moment;
use choscormobile_internet::wire::{
    LONGEST_HOST, MOST_BYTES_AT_ONCE, Request, Words, count_to_words, opened_to_words,
    read_to_words, state_to_words,
};
use choscormobile_kcore::system::{Message, Status};
use choscormobile_netbox::addresses_to_words;
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{Slot, exit, notify, random_words, receive_until, reply};
use choscormobile_user::layout::{FROM_NETWORK, TO_NETWORK};
use choscormobile_user::network::{BUFFER_BYTES, BUFFERS, NetworkCard};
use choscormobile_user::shared::Shared;

const REQUESTS: Slot = Slot(0);
const CARD: Slot = Slot(1);
const CLIENT: Slot = Slot(2);
const BADGE_OF_CLIENT: u64 = 1;
const MOST_FRAMES_AT_ONCE: usize = 64;
const MILLISECONDS_PER_SECOND: u64 = 1_000;
const LONGEST_SLEEP: u64 = 24 * 60 * 60 * MILLISECONDS_PER_SECOND;

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

struct Dice {
    words: [u64; 4],
    used: usize,
}

impl Random for Dice {
    fn next(&mut self) -> u64 {
        if self.used == self.words.len() {
            self.words = random_words().unwrap_or_else(|| exit());
            self.used = 0;
        }
        let word = core::mem::take(&mut self.words[self.used]);
        self.used += 1;
        word
    }
}

struct Desk {
    card: NetworkCard,
    next_buffer: u16,
    lines: Option<Lines<Dice>>,
    to_network: Shared,
    from_network: Shared,
}

fn main(_: u64) {
    let mut desk = Desk {
        card: NetworkCard(CARD),
        next_buffer: 0,
        lines: None,
        to_network: Shared::new(TO_NETWORK, MOST_BYTES_AT_ONCE),
        from_network: Shared::new(FROM_NETWORK, MOST_BYTES_AT_ONCE),
    };
    loop {
        let wakes_at = desk.work();
        let request = receive_until(REQUESTS, wakes_at);
        if request.status == Status::Completed {
            let words = Request::from_words(request.message.0)
                .filter(|_| request.badge == BADGE_OF_CLIENT)
                .map_or([0; 4], |request| desk.answer(request));
            reply(Message(words));
        }
    }
}

impl Desk {
    fn work(&mut self) -> u64 {
        if self.lines.is_none() {
            self.lines = self.card.address().map(|address| {
                let dice = Dice {
                    words: [0; 4],
                    used: 4,
                };
                Lines::start(Station(address), dice, now())
            });
        }
        let Some(lines) = &mut self.lines else {
            return ticks_at(now().after(LONGEST_SLEEP));
        };
        let mut room = [0; BUFFER_BYTES];
        let mut has_more = true;
        for _ in 0..MOST_FRAMES_AT_ONCE {
            let Some(frame) = self.card.take_received(&mut room) else {
                has_more = false;
                break;
            };
            lines.receive(frame, now());
            send_all(lines, &mut self.card, &mut self.next_buffer);
        }
        send_all(lines, &mut self.card, &mut self.next_buffer);
        if lines.has_news() {
            notify(CLIENT);
        }
        if has_more {
            return ticks();
        }
        let latest = now().after(LONGEST_SLEEP);
        ticks_at(
            lines
                .wakes_at(now())
                .map_or(latest, |moment| moment.min(latest)),
        )
    }

    fn answer(&mut self, request: Request) -> Words {
        let Some(lines) = &mut self.lines else {
            return match request {
                Request::Open { .. } => opened_to_words(Err(Problem::NoNetwork)),
                _ => [0; 4],
            };
        };
        let now = now();
        match request {
            Request::Describe => addresses_to_words(lines.addresses(now)),
            Request::Open {
                owner,
                port,
                reach,
                host_bytes,
            } => {
                let mut host = [0; LONGEST_HOST];
                self.to_network.load(&mut host[..host_bytes]);
                let opened = core::str::from_utf8(&host[..host_bytes])
                    .map_err(|_| Problem::NoSuchName)
                    .and_then(|host| lines.open(owner, Wanted { host, port, reach }, now));
                opened_to_words(opened)
            }
            Request::State { owner, line } => state_to_words(lines.state(owner, line)),
            Request::Write { owner, line, count } => {
                let mut bytes = [0; MOST_BYTES_AT_ONCE];
                let bytes = &mut bytes[..count];
                self.to_network.load(bytes);
                count_to_words(lines.connection(owner, line).map(|line| line.write(bytes)))
            }
            Request::Read { owner, line, room } => {
                let mut bytes = [0; MOST_BYTES_AT_ONCE];
                let connection = lines.connection(owner, line);
                let read = connection.map(|line| line.read(&mut bytes[..room], now));
                if let Some(Read::Bytes(count)) = read {
                    self.from_network.store(0, &bytes[..count]);
                }
                read_to_words(read)
            }
            Request::Finish { owner, line } => {
                if let Some(line) = lines.connection(owner, line) {
                    line.finish();
                }
                [0; 4]
            }
            Request::Close { owner, line } => {
                lines.close(owner, line);
                [0; 4]
            }
            Request::CloseAll { owner } => {
                lines.close_all(owner);
                [0; 4]
            }
        }
    }
}

fn send_all(lines: &mut Lines<Dice>, card: &mut NetworkCard, next_buffer: &mut u16) {
    let mut room = [0; BUFFER_BYTES];
    while let Some(used) = lines.next_frame(now(), &mut room) {
        for _ in 0..BUFFERS {
            let buffer = *next_buffer;
            *next_buffer = (buffer + 1) % BUFFERS;
            if card.send(buffer, &room[..used]) {
                break;
            }
        }
    }
}

fn now() -> Moment {
    let per_millisecond = (ticks_per_second() / MILLISECONDS_PER_SECOND).max(1);
    Moment(ticks() / per_millisecond)
}

fn ticks_at(moment: Moment) -> u64 {
    let per_millisecond = (ticks_per_second() / MILLISECONDS_PER_SECOND).max(1);
    moment.0.saturating_mul(per_millisecond)
}
