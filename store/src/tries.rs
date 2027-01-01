use crate::disk::{BLOCK_BYTES, Disk};
use crate::error::StoreError;
use crate::root::SLOTS;
use crate::seal::{CHECKSUM_BYTES, checksum};
use alloc::boxed::Box;
use choscormobile_store_api::OPEN_WORDS;

pub const PLACES: u32 = 2;
pub const FIRST_FREE_BLOCK: u32 = SLOTS + PLACES;

const MAGIC: [u8; 8] = *b"CHMOPEN2";
const WORDS: usize = 24;
const CHECKED_BYTES: usize = WORDS + OPEN_WORDS * 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tries {
    change: u64,
    pub wrong: u64,
    pub open_words: [u64; OPEN_WORDS],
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

    pub fn keep(
        mut self,
        disk: &mut impl Disk,
        place: usize,
        word: u64,
    ) -> Result<Self, StoreError> {
        if let Some(kept) = self.open_words.get_mut(place) {
            *kept = word;
        }
        self.save(disk)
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
        let (places, _) = block[WORDS..CHECKED_BYTES].as_chunks_mut::<8>();
        for (place, word) in places.iter_mut().zip(next.open_words) {
            *place = word.to_le_bytes();
        }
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
        let (wrong, words) = numbers.split_first_chunk::<8>()?;
        let mut open_words = [0; OPEN_WORDS];
        for (word, place) in open_words.iter_mut().zip(words.as_chunks::<8>().0) {
            *word = u64::from_le_bytes(*place);
        }
        let found = Self {
            change: u64::from_le_bytes(*change),
            wrong: u64::from_le_bytes(*wrong),
            open_words,
        };
        (*magic == MAGIC && checksum(checked) == sum).then_some(found)
    }
}
