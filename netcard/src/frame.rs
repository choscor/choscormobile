use crate::layout::{BUFFER_BYTES, HEADER_BYTES};

pub const SHORTEST: u16 = 14;
pub const LONGEST: u16 = 1514;
const _: () = assert!(LONGEST as usize <= BUFFER_BYTES);

#[must_use]
pub fn length_to_send(asked: u64) -> Option<u16> {
    u16::try_from(asked)
        .ok()
        .filter(|length| (SHORTEST..=LONGEST).contains(length))
}

#[must_use]
pub fn length_received(written_by_card: u32) -> Option<u16> {
    let header = u32::try_from(HEADER_BYTES).ok()?;
    length_to_send(u64::from(written_by_card.checked_sub(header)?))
}
