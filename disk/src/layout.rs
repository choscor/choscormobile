pub const SLOTS: u16 = 8;
pub const DESCRIPTORS_PER_SLOT: u16 = 8;
pub const QUEUE_ENTRIES: u16 = SLOTS * DESCRIPTORS_PER_SLOT;
pub const READ_CHAIN: u16 = 0;
pub const WRITE_CHAIN: u16 = 3;
pub const FLUSH_CHAIN: u16 = 6;

pub const BLOCK_BYTES: usize = 4096;
pub const SECTOR_BYTES: u64 = 512;
pub const SECTORS_PER_BLOCK: u64 = BLOCK_BYTES as u64 / SECTOR_BYTES;

pub const AVAILABLE_INDEX_OFFSET: usize = 2;
pub const AVAILABLE_RING_OFFSET: usize = 4;
pub const HEADERS_OFFSET: usize = 2048;
pub const HEADER_BYTES: usize = 16;

pub const USED_INDEX_OFFSET: usize = 2;
pub const OUTCOMES_OFFSET: usize = 2048;
pub const BLOCKS_OFFSET: usize = 3072;

const USED_RING_BYTES: usize = 6 + 8 * QUEUE_ENTRIES as usize;
const AVAILABLE_RING_BYTES: usize = 6 + 2 * QUEUE_ENTRIES as usize;

const _: () = {
    assert!(QUEUE_ENTRIES.is_power_of_two());
    assert!(USED_RING_BYTES <= OUTCOMES_OFFSET);
    assert!(OUTCOMES_OFFSET + SLOTS as usize <= BLOCKS_OFFSET);
    assert!(AVAILABLE_RING_BYTES <= HEADERS_OFFSET);
};
