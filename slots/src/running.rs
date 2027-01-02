use crate::Slot;

const AGE_BITS: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Running {
    pub slot: Slot,
    pub age: u16,
    pub version: u32,
}

impl Running {
    #[must_use]
    pub const fn to_word(self) -> u64 {
        (self.slot.number() as u64) << (u32::BITS + AGE_BITS)
            | (self.age as u64) << u32::BITS
            | self.version as u64
    }

    #[must_use]
    pub const fn from_word(word: u64) -> Option<Self> {
        let Some(slot) = Slot::from_number(word >> (u32::BITS + AGE_BITS)) else {
            return None;
        };
        let [b0, b1, b2, b3, b4, b5, ..] = word.to_le_bytes();
        Some(Self {
            slot,
            age: u16::from_le_bytes([b4, b5]),
            version: u32::from_le_bytes([b0, b1, b2, b3]),
        })
    }
}
