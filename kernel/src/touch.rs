use crate::manifest::{TOUCH_DESCRIPTORS, TOUCH_EVENTS, TOUCH_RECYCLED};
use crate::memory::clear_page;
use crate::virtio::{Device, Direction, Kind, Queue, store, wait_for_memory};
use choscormobile_touch::layout::{
    AVAILABLE_INDEX_OFFSET, AVAILABLE_RING_OFFSET, EVENT_BYTES, EVENTS, EVENTS_OFFSET,
};

const NO_FEATURES: u32 = 0;
const ONLY_QUEUE: u32 = 0;

static SCREEN: Device = Device::absent();

const _: () = assert!(EVENTS.is_power_of_two());

pub fn restart() {
    SCREEN.stop();
    for region in [TOUCH_EVENTS, TOUCH_RECYCLED, TOUCH_DESCRIPTORS] {
        region.pages().for_each(clear_page);
    }
    let queue = Queue {
        entries: EVENTS,
        descriptors: TOUCH_DESCRIPTORS.first_page().address(),
        available: TOUCH_RECYCLED.first_page().address(),
        used: TOUCH_EVENTS.first_page().address(),
    };
    offer_every_buffer(&queue);
    if SCREEN.start(Kind::Input, NO_FEATURES, &[(ONLY_QUEUE, &queue)]) {
        SCREEN.look_at_queue(ONLY_QUEUE);
    } else {
        store(queue.available + AVAILABLE_INDEX_OFFSET as u64, 0_u16);
    }
}

fn offer_every_buffer(queue: &Queue) {
    let events = queue.used + EVENTS_OFFSET as u64;
    for event in 0..EVENTS {
        let number = usize::from(event);
        let buffer = events + (number * EVENT_BYTES) as u64;
        queue.describe(event, buffer, EVENT_BYTES, Direction::DeviceWrites, None);
        let entry = AVAILABLE_RING_OFFSET + number * size_of::<u16>();
        store(queue.available + entry as u64, event);
    }
    wait_for_memory();
    store(queue.available + AVAILABLE_INDEX_OFFSET as u64, EVENTS);
}

pub fn stop() {
    SCREEN.stop();
}

pub fn take_interrupt(slot: usize) -> bool {
    SCREEN.take_interrupt(slot) && SCREEN.look_at_queue(ONLY_QUEUE)
}

pub fn listen_again() {
    SCREEN.listen_again();
}
