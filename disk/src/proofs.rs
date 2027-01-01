use crate::layout::{QUEUE_ENTRIES, SECTORS_PER_BLOCK};
use crate::request::{Operation, Transfer};

const MOST_BLOCKS: u64 = u64::MAX / SECTORS_PER_BLOCK;

#[kani::proof]
fn every_accepted_request_stays_on_the_disk() {
    let blocks: u64 = kani::any();
    kani::assume(blocks <= MOST_BLOCKS);
    let Some(transfer) = Transfer::parse(kani::any(), blocks) else {
        return;
    };
    let slot: u16 = kani::any();
    kani::assume(transfer.slots().contains(&slot));
    let sector = transfer.first_sector_of(slot);
    assert!(sector + SECTORS_PER_BLOCK <= blocks * SECTORS_PER_BLOCK);
    assert!(transfer.first_descriptor_of(slot) < QUEUE_ENTRIES);
    kani::cover!(transfer.operation() == Operation::Read);
    kani::cover!(transfer.operation() == Operation::Write);
    kani::cover!(transfer.operation() == Operation::Flush);
}
