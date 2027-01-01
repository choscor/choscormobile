use crate::disk::{BLOCK_BYTES, Block, Disk, Randomness};
use crate::error::StoreError;
use crate::object::{ENCODED_BYTES, Object};
use crate::seal::{
    CHECKSUM_BYTES, Effort, KEY_BYTES, Key, NONCE_BYTES, SALT_BYTES, TAG_BYTES, checksum,
};
use alloc::boxed::Box;
use alloc::vec::Vec;
use zeroize::Zeroize as _;

pub const SLOTS: u32 = 32;

const MAGIC: [u8; 8] = *b"CHMSTORE";
const VERSION: u32 = 2;
const PREFIX_BYTES: usize = 12;
const LOCK_BYTES: usize = 8 + SALT_BYTES + NONCE_BYTES + KEY_BYTES + TAG_BYTES;
const OPEN_BYTES: usize = PREFIX_BYTES + LOCK_BYTES + 8 + NONCE_BYTES;
const SECRET_BYTES: usize = ENCODED_BYTES + 8;
pub const CHECKED_BYTES: usize = OPEN_BYTES + SECRET_BYTES + TAG_BYTES;
const ROOT_BYTES: usize = CHECKED_BYTES + CHECKSUM_BYTES;
const MOST_LOCKS_TRIED: usize = 4;
const LOCK_CONTEXT: &[u8] = b"choscormobile store lock 1";

const _: () = assert!(ROOT_BYTES <= 512);

#[derive(Clone, PartialEq, Eq)]
pub struct Lock([u8; LOCK_BYTES]);

impl Lock {
    pub fn new(
        master: &Key,
        passcode: &[u8],
        effort: Effort,
        random: &mut impl Randomness,
    ) -> Result<Self, StoreError> {
        let salt: [u8; SALT_BYTES] = random.bytes();
        let nonce: [u8; NONCE_BYTES] = random.bytes();
        let mut wrapped = *master.bytes();
        let tag = effort
            .key_from(passcode, &salt)
            .map(|key| key.seal(nonce, LOCK_CONTEXT, &mut wrapped));
        let Ok(tag) = tag else {
            wrapped.zeroize();
            return Err(StoreError::OutOfMemory);
        };
        let mut bytes = Fields::new();
        bytes.add(&effort.memory_kib.to_le_bytes());
        bytes.add(&effort.passes.to_le_bytes());
        bytes.add(&salt);
        bytes.add(&nonce);
        bytes.add(&wrapped);
        bytes.add(&tag);
        Ok(Self(bytes.finish()))
    }

    pub fn effort(&self) -> Effort {
        let mut fields = &self.0[..];
        Effort {
            memory_kib: u32::from_le_bytes(next(&mut fields)),
            passes: u32::from_le_bytes(next(&mut fields)),
        }
    }

    fn unlock(&self, passcode: &[u8]) -> Result<Key, StoreError> {
        let mut fields = &self.0[8..];
        let salt = next(&mut fields);
        let nonce = next(&mut fields);
        let mut master: [u8; KEY_BYTES] = next(&mut fields);
        let tag = next(&mut fields);
        self.effort()
            .key_from(passcode, &salt)?
            .open(nonce, LOCK_CONTEXT, &mut master, tag)
            .map_err(|_| StoreError::WrongPasscode)?;
        let key = Key::new(master);
        master.zeroize();
        Ok(key)
    }
}

struct Fields<const LENGTH: usize> {
    bytes: [u8; LENGTH],
    used: usize,
}

impl<const LENGTH: usize> Fields<LENGTH> {
    const fn new() -> Self {
        Self {
            bytes: [0; LENGTH],
            used: 0,
        }
    }

    fn add(&mut self, field: &[u8]) {
        self.bytes[self.used..self.used + field.len()].copy_from_slice(field);
        self.used += field.len();
    }

    fn finish(self) -> [u8; LENGTH] {
        assert!(self.used == LENGTH, "every field is present");
        self.bytes
    }
}

fn next<const LENGTH: usize>(bytes: &mut &[u8]) -> [u8; LENGTH] {
    let (field, rest) = bytes
        .split_first_chunk()
        .expect("the record has a fixed size that holds every field");
    *bytes = rest;
    *field
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Root {
    pub generation: u64,
    pub table: Object,
    pub cursor: u32,
    pub blocks: u32,
}

impl Root {
    pub fn slot(&self) -> u32 {
        u32::try_from(self.generation % u64::from(SLOTS)).expect("there are few slots")
    }

    pub fn write(
        &self,
        disk: &mut impl Disk,
        lock: &Lock,
        master: &Key,
        random: &mut impl Randomness,
    ) -> Result<(), StoreError> {
        let nonce: [u8; NONCE_BYTES] = random.bytes();
        let mut open = Fields::<OPEN_BYTES>::new();
        open.add(&MAGIC);
        open.add(&VERSION.to_le_bytes());
        open.add(&lock.0);
        open.add(&self.generation.to_le_bytes());
        open.add(&nonce);
        let open = open.finish();
        let mut secret = Fields::<SECRET_BYTES>::new();
        secret.add(&self.table.encode());
        secret.add(&self.cursor.to_le_bytes());
        secret.add(&self.blocks.to_le_bytes());
        let mut secret = secret.finish();
        let tag = master.seal(nonce, &open, &mut secret);
        let mut record = Box::new([0; BLOCK_BYTES]);
        record[..OPEN_BYTES].copy_from_slice(&open);
        record[OPEN_BYTES..OPEN_BYTES + SECRET_BYTES].copy_from_slice(&secret);
        record[OPEN_BYTES + SECRET_BYTES..CHECKED_BYTES].copy_from_slice(&tag);
        let sum = checksum(&record[..CHECKED_BYTES]);
        record[CHECKED_BYTES..ROOT_BYTES].copy_from_slice(&sum);
        disk.write(self.slot(), &record)?;
        Ok(())
    }
}

pub struct Candidate {
    pub slot: u32,
    pub generation: u64,
    pub lock: Lock,
    record: [u8; CHECKED_BYTES],
}

pub enum Found {
    Nothing,
    Newer,
    Candidate(Box<Candidate>),
}

pub fn recognise(slot: u32, block: &Block) -> Found {
    let record: [u8; CHECKED_BYTES] = next(&mut &block[..]);
    if record[..MAGIC.len()] != MAGIC || checksum(&record) != block[CHECKED_BYTES..ROOT_BYTES] {
        return Found::Nothing;
    }
    parse(slot, record)
}

pub fn parse(slot: u32, record: [u8; CHECKED_BYTES]) -> Found {
    let mut fields = &record[MAGIC.len()..];
    let version = u32::from_le_bytes(next(&mut fields));
    if version > VERSION {
        return Found::Newer;
    }
    let lock = Lock(next(&mut fields));
    let generation = u64::from_le_bytes(next(&mut fields));
    let is_in_place = generation % u64::from(SLOTS) == u64::from(slot);
    if version != VERSION || !lock.effort().is_allowed() || !is_in_place || generation == u64::MAX {
        return Found::Nothing;
    }
    Found::Candidate(Box::new(Candidate {
        slot,
        generation,
        lock,
        record,
    }))
}

impl Candidate {
    fn open(&self, master: &Key) -> Result<Root, StoreError> {
        let (open, sealed) = self.record.split_at(OPEN_BYTES);
        let nonce = next(&mut &open[OPEN_BYTES - NONCE_BYTES..]);
        let mut fields = sealed;
        let mut secret: [u8; SECRET_BYTES] = next(&mut fields);
        master.open(nonce, open, &mut secret, next(&mut fields))?;
        let (table, rest) = secret.split_at(ENCODED_BYTES);
        let mut rest = rest;
        Ok(Root {
            generation: self.generation,
            table: Object::decode(table).ok_or(StoreError::Damaged)?,
            cursor: u32::from_le_bytes(next(&mut rest)),
            blocks: u32::from_le_bytes(next(&mut rest)),
        })
    }
}

pub fn candidates(disk: &mut impl Disk) -> Result<Vec<Box<Candidate>>, StoreError> {
    let mut found = Vec::new();
    let mut block = Box::new([0; BLOCK_BYTES]);
    for slot in 0..SLOTS {
        disk.read(slot, &mut block)?;
        match recognise(slot, &block) {
            Found::Nothing => {}
            Found::Newer => return Err(StoreError::NewerFormat),
            Found::Candidate(candidate) => found.push(candidate),
        }
    }
    found.sort_by_key(|candidate| core::cmp::Reverse(candidate.generation));
    Ok(found)
}

pub struct Unlocked {
    pub root: Root,
    pub lock: Lock,
    pub master: Key,
}

pub fn unlock_newest(
    candidates: &[Box<Candidate>],
    passcode: &[u8],
) -> Result<Unlocked, StoreError> {
    if candidates.is_empty() {
        return Err(StoreError::NoStore);
    }
    let mut tried: Vec<(&Lock, Option<Key>)> = Vec::new();
    for candidate in candidates {
        let known = tried.iter().position(|(lock, _)| **lock == candidate.lock);
        let position = match known {
            Some(position) => position,
            None if tried.len() == MOST_LOCKS_TRIED => continue,
            None => {
                let key = match candidate.lock.unlock(passcode) {
                    Ok(key) => Some(key),
                    Err(StoreError::WrongPasscode) => None,
                    Err(problem) => return Err(problem),
                };
                tried.push((&candidate.lock, key));
                tried.len() - 1
            }
        };
        let Some(master) = &tried[position].1 else {
            continue;
        };
        if let Ok(root) = candidate.open(master) {
            return Ok(Unlocked {
                root,
                lock: candidate.lock.clone(),
                master: master.clone(),
            });
        }
    }
    let was_unlocked = tried.iter().any(|(_, key)| key.is_some());
    Err(if was_unlocked {
        StoreError::Damaged
    } else {
        StoreError::WrongPasscode
    })
}
