#![no_std]
#![no_main]
#![expect(clippy::float_arithmetic)]

use core::array;

use choscormobile_kcore::system::{Message, Status};
use choscormobile_user::clock::{ticks, ticks_to_ns};
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{Slot, notify, random_words, receive, reply, unix_time_ns};
use choscormobile_user::layout::{PAGE_SIZE, PLACES_OF_PAGES, WINDOWS_OF_PAGES};
use choscormobile_user::screen::SCALE_PERCENT;
use choscormobile_user::shared::Shared;
use choscormobile_webdesk::{Counter, FRESH, Moment, WINDOW_BYTES, Window};

const REQUESTS: Slot = Slot(0);
const PLACE_BYTES: usize = PAGE_SIZE + WINDOW_BYTES;
const NANOSECONDS_PER_MILLISECOND: u64 = 1_000_000;

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

struct Place {
    finished: Shared,
    window: Shared,
}

impl Place {
    fn of(client: u64) -> Option<Self> {
        if client == 0 || client > PLACES_OF_PAGES {
            return None;
        }
        let place = usize::try_from(client - 1).ok()?;
        let start = WINDOWS_OF_PAGES + place * PLACE_BYTES;
        Some(Self {
            finished: Shared::new(start, size_of::<u64>()),
            window: Shared::new(start + PAGE_SIZE, WINDOW_BYTES),
        })
    }
}

impl Window for Place {
    fn load(&self, into: &mut [u8]) {
        self.window.load(into);
    }

    fn store(&mut self, from: &[u8]) {
        self.window.store(0, from);
    }

    fn store_pixels(&mut self, from: &[u32]) {
        self.window.store_pixels(from);
    }

    fn finished(&mut self, number: u64) {
        self.finished.store(0, &number.to_le_bytes());
    }
}

fn tell(client: u64) {
    notify(Slot(client));
}

fn secret() -> [u32; 8] {
    let words = random_words().unwrap_or_default();
    array::from_fn(|place| {
        let [low, high] = [0, 32].map(|shift| (words[place / 2] >> shift) & 0xFFFF_FFFF);
        u32::try_from(if place.is_multiple_of(2) { low } else { high }).unwrap_or_default()
    })
}

fn main(_: u64) {
    #[expect(clippy::cast_precision_loss)]
    let scale = SCALE_PERCENT as f32 / 100.0;
    let mut counter = Counter::new(scale);
    for client in 1..=PLACES_OF_PAGES {
        if let Some(mut place) = Place::of(client) {
            place.finished(FRESH);
            tell(client);
        }
    }
    loop {
        let request = receive(REQUESTS);
        if request.status != Status::Completed {
            continue;
        }
        let Some(mut place) = Place::of(request.badge) else {
            reply(Message([0; 4]));
            continue;
        };
        reply(Message(counter.answer(
            request.badge,
            request.message.0,
            &mut place,
        )));
        if counter.client_to_serve() == Some(request.badge) {
            let moment = Moment {
                now: ticks_to_ns(ticks()) / NANOSECONDS_PER_MILLISECOND,
                unix: unix_time_ns() / NANOSECONDS_PER_MILLISECOND,
                seed: random_words().map_or(0, |words| words[0]),
                secret: secret(),
            };
            counter.work(moment, &mut place);
            HEAP.give_back();
            tell(request.badge);
        }
    }
}
