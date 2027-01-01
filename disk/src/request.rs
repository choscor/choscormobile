use crate::layout::{
    DESCRIPTORS_PER_SLOT, FLUSH_CHAIN, READ_CHAIN, SECTORS_PER_BLOCK, SLOTS, WRITE_CHAIN,
};

pub const DESCRIBE: u64 = 0;
pub const READ: u64 = 1;
pub const WRITE: u64 = 2;
pub const FLUSH: u64 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Read,
    Write,
    Flush,
}

impl Operation {
    pub const fn device_number(self) -> u32 {
        match self {
            Self::Read => 0,
            Self::Write => 1,
            Self::Flush => 4,
        }
    }

    const fn chain(self) -> u16 {
        match self {
            Self::Read => READ_CHAIN,
            Self::Write => WRITE_CHAIN,
            Self::Flush => FLUSH_CHAIN,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transfer {
    operation: Operation,
    first_block: u64,
    count: u16,
}

impl Transfer {
    pub fn parse(words: [u64; 4], blocks_on_disk: u64) -> Option<Self> {
        let [operation, first_block, count, _] = words;
        let operation = match operation {
            READ => Operation::Read,
            WRITE => Operation::Write,
            FLUSH if blocks_on_disk > 0 => {
                return Some(Self {
                    operation: Operation::Flush,
                    first_block: 0,
                    count: 1,
                });
            }
            _ => return None,
        };
        let count = u16::try_from(count)
            .ok()
            .filter(|count| (1..=SLOTS).contains(count))?;
        let end = first_block.checked_add(u64::from(count))?;
        (end <= blocks_on_disk).then_some(Self {
            operation,
            first_block,
            count,
        })
    }

    pub const fn operation(&self) -> Operation {
        self.operation
    }

    pub const fn slots(&self) -> core::ops::Range<u16> {
        0..self.count
    }

    pub fn first_sector_of(&self, slot: u16) -> u64 {
        match self.operation {
            Operation::Flush => 0,
            Operation::Read | Operation::Write => {
                (self.first_block + u64::from(slot)) * SECTORS_PER_BLOCK
            }
        }
    }

    pub const fn first_descriptor_of(&self, slot: u16) -> u16 {
        slot * DESCRIPTORS_PER_SLOT + self.operation.chain()
    }
}
