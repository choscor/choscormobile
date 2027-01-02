use crate::manifest::{NET_DESCRIPTORS, NET_RECEIVED, NET_REQUESTS, NET_RESULTS, NET_TO_SEND};
use crate::memory::clear_page;
use crate::virtio::{Device, Direction, Kind, Queue, load, store, wait_for_memory};
use choscormobile_netcard::frame::LONGEST;
use choscormobile_netcard::layout::{
    BUFFER_BYTES, BUFFERS, DESCRIPTORS_PER_BUFFER, EMPTY_HEADER, HEADER_BYTES, INDEX_OFFSET,
    OWN_ADDRESS, QUEUE_ENTRIES, RECEIVE_AVAILABLE, RECEIVE_USED, RECEIVED_HEADERS, SEND_AVAILABLE,
    SEND_DESCRIPTORS, SEND_LENGTHS, SEND_OFFERED, SEND_USED,
};

const TELLS_ITS_ADDRESS: u32 = 1 << 5;
const ADDRESS_BITS: u32 = 48;
const RECEIVE_QUEUE: u32 = 0;
const SEND_QUEUE: u32 = 1;

static CARD: Device = Device::absent();

const fn at(region: u64, offset: usize) -> u64 {
    region + offset as u64
}

fn receive_queue() -> Queue {
    Queue {
        entries: QUEUE_ENTRIES,
        descriptors: NET_DESCRIPTORS.first_page().address(),
        available: at(NET_REQUESTS.first_page().address(), RECEIVE_AVAILABLE),
        used: at(NET_RESULTS.first_page().address(), RECEIVE_USED),
    }
}

fn send_queue() -> Queue {
    Queue {
        entries: QUEUE_ENTRIES,
        descriptors: at(NET_DESCRIPTORS.first_page().address(), SEND_DESCRIPTORS),
        available: at(NET_REQUESTS.first_page().address(), SEND_AVAILABLE),
        used: at(NET_RESULTS.first_page().address(), SEND_USED),
    }
}

pub fn restart() {
    CARD.stop();
    for region in [
        NET_REQUESTS,
        NET_RESULTS,
        NET_DESCRIPTORS,
        NET_RECEIVED,
        NET_TO_SEND,
    ] {
        region.pages().for_each(clear_page);
    }
    let (receive, send) = (receive_queue(), send_queue());
    for buffer in 0..BUFFERS {
        describe_received(&receive, buffer);
        describe_sent(&send, buffer, LONGEST);
    }
    CARD.start(
        Kind::Network,
        TELLS_ITS_ADDRESS,
        &[(RECEIVE_QUEUE, &receive), (SEND_QUEUE, &send)],
    );
    let address = CARD.first_setting() & ((1 << ADDRESS_BITS) - 1);
    store(at(NET_RESULTS.first_page().address(), OWN_ADDRESS), address);
}

fn describe_received(queue: &Queue, buffer: u16) {
    let number = usize::from(buffer);
    let first = buffer * DESCRIPTORS_PER_BUFFER;
    let results = NET_RESULTS.first_page().address();
    queue.describe(
        first,
        at(results, RECEIVED_HEADERS + number * HEADER_BYTES),
        HEADER_BYTES,
        Direction::DeviceWrites,
        Some(first + 1),
    );
    queue.describe(
        first + 1,
        at(NET_RECEIVED.first_page().address(), number * BUFFER_BYTES),
        usize::from(LONGEST),
        Direction::DeviceWrites,
        None,
    );
}

fn describe_sent(queue: &Queue, buffer: u16, length: u16) {
    let first = buffer * DESCRIPTORS_PER_BUFFER;
    queue.describe(
        first,
        at(NET_DESCRIPTORS.first_page().address(), EMPTY_HEADER),
        HEADER_BYTES,
        Direction::DeviceReads,
        Some(first + 1),
    );
    queue.describe(
        first + 1,
        at(
            NET_TO_SEND.first_page().address(),
            usize::from(buffer) * BUFFER_BYTES,
        ),
        usize::from(length.min(LONGEST)),
        Direction::DeviceReads,
        None,
    );
}

pub fn stop() {
    CARD.stop();
}

pub fn look_at_requests() -> bool {
    let send = send_queue();
    let lengths = at(NET_REQUESTS.first_page().address(), SEND_LENGTHS);
    for buffer in 0..BUFFERS {
        let length = load::<u16>(at(lengths, usize::from(buffer) * size_of::<u16>()));
        describe_sent(&send, buffer, length);
    }
    let offered = load::<u16>(at(NET_REQUESTS.first_page().address(), SEND_OFFERED));
    wait_for_memory();
    store(send.available + INDEX_OFFSET as u64, offered);
    CARD.look_at_queue(RECEIVE_QUEUE) && CARD.look_at_queue(SEND_QUEUE)
}

pub fn take_interrupt(slot: usize) -> bool {
    CARD.take_interrupt(slot)
}

pub fn listen_again() {
    CARD.listen_again();
}
