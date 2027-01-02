#![no_std]

pub mod chip;
pub mod counter;
pub mod flash;
pub mod layout;
pub mod marks;
pub mod order;
#[cfg(kani)]
mod proofs;
pub mod running;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    First,
    Second,
}

impl Slot {
    pub const EVERY: [Self; 2] = [Self::First, Self::Second];

    #[must_use]
    pub const fn number(self) -> usize {
        match self {
            Self::First => 0,
            Self::Second => 1,
        }
    }

    #[must_use]
    pub const fn from_number(number: u64) -> Option<Self> {
        match number {
            0 => Some(Self::First),
            1 => Some(Self::Second),
            _ => None,
        }
    }

    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}
