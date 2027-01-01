#![no_std]
#![no_main]

use choscormobile_disk::layout::{
    AVAILABLE_INDEX_OFFSET, AVAILABLE_RING_OFFSET, BLOCKS_OFFSET, HEADER_BYTES, HEADERS_OFFSET,
    OUTCOMES_OFFSET, QUEUE_ENTRIES, USED_INDEX_OFFSET,
};
use choscormobile_disk::request::{DESCRIBE, Transfer};
use choscormobile_kcore::system::{Message, Status};
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::kernel::{
    Slot, exit, receive, reply_and_receive, start_device, wait_for_notice,
};
use choscormobile_user::layout::{DISK_REQUESTS, DISK_RESULTS};
use core::sync::atomic::{Ordering, fence};

const REQUESTS: Slot = Slot(0);
const SECONDS_BEFORE_GIVING_UP: u64 = 10;
const SUCCEEDED: u8 = 0;

choscormobile_user::program!(main);

fn main(_: u64) {
    let blocks = load::<u64>(DISK_RESULTS + BLOCKS_OFFSET);
    let mut submitted = 0_u16;
    let mut request = receive(REQUESTS);
    loop {
        if request.status != Status::Completed {
            request = receive(REQUESTS);
            continue;
        }
        let words = request.message.0;
        let answer = if words[0] == DESCRIBE {
            [1, blocks, 0, 0]
        } else {
            let succeeded = Transfer::parse(words, blocks)
                .is_some_and(|transfer| carry_out(&transfer, &mut submitted));
            [u64::from(succeeded), 0, 0, 0]
        };
        request = reply_and_receive(REQUESTS, Message(answer));
    }
}

fn carry_out(transfer: &Transfer, submitted: &mut u16) -> bool {
    for slot in transfer.slots() {
        let header = DISK_REQUESTS + HEADERS_OFFSET + usize::from(slot) * HEADER_BYTES;
        store(header, transfer.operation().device_number());
        store(header + 8, transfer.first_sector_of(slot));
        let entry = usize::from(*submitted % QUEUE_ENTRIES) * size_of::<u16>();
        store(
            DISK_REQUESTS + AVAILABLE_RING_OFFSET + entry,
            transfer.first_descriptor_of(slot),
        );
        *submitted = submitted.wrapping_add(1);
    }
    fence(Ordering::Release);
    store(DISK_REQUESTS + AVAILABLE_INDEX_OFFSET, *submitted);
    if start_device() != Status::Completed {
        exit();
    }
    wait_until_finished(*submitted);
    fence(Ordering::Acquire);
    transfer
        .slots()
        .all(|slot| load::<u8>(DISK_RESULTS + OUTCOMES_OFFSET + usize::from(slot)) == SUCCEEDED)
}

fn wait_until_finished(submitted: u16) {
    let give_up = ticks() + SECONDS_BEFORE_GIVING_UP * ticks_per_second();
    while load::<u16>(DISK_RESULTS + USED_INDEX_OFFSET) != submitted {
        if wait_for_notice(REQUESTS, give_up) != Status::Notified {
            exit();
        }
    }
}

fn load<Value: Copy>(address: usize) -> Value {
    unsafe { (address as *const Value).read_volatile() }
}

fn store<Value>(address: usize, value: Value) {
    unsafe { (address as *mut Value).write_volatile(value) };
}
