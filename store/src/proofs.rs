use crate::object::{ENCODED_BYTES, MOST_BYTES, Object, blocks_for};
use crate::root::{CHECKED_BYTES, Found, SLOTS, parse};
use crate::seal::Effort;
use crate::space::Space;

#[kani::proof]
#[kani::unwind(34)]
fn any_root_record_is_refused_or_has_safe_settings() {
    let record: [u8; CHECKED_BYTES] = kani::any();
    let slot: u32 = kani::any();
    kani::assume(slot < SLOTS);
    let found = parse(slot, record);
    if let Found::Candidate(candidate) = &found {
        assert!(candidate.lock.effort().is_allowed());
        assert!(candidate.generation < u64::MAX);
        assert!(candidate.slot == slot);
    }
    kani::cover!(matches!(found, Found::Candidate(_)));
    kani::cover!(matches!(found, Found::Nothing));
    kani::cover!(matches!(found, Found::Newer));
}

#[kani::proof]
fn any_allowed_effort_has_bounded_cost() {
    let effort = Effort {
        memory_kib: kani::any(),
        passes: kani::any(),
    };
    if effort.is_allowed() {
        assert!(effort.memory_kib <= 64 * 1024 && effort.passes <= 16);
        kani::cover!();
    }
}

#[kani::proof]
#[kani::unwind(18)]
fn any_object_record_is_refused_or_has_a_possible_size() {
    let bytes: [u8; ENCODED_BYTES] = kani::any();
    let length: usize = kani::any();
    kani::assume(length <= bytes.len());
    let object = Object::decode(&bytes[..length]);
    if let Some(object) = object {
        assert!(object.length() <= MOST_BYTES);
    }
    kani::cover!(object.is_some());
    kani::cover!(object.is_none());
}

#[kani::proof]
#[kani::unwind(5)]
fn every_length_has_a_block_count_or_is_refused() {
    let length: u64 = kani::any();
    let blocks = blocks_for(length);
    assert!(blocks.is_ok() == (length <= MOST_BYTES));
    if let Ok(blocks) = blocks {
        assert!(u64::from(blocks) * 4096 >= length);
        kani::cover!(blocks == 0);
        kani::cover!(blocks > 1000);
    }
}

#[kani::proof]
#[kani::unwind(10)]
fn a_taken_block_was_free_and_inside_the_disk() {
    const BLOCKS: u32 = 8;
    let first: u32 = kani::any();
    let kept_free: u32 = kani::any();
    let Ok(mut space) = Space::new(first, BLOCKS, kani::any()) else {
        return;
    };
    for block in 0..BLOCKS {
        if kani::any() {
            let _ = space.claim(block);
        }
    }
    let before: [bool; BLOCKS as usize] = core::array::from_fn(|block| space.is_used(block as u32));
    let free = space.free();
    match space.take(kept_free) {
        Ok(block) => {
            assert!(block >= first && block < BLOCKS);
            assert!(!before[block as usize] && space.is_used(block));
            assert!(free > kept_free && space.free() == free - 1);
            kani::cover!();
        }
        Err(_) => {
            assert!(free <= kept_free);
            kani::cover!();
        }
    }
}
