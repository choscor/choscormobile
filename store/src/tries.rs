use crate::disk::{BLOCK_BYTES, Disk};
use crate::error::StoreError;
use crate::root::SLOTS;
use crate::seal::{CHECKSUM_BYTES, checksum};
use alloc::boxed::Box;

pub const PLACES: u32 = 2;
pub const FIRST_FREE_BLOCK: u32 = SLOTS + PLACES;

const MAGIC: [u8; 8] = *b"CHMOPEN1";
const CHECKED_BYTES: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tries {
    change: u64,
    pub wrong: u64,
    pub open_word: u64,
}

impl Tries {
    pub fn load(disk: &mut impl Disk) -> Result<Self, StoreError> {
        let mut block = Box::new([0; BLOCK_BYTES]);
        let mut newest = Self::default();
        for place in 0..PLACES {
            disk.read(SLOTS + place, &mut block)?;
            if let Some(found) = Self::decode(&block[..])
                && found.change > newest.change
            {
                newest = found;
            }
        }
        Ok(newest)
    }

    pub fn count(self, disk: &mut impl Disk, wrong: u64) -> Result<Self, StoreError> {
        Self { wrong, ..self }.save(disk)
    }

    pub fn keep(self, disk: &mut impl Disk, open_word: u64) -> Result<Self, StoreError> {
        Self { open_word, ..self }.save(disk)
    }

    fn save(self, disk: &mut impl Disk) -> Result<Self, StoreError> {
        let next = Self {
            change: self.change.wrapping_add(1),
            ..self
        };
        let mut block = Box::new([0; BLOCK_BYTES]);
        block[..8].copy_from_slice(&MAGIC);
        block[8..16].copy_from_slice(&next.change.to_le_bytes());
        block[16..24].copy_from_slice(&next.wrong.to_le_bytes());
        block[24..CHECKED_BYTES].copy_from_slice(&next.open_word.to_le_bytes());
        let sum = checksum(&block[..CHECKED_BYTES]);
        block[CHECKED_BYTES..CHECKED_BYTES + CHECKSUM_BYTES].copy_from_slice(&sum);
        let place = u32::from(next.change % 2 == 1);
        disk.write(SLOTS + place, &block)?;
        disk.flush()?;
        Ok(next)
    }

    fn decode(block: &[u8]) -> Option<Self> {
        let (checked, rest) = block.split_at_checked(CHECKED_BYTES)?;
        let sum = rest.get(..CHECKSUM_BYTES)?;
        let (magic, numbers) = checked.split_first_chunk::<8>()?;
        let (change, numbers) = numbers.split_first_chunk::<8>()?;
        let (wrong, open_word) = numbers.split_first_chunk::<8>()?;
        let found = Self {
            change: u64::from_le_bytes(*change),
            wrong: u64::from_le_bytes(*wrong),
            open_word: u64::from_le_bytes(*open_word.first_chunk()?),
        };
        (*magic == MAGIC && checksum(checked) == sum).then_some(found)
    }
}
