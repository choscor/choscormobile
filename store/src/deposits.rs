use crate::disk::{BLOCK_BYTES, Block, Disk, DiskError, Randomness};
use crate::error::StoreError;
use crate::seal::{KEY_BYTES, Key, NONCE_BYTES, TAG_BYTES};
use crate::store::{MOST_BLOCKS, Store};
use alloc::boxed::Box;
use alloc::vec::Vec;
use choscormobile_store_api::MOST_DEPOSITED_BYTES;
use zeroize::{Zeroize as _, Zeroizing};

pub const MOST_DEPOSITS: u32 = 256;
pub const RESERVED_APP: u32 = u32::MAX;

const KEY_FILE: &[u8] = b"key of deposits";
const LENGTH_BYTES: usize = 2;
const CONTENTS: usize = TAG_BYTES + LENGTH_BYTES;
const NONCE: [u8; NONCE_BYTES] = [0; NONCE_BYTES];

const _: () = assert!(CONTENTS + MOST_DEPOSITED_BYTES <= BLOCK_BYTES);

#[derive(Clone)]
pub struct Front<D> {
    disk: D,
    blocks: u32,
}

pub struct Deposits {
    oldest_key: Option<Key>,
    next_key: Option<Key>,
    count: u32,
}

impl<D: Disk> Front<D> {
    pub fn whole(disk: D) -> Self {
        Self {
            blocks: disk.blocks(),
            disk,
        }
    }

    pub fn without_deposits(disk: D) -> Self {
        Self {
            blocks: first_block(&disk),
            disk,
        }
    }
}

impl<D: Disk> Disk for Front<D> {
    fn blocks(&self) -> u32 {
        self.blocks
    }

    fn read(&mut self, block: u32, into: &mut Block) -> Result<(), DiskError> {
        self.disk.read(block, into)
    }

    fn write(&mut self, block: u32, from: &Block) -> Result<(), DiskError> {
        self.disk.write(block, from)
    }

    fn flush(&mut self) -> Result<(), DiskError> {
        self.disk.flush()
    }
}

fn first_block(disk: &impl Disk) -> u32 {
    disk.blocks().min(MOST_BLOCKS).saturating_sub(MOST_DEPOSITS)
}

impl Deposits {
    pub const CLOSED: Self = Self {
        oldest_key: None,
        next_key: None,
        count: 0,
    };

    pub fn open<D: Disk>(
        store: &mut Store<Front<D>, impl Randomness>,
        disk: &mut D,
        random: &mut impl Randomness,
    ) -> Self {
        if store.blocks() > first_block(disk) {
            return Self::CLOSED;
        }
        let oldest = match stored_key(store) {
            Err(StoreError::NotFound | StoreError::Damaged) => replace_key(store, random),
            found => found,
        };
        oldest
            .and_then(|oldest| Self::find(disk, oldest))
            .unwrap_or(Self::CLOSED)
    }

    fn find(disk: &mut impl Disk, oldest: Key) -> Result<Self, StoreError> {
        let mut next = oldest.clone();
        let mut count = 0;
        while count < MOST_DEPOSITS {
            match read_sealed(disk, count, &next) {
                Ok(_) => {
                    next = next.following();
                    count += 1;
                }
                Err(StoreError::Damaged) => break,
                Err(problem) => return Err(problem),
            }
        }
        Ok(Self {
            oldest_key: Some(oldest),
            next_key: Some(next),
            count,
        })
    }

    pub fn lock(&mut self) {
        self.oldest_key = None;
    }

    pub fn add(&mut self, disk: &mut impl Disk, contents: &[u8]) -> Result<(), StoreError> {
        if contents.len() > MOST_DEPOSITED_BYTES {
            return Err(StoreError::AppFull);
        }
        if self.count == MOST_DEPOSITS {
            return Err(StoreError::DiskFull);
        }
        let key = self.next_key.take().ok_or(StoreError::MustReopen)?;
        let mut block = Box::new([0; BLOCK_BYTES]);
        let length = contents.len().to_le_bytes();
        block[TAG_BYTES..CONTENTS].copy_from_slice(&length[..LENGTH_BYTES]);
        block[CONTENTS..CONTENTS + contents.len()].copy_from_slice(contents);
        let (tag, secret) = block.split_at_mut(TAG_BYTES);
        tag.copy_from_slice(&key.seal(NONCE, &self.count.to_le_bytes(), secret));
        disk.write(first_block(disk) + self.count, &block)?;
        disk.flush()?;
        self.next_key = Some(key.following());
        self.count += 1;
        Ok(())
    }

    pub fn read(&self, disk: &mut impl Disk, index: u32) -> Result<Zeroizing<Vec<u8>>, StoreError> {
        let oldest = self.oldest_key.as_ref().ok_or(StoreError::NotFound)?;
        if index >= self.count {
            return Err(StoreError::NotFound);
        }
        let key = (0..index).fold(oldest.clone(), |key, _| key.following());
        read_sealed(disk, index, &key)
    }

    pub fn clear<D: Disk>(
        &mut self,
        store: &mut Store<Front<D>, impl Randomness>,
        random: &mut impl Randomness,
    ) -> Result<(), StoreError> {
        if self.oldest_key.is_none() || self.count == 0 {
            return Ok(());
        }
        self.next_key = None;
        let key = replace_key(store, random)?;
        *self = Self {
            oldest_key: Some(key.clone()),
            next_key: Some(key),
            count: 0,
        };
        Ok(())
    }
}

fn read_sealed(
    disk: &mut impl Disk,
    index: u32,
    key: &Key,
) -> Result<Zeroizing<Vec<u8>>, StoreError> {
    let mut block = Box::new(Zeroizing::new([0; BLOCK_BYTES]));
    disk.read(first_block(disk) + index, &mut block)?;
    let (tag, secret) = block
        .split_first_chunk_mut::<TAG_BYTES>()
        .ok_or(StoreError::Damaged)?;
    key.open(NONCE, &index.to_le_bytes(), secret, *tag)?;
    let (length, contents) = secret
        .split_first_chunk::<LENGTH_BYTES>()
        .ok_or(StoreError::Damaged)?;
    contents
        .get(..usize::from(u16::from_le_bytes(*length)))
        .map(|contents| Zeroizing::new(contents.to_vec()))
        .ok_or(StoreError::Damaged)
}

fn stored_key<D: Disk>(store: &mut Store<Front<D>, impl Randomness>) -> Result<Key, StoreError> {
    let mut bytes = [0; KEY_BYTES];
    let read = store.read(RESERVED_APP, KEY_FILE, 0, &mut bytes)?;
    let key = Key::new(bytes);
    bytes.zeroize();
    if read == KEY_BYTES {
        Ok(key)
    } else {
        Err(StoreError::Damaged)
    }
}

fn replace_key<D: Disk>(
    store: &mut Store<Front<D>, impl Randomness>,
    random: &mut impl Randomness,
) -> Result<Key, StoreError> {
    let key = Key::new(random.bytes());
    store.write(RESERVED_APP, KEY_FILE, key.bytes())?;
    Ok(key)
}
