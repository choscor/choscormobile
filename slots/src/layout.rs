use crate::Slot;

pub const ERASED_TOGETHER: usize = 256 << 10;
pub const BYTES_OF_SLOT: usize = 16 << 20;
pub const COUNTER: usize = 0;

#[must_use]
pub const fn marks_of(slot: Slot) -> usize {
    (1 + slot.number()) * ERASED_TOGETHER
}

#[must_use]
pub const fn system_in(slot: Slot) -> usize {
    (1 + slot.number()) * BYTES_OF_SLOT
}
