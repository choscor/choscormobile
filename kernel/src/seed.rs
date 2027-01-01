use crate::board::{DEVICE_TREE, MOST_DEVICE_TREE_BYTES};
use crate::memory::kernel_address;
use choscormobile_kcore::device_tree::{HEADER_BYTES, find_property, total_size};
use choscormobile_kcore::random::{Generator, SEED_BYTES};
use core::slice;

pub fn take() -> Generator {
    let start = kernel_address(DEVICE_TREE);
    let header = unsafe { slice::from_raw_parts(start, HEADER_BYTES) };
    let Some(length) = total_size(header).filter(|length| *length <= MOST_DEVICE_TREE_BYTES) else {
        return Generator::WITHOUT_SEED;
    };
    let tree = unsafe { slice::from_raw_parts_mut(start, length) };
    let Some(place) = find_property(tree, b"chosen", b"rng-seed") else {
        return Generator::WITHOUT_SEED;
    };
    let stored = &mut tree[place];
    let generator = match stored.first_chunk::<SEED_BYTES>() {
        Some(seed) => Generator::from_seed(seed),
        None => Generator::WITHOUT_SEED,
    };
    stored.fill(0);
    generator
}
