use choscormobile_disk::layout::SLOTS;
use choscormobile_disk::request::{DESCRIBE, FLUSH, Operation, READ, Transfer, WRITE};

const BLOCKS: u64 = 100;

fn parse(operation: u64, first_block: u64, count: u64) -> Option<Transfer> {
    Transfer::parse([operation, first_block, count, 0], BLOCKS)
}

#[test]
fn a_transfer_up_to_the_last_block_is_accepted() {
    let transfer = parse(READ, BLOCKS - 8, 8).unwrap();
    assert_eq!(transfer.operation(), Operation::Read);
    assert_eq!(transfer.slots(), 0..8);
    assert_eq!(transfer.first_sector_of(7), (BLOCKS - 1) * 8);
}

#[test]
fn a_transfer_past_the_end_is_refused() {
    for operation in [READ, WRITE] {
        assert_eq!(parse(operation, BLOCKS, 1), None);
        assert_eq!(parse(operation, BLOCKS - 7, 8), None);
        assert_eq!(parse(operation, u64::MAX, 1), None);
        assert_eq!(parse(operation, 0, 0), None);
        assert_eq!(parse(operation, 0, u64::from(SLOTS) + 1), None);
        assert_eq!(parse(operation, 0, u64::MAX), None);
    }
}

#[test]
fn nothing_is_accepted_without_a_disk() {
    for operation in [DESCRIBE, READ, WRITE, FLUSH, u64::MAX] {
        assert_eq!(Transfer::parse([operation, 0, 1, 0], 0), None);
    }
}

#[test]
fn every_slot_and_operation_has_its_own_descriptors() {
    let mut firsts: Vec<_> = [READ, WRITE, FLUSH]
        .into_iter()
        .flat_map(|operation| {
            let transfer = parse(operation, 0, u64::from(SLOTS)).unwrap();
            transfer
                .slots()
                .map(move |slot| transfer.first_descriptor_of(slot))
        })
        .collect();
    let all = firsts.len();
    firsts.sort_unstable();
    firsts.dedup();
    assert_eq!(firsts.len(), all);
}
