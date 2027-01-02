#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_netcard::frame::{length_received, length_to_send};
use choscormobile_netcard::layout::{
    BUFFERS, INDEX_OFFSET, OWN_ADDRESS, RECEIVE_AVAILABLE, RECEIVE_USED, RING_OFFSET,
    SEND_AVAILABLE, SEND_LENGTHS, SEND_OFFERED, SEND_USED, USED_ENTRY_BYTES,
};
use choscormobile_netcard::ring::{Finished, Returned, Ring};
use choscormobile_user::kernel::{
    Received, Slot, exit, notify, receive, reply_and_receive, start_device,
};
use choscormobile_user::layout::{NET_REQUESTS, NET_RESULTS};
use choscormobile_user::network::{DESCRIBE, FIND_FREE, SEND, TAKE_RECEIVED};
use core::sync::atomic::{Ordering, fence};

const REQUESTS: Slot = Slot(0);
const OWNER: Slot = Slot(1);
const NO_INTERRUPTS: u16 = 1;
const NO_BUFFER: u64 = u64::MAX;

choscormobile_user::program!(main);

struct Queue {
    ring: Ring,
    available: usize,
    offered: usize,
    used: usize,
}

struct Card {
    is_present: bool,
    received: Queue,
    sent: Queue,
    read_by_owner: Option<u16>,
}

fn main(_: u64) {
    let mut card = Card {
        is_present: false,
        received: Queue::new(
            RECEIVE_AVAILABLE,
            RECEIVE_AVAILABLE + INDEX_OFFSET,
            RECEIVE_USED,
        ),
        sent: Queue::new(SEND_AVAILABLE, SEND_OFFERED, SEND_USED),
        read_by_owner: None,
    };
    store(card.sent.available, NO_INTERRUPTS);
    for buffer in 0..BUFFERS {
        card.received.offer(buffer);
    }
    card.is_present = start_device() == Status::Completed;
    let mut request = receive(REQUESTS);
    loop {
        request = card.respond(&request);
    }
}

impl Card {
    fn respond(&mut self, request: &Received) -> Received {
        if request.status != Status::Completed {
            if self.received.has_news() {
                notify(OWNER);
            }
            return receive(REQUESTS);
        }
        let [kind, buffer, length, _] = request.message.0;
        let answer = match kind {
            DESCRIBE => [
                u64::from(self.is_present),
                load(NET_RESULTS + OWN_ADDRESS),
                0,
                0,
            ],
            FIND_FREE => [1, self.free_to_send(), 0, 0],
            SEND => [
                u64::from(self.send(buffer, length)),
                self.free_to_send(),
                0,
                0,
            ],
            TAKE_RECEIVED => self.take_received().map_or([0; 4], |(buffer, length)| {
                [1, buffer.into(), length.into(), 0]
            }),
            _ => [0; 4],
        };
        reply_and_receive(REQUESTS, Message(answer))
    }

    fn free_to_send(&mut self) -> u64 {
        while self.sent.take_back().is_some() {}
        self.sent.ring.free().map_or(NO_BUFFER, u64::from)
    }

    fn send(&mut self, buffer: u64, length: u64) -> bool {
        let (Ok(buffer), Some(length)) = (u16::try_from(buffer), length_to_send(length)) else {
            return false;
        };
        if buffer >= BUFFERS || self.sent.ring.is_with_card(buffer) {
            return false;
        }
        store(
            NET_REQUESTS + SEND_LENGTHS + usize::from(buffer) * size_of::<u16>(),
            length,
        );
        self.sent.offer(buffer) && start_device() == Status::Completed
    }

    fn take_received(&mut self) -> Option<(u16, u16)> {
        let mut gave_back = self
            .read_by_owner
            .take()
            .is_some_and(|buffer| self.received.offer(buffer));
        let frame = loop {
            let Some(finished) = self.received.take_back() else {
                break None;
            };
            if let Some(length) = length_received(finished.written) {
                self.read_by_owner = Some(finished.buffer);
                break Some((finished.buffer, length));
            }
            gave_back |= self.received.offer(finished.buffer);
        };
        if gave_back {
            start_device();
        }
        frame
    }
}

impl Queue {
    fn new(available: usize, offered: usize, used: usize) -> Self {
        Self {
            ring: Ring::default(),
            available: NET_REQUESTS + available,
            offered: NET_REQUESTS + offered,
            used: NET_RESULTS + used,
        }
    }

    fn offer(&mut self, buffer: u16) -> bool {
        let Some(offer) = self.ring.offer(buffer) else {
            return false;
        };
        let entry = usize::from(offer.place) * size_of::<u16>();
        store(self.available + RING_OFFSET + entry, offer.first_descriptor);
        fence(Ordering::Release);
        store(self.offered, offer.offered);
        true
    }

    fn has_news(&self) -> bool {
        self.ring.has_news(load(self.used + INDEX_OFFSET))
    }

    fn take_back(&mut self) -> Option<Finished> {
        let returned = load(self.used + INDEX_OFFSET);
        fence(Ordering::Acquire);
        let entries = self.used + RING_OFFSET;
        self.ring
            .take_back(returned, |place| {
                let entry = entries + usize::from(place) * USED_ENTRY_BYTES;
                Returned {
                    first_descriptor: load(entry),
                    written: load(entry + size_of::<u32>()),
                }
            })
            .unwrap_or_else(|_| exit())
    }
}

fn load<Value: Copy>(address: usize) -> Value {
    unsafe { (address as *const Value).read_volatile() }
}

fn store<Value>(address: usize, value: Value) {
    unsafe { (address as *mut Value).write_volatile(value) };
}
