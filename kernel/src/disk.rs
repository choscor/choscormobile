use crate::manifest::{DISK_DATA, DISK_DESCRIPTORS, DISK_REQUESTS, DISK_RESULTS};
use crate::memory::clear_page;
use crate::virtio::{Device, Direction, Kind, Queue, store};
use choscormobile_disk::layout::{
    BLOCK_BYTES, BLOCKS_OFFSET, DESCRIPTORS_PER_SLOT, FLUSH_CHAIN, HEADER_BYTES, HEADERS_OFFSET,
    OUTCOMES_OFFSET, QUEUE_ENTRIES, READ_CHAIN, SECTORS_PER_BLOCK, SLOTS, WRITE_CHAIN,
};

const CAN_FLUSH: u32 = 1 << 9;
const ONLY_QUEUE: u32 = 0;
const OUTCOME_BYTES: usize = 1;

static DISK: Device = Device::absent();

pub fn restart() {
    DISK.stop();
    for region in [DISK_REQUESTS, DISK_RESULTS, DISK_DESCRIPTORS] {
        region.pages().for_each(clear_page);
    }
    let queue = Queue {
        entries: QUEUE_ENTRIES,
        descriptors: DISK_DESCRIPTORS.first_page().address(),
        available: DISK_REQUESTS.first_page().address(),
        used: DISK_RESULTS.first_page().address(),
    };
    for (slot, data) in (0..SLOTS).zip(DISK_DATA.pages()) {
        describe_slot(&queue, slot, data.address());
    }
    DISK.start(Kind::Disk, CAN_FLUSH, &[(ONLY_QUEUE, &queue)]);
    let blocks = DISK.first_setting() / SECTORS_PER_BLOCK;
    store(queue.used + BLOCKS_OFFSET as u64, blocks);
}

fn describe_slot(queue: &Queue, slot: u16, data: u64) {
    let header = queue.available + (HEADERS_OFFSET + usize::from(slot) * HEADER_BYTES) as u64;
    let outcome = queue.used + (OUTCOMES_OFFSET + usize::from(slot) * OUTCOME_BYTES) as u64;
    let first = slot * DESCRIPTORS_PER_SLOT;
    let ask = |number: u16| {
        let next = Some(number + 1);
        queue.describe(number, header, HEADER_BYTES, Direction::DeviceReads, next);
    };
    let conclude = |number: u16| {
        queue.describe(
            number,
            outcome,
            OUTCOME_BYTES,
            Direction::DeviceWrites,
            None,
        );
    };
    for (chain, direction) in [
        (READ_CHAIN, Direction::DeviceWrites),
        (WRITE_CHAIN, Direction::DeviceReads),
    ] {
        let number = first + chain;
        ask(number);
        queue.describe(number + 1, data, BLOCK_BYTES, direction, Some(number + 2));
        conclude(number + 2);
    }
    ask(first + FLUSH_CHAIN);
    conclude(first + FLUSH_CHAIN + 1);
}

pub fn stop() {
    DISK.stop();
}

pub fn look_at_requests() -> bool {
    DISK.look_at_queue(ONLY_QUEUE)
}

pub fn take_interrupt(slot: usize) -> bool {
    DISK.take_interrupt(slot)
}

pub fn listen_again() {
    DISK.listen_again();
}
