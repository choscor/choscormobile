pub const BUFFERS: u16 = 8;
pub const DESCRIPTORS_PER_BUFFER: u16 = 2;
pub const QUEUE_ENTRIES: u16 = BUFFERS * DESCRIPTORS_PER_BUFFER;

pub const BUFFER_BYTES: usize = 2048;
pub const BUFFER_PAGES: usize = BUFFERS as usize * BUFFER_BYTES / PAGE_BYTES;
pub const HEADER_BYTES: usize = 12;

pub const INDEX_OFFSET: usize = 2;
pub const RING_OFFSET: usize = 4;
pub const USED_ENTRY_BYTES: usize = 8;

pub const RECEIVE_AVAILABLE: usize = 0;
pub const SEND_AVAILABLE: usize = 1024;
pub const SEND_LENGTHS: usize = 2048;
pub const SEND_OFFERED: usize = SEND_LENGTHS + 2 * BUFFERS as usize;

pub const RECEIVE_USED: usize = 0;
pub const SEND_USED: usize = 1024;
pub const RECEIVED_HEADERS: usize = 2048;
pub const OWN_ADDRESS: usize = 3072;

pub const SEND_DESCRIPTORS: usize = 1024;
pub const EMPTY_HEADER: usize = 2048;

const PAGE_BYTES: usize = 4096;
const DESCRIPTOR_BYTES: usize = 16;
const ENTRIES: usize = QUEUE_ENTRIES as usize;

const _: () = {
    assert!(QUEUE_ENTRIES.is_power_of_two());
    assert!(6 + 2 * ENTRIES <= SEND_AVAILABLE - RECEIVE_AVAILABLE);
    assert!(6 + 2 * ENTRIES <= SEND_LENGTHS - SEND_AVAILABLE);
    assert!(6 + USED_ENTRY_BYTES * ENTRIES <= SEND_USED - RECEIVE_USED);
    assert!(6 + USED_ENTRY_BYTES * ENTRIES <= RECEIVED_HEADERS - SEND_USED);
    assert!(HEADER_BYTES * BUFFERS as usize <= OWN_ADDRESS - RECEIVED_HEADERS);
    assert!(DESCRIPTOR_BYTES * ENTRIES <= SEND_DESCRIPTORS);
    assert!(DESCRIPTOR_BYTES * ENTRIES <= EMPTY_HEADER - SEND_DESCRIPTORS);
};
