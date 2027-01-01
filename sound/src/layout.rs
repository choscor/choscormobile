pub const CONTROL_ENTRIES: u16 = 4;
pub const LONG_CHAIN: u16 = 0;
pub const SHORT_CHAIN: u16 = 2;
pub const LONG_BYTES: usize = 24;
pub const SHORT_BYTES: usize = 8;
pub const RESPONSE_BYTES: usize = 4;

pub const BUFFERS: u16 = 4;
pub const DESCRIPTORS_PER_BUFFER: u16 = 4;
pub const PLAY_ENTRIES: u16 = BUFFERS * DESCRIPTORS_PER_BUFFER;
pub const SAMPLES_PER_BUFFER: usize = 4096;
pub const BUFFER_BYTES: usize = SAMPLES_PER_BUFFER * size_of::<i16>();
pub const SAMPLE_PAGES: usize = BUFFERS as usize * BUFFER_BYTES / PAGE_BYTES;
pub const STREAM_BYTES: usize = 4;
pub const OUTCOME_BYTES: usize = 8;

pub const INDEX_OFFSET: usize = 2;
pub const RING_OFFSET: usize = 4;
pub const CONTROL_AVAILABLE: usize = 0;
pub const PLAY_AVAILABLE: usize = 256;
pub const MESSAGE: usize = 512;
pub const STREAM: usize = 1024;

pub const CONTROL_USED: usize = 0;
pub const PLAY_USED: usize = 512;
pub const RESPONSE: usize = 1024;
pub const OUTCOMES: usize = 1088;
pub const STREAMS: usize = 2048;
pub const PLAY_DESCRIPTORS: usize = 2048;

const PAGE_BYTES: usize = 4096;
const DESCRIPTOR_BYTES: usize = 16;

const fn available_bytes(entries: u16) -> usize {
    6 + 2 * entries as usize
}

const fn used_bytes(entries: u16) -> usize {
    6 + 8 * entries as usize
}

const _: () = {
    assert!(CONTROL_ENTRIES.is_power_of_two() && PLAY_ENTRIES.is_power_of_two());
    assert!(CONTROL_AVAILABLE + available_bytes(CONTROL_ENTRIES) <= PLAY_AVAILABLE);
    assert!(PLAY_AVAILABLE + available_bytes(PLAY_ENTRIES) <= MESSAGE);
    assert!(MESSAGE + LONG_BYTES <= STREAM);
    assert!(STREAM + STREAM_BYTES <= PAGE_BYTES);
    assert!(CONTROL_USED + used_bytes(CONTROL_ENTRIES) <= PLAY_USED);
    assert!(PLAY_USED + used_bytes(PLAY_ENTRIES) <= RESPONSE);
    assert!(RESPONSE + RESPONSE_BYTES <= OUTCOMES);
    assert!(OUTCOMES + BUFFERS as usize * OUTCOME_BYTES <= STREAMS);
    assert!(CONTROL_ENTRIES as usize * DESCRIPTOR_BYTES <= PLAY_DESCRIPTORS);
    assert!(PLAY_DESCRIPTORS + PLAY_ENTRIES as usize * DESCRIPTOR_BYTES <= PAGE_BYTES);
    assert!(SAMPLE_PAGES * PAGE_BYTES == BUFFERS as usize * BUFFER_BYTES);
};
