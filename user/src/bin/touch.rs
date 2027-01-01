#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_touch::fingers::{Event, FINGERS, Fingers};
use choscormobile_touch::layout::{
    AVAILABLE_INDEX_OFFSET, AVAILABLE_RING_OFFSET, EVENT_BYTES, EVENTS, EVENTS_OFFSET,
    USED_ENTRY_BYTES, USED_INDEX_OFFSET, USED_RING_OFFSET,
};
use choscormobile_user::clock::{ticks, ticks_to_ns};
use choscormobile_user::kernel::{Received, Slot, notify, receive, reply_and_receive};
use choscormobile_user::layout::{TOUCH_EVENTS, TOUCH_RECYCLED};
use choscormobile_user::screen::{HEIGHT, WIDTH};
use choscormobile_user::touch::{IS_PRESENT, NEXT, TimedTouch};
use core::sync::atomic::{Ordering, fence};

const REQUESTS: Slot = Slot(0);
const APP: Slot = Slot(1);
const WAITING_TOUCHES: usize = 128;
const ROOM_TO_CANCEL: usize = FINGERS;
const NANOSECONDS_PER_MILLISECOND: u64 = 1_000_000;

choscormobile_user::program!(main);

struct Waiting {
    touches: [Option<TimedTouch>; WAITING_TOUCHES],
    first: usize,
    count: usize,
}

impl Waiting {
    const fn push(&mut self, touch: TimedTouch) {
        if self.count < WAITING_TOUCHES {
            self.touches[(self.first + self.count) % WAITING_TOUCHES] = Some(touch);
            self.count += 1;
        }
    }

    fn pop(&mut self) -> Option<TimedTouch> {
        let touch = self.touches[self.first].take()?;
        self.first = (self.first + 1) % WAITING_TOUCHES;
        self.count -= 1;
        Some(touch)
    }

    const fn is_nearly_full(&self) -> bool {
        self.count + 2 * ROOM_TO_CANCEL >= WAITING_TOUCHES
    }
}

fn main(_: u64) {
    let size = |pixels: usize| u32::try_from(pixels).unwrap_or(0);
    let mut fingers = Fingers::new(size(WIDTH), size(HEIGHT));
    let mut waiting = Waiting {
        touches: [None; WAITING_TOUCHES],
        first: 0,
        count: 0,
    };
    let mut next_event = 0_u16;
    let is_present = read_u16(TOUCH_RECYCLED + AVAILABLE_INDEX_OFFSET) != 0;
    let mut request = receive(REQUESTS);
    loop {
        if is_present {
            collect_events(&mut next_event, &mut fingers, &mut waiting);
        }
        request = respond(&request, is_present, &mut waiting);
    }
}

fn respond(request: &Received, is_present: bool, waiting: &mut Waiting) -> Received {
    if request.status != Status::Completed {
        if waiting.count > 0 {
            notify(APP);
        }
        return receive(REQUESTS);
    }
    let answer = match request.message.0[0] {
        IS_PRESENT => Message([u64::from(is_present), 0, 0, 0]),
        NEXT => waiting
            .pop()
            .map_or_else(Message::default, TimedTouch::to_message),
        _ => Message::default(),
    };
    reply_and_receive(REQUESTS, answer)
}

fn collect_events(next_event: &mut u16, fingers: &mut Fingers, waiting: &mut Waiting) {
    let milliseconds = ticks_to_ns(ticks()) / NANOSECONDS_PER_MILLISECOND;
    for _ in 0..EVENTS {
        if read_u16(TOUCH_EVENTS + USED_INDEX_OFFSET) == *next_event {
            break;
        }
        fence(Ordering::Acquire);
        let position = usize::from(*next_event % EVENTS);
        let used = read_u32(TOUCH_EVENTS + USED_RING_OFFSET + position * USED_ENTRY_BYTES);
        let buffer = u16::try_from(used).unwrap_or(0) % EVENTS;
        let event = read_event(usize::from(buffer));
        let mut report = |touch| {
            waiting.push(TimedTouch {
                touch,
                milliseconds,
            });
        };
        fingers.apply(event, &mut report);
        if waiting.is_nearly_full() {
            fingers.cancel_all(|touch| {
                waiting.push(TimedTouch {
                    touch,
                    milliseconds,
                });
            });
        }
        *next_event = next_event.wrapping_add(1);
        recycle(position, buffer, next_event.wrapping_add(EVENTS));
    }
}

fn read_event(buffer: usize) -> Event {
    let address = TOUCH_EVENTS + EVENTS_OFFSET + buffer * EVENT_BYTES;
    Event::from_bits(unsafe { (address as *const u64).read_volatile() })
}

fn recycle(position: usize, buffer: u16, available: u16) {
    let entry = TOUCH_RECYCLED + AVAILABLE_RING_OFFSET + position * size_of::<u16>();
    write_u16(entry, buffer);
    fence(Ordering::Release);
    write_u16(TOUCH_RECYCLED + AVAILABLE_INDEX_OFFSET, available);
}

fn read_u16(address: usize) -> u16 {
    unsafe { (address as *const u16).read_volatile() }
}

fn read_u32(address: usize) -> u32 {
    unsafe { (address as *const u32).read_volatile() }
}

fn write_u16(address: usize, value: u16) {
    unsafe { (address as *mut u16).write_volatile(value) };
}
