pub const EVENTS: u16 = 64;
pub const EVENT_BYTES: usize = 8;
pub const EVENTS_OFFSET: usize = 2048;
pub const AVAILABLE_INDEX_OFFSET: usize = 2;
pub const AVAILABLE_RING_OFFSET: usize = 4;
pub const USED_INDEX_OFFSET: usize = 2;
pub const USED_RING_OFFSET: usize = 4;
pub const USED_ENTRY_BYTES: usize = 8;

const _: () = assert!(USED_RING_OFFSET + EVENTS as usize * USED_ENTRY_BYTES + 2 <= EVENTS_OFFSET);
