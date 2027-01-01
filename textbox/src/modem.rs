#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_modem::simulated::Network;
use choscormobile_modem::wire::{News, Request};
use choscormobile_sms::line::{Event, Line as _};
use choscormobile_sms::transfer::Encoded;
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{
    Slot, notify, random_words, receive, receive_until, reply, unix_time_ns,
};
use choscormobile_user::layout::{MODEM_PAGE, PAGE_SIZE};
use choscormobile_user::shared::Shared;
use choscormobile_user::texts::{ARRIVING, MOST_MODEM_OCTETS};

const REQUESTS: Slot = Slot(0);
const TEXTS: Slot = Slot(1);
const NANOSECONDS_PER_SECOND: u64 = 1_000_000_000;

#[global_allocator]
static HEAP: Heap = Heap::new();

choscormobile_user::program!(main);

fn main(_: u64) {
    let Some([start, ..]) = random_words() else {
        return;
    };
    let mut page = Shared::new(MODEM_PAGE, PAGE_SIZE);
    let mut network = Network::new(now());
    let mut has_told = false;
    notify(TEXTS);
    loop {
        let wakes_at = network.next_due().filter(|_| !has_told);
        let request = match wakes_at {
            None => receive(REQUESTS),
            Some(due) => receive_until(REQUESTS, ticks_at(due)),
        };
        network.set_time(now());
        if request.status != Status::Completed {
            let is_due = network.next_due().is_some_and(|due| due <= now());
            if is_due && !has_told {
                notify(TEXTS);
                has_told = true;
            }
            continue;
        }
        let [words @ .., _] = request.message.0;
        let [first, second, third] = match Request::from_words(words) {
            None => [0; 3],
            Some(Request::Submit { length }) => {
                let is_taken = sent(&page, length).is_some_and(|message| network.submit(&message));
                has_told = false;
                [u64::from(is_taken), 0, 0]
            }
            Some(Request::Next) => {
                let news = network.next_event().map(|event| match event {
                    Event::Answered(answer) => News::Answered(answer),
                    Event::Arrived(arrival, message) => {
                        page.store(ARRIVING, message.octets());
                        let length = message.octets().len();
                        News::Arrived { arrival, length }
                    }
                });
                has_told = false;
                News::to_words(news)
            }
            Some(Request::Acknowledge(arrival, outcome)) => {
                network.acknowledge(arrival, outcome);
                [0; 3]
            }
        };
        reply(Message([start, first, second, third]));
    }
}

fn now() -> i64 {
    (unix_time_ns() / NANOSECONDS_PER_SECOND).cast_signed()
}

fn ticks_at(unix_seconds: i64) -> u64 {
    let left = u64::try_from(unix_seconds - now()).unwrap_or(0);
    ticks() + left * ticks_per_second()
}

fn sent(page: &Shared, length: usize) -> Option<Encoded> {
    let mut octets = [0; MOST_MODEM_OCTETS];
    let octets = octets.get_mut(..length)?;
    page.load(octets);
    Encoded::from_octets(octets)
}
