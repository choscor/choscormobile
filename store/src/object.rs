use crate::disk::{BLOCK_BYTES, Block, Disk, Randomness};
use crate::error::StoreError;
use crate::seal::{Key, NONCE_BYTES, SALT_BYTES, TAG_BYTES};
use crate::space::Space;
use alloc::boxed::Box;
use alloc::vec::Vec;

pub const MOST_BYTES: u64 = 1 << 30;
pub const ENCODED_BYTES: usize = 8 + SALT_BYTES + Reference::BYTES;

const REFERENCES: u32 = 204;
const MOST_LEVELS: u32 = 3;
const LEVELS: usize = MOST_LEVELS as usize;
const _: () = {
    assert!(REFERENCES as usize == BLOCK_BYTES / Reference::BYTES);
    assert!((REFERENCES as u64).pow(MOST_LEVELS) * BLOCK_BYTES as u64 >= MOST_BYTES);
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Table = 1,
    Listing = 2,
    File = 3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Reference {
    block: u32,
    tag: [u8; TAG_BYTES],
}

impl Reference {
    const BYTES: usize = 4 + TAG_BYTES;

    fn write(&self, into: &mut [u8]) {
        into[..4].copy_from_slice(&self.block.to_le_bytes());
        into[4..Self::BYTES].copy_from_slice(&self.tag);
    }

    fn read(from: &[u8]) -> Option<Self> {
        let (block, rest) = from.split_first_chunk()?;
        Some(Self {
            block: u32::from_le_bytes(*block),
            tag: *rest.first_chunk()?,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Object {
    length: u64,
    salt: [u8; SALT_BYTES],
    top: Reference,
}

impl Object {
    pub const fn length(&self) -> u64 {
        self.length
    }

    pub fn encode(&self) -> [u8; ENCODED_BYTES] {
        let mut bytes = [0; ENCODED_BYTES];
        bytes[..8].copy_from_slice(&self.length.to_le_bytes());
        bytes[8..8 + SALT_BYTES].copy_from_slice(&self.salt);
        self.top.write(&mut bytes[8 + SALT_BYTES..]);
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (length, rest) = bytes.split_first_chunk()?;
        let (salt, rest) = rest.split_first_chunk()?;
        let length = u64::from_le_bytes(*length);
        (length <= MOST_BYTES && rest.len() == Reference::BYTES).then_some(())?;
        Some(Self {
            length,
            salt: *salt,
            top: Reference::read(rest)?,
        })
    }

    pub fn read(
        &self,
        disk: &mut impl Disk,
        (kind, key): (Kind, &Key),
        offset: u64,
        into: &mut [u8],
    ) -> Result<usize, StoreError> {
        let wanted = self.length.saturating_sub(offset).min(into.len() as u64);
        let wanted = usize::try_from(wanted).map_err(|_| StoreError::Damaged)?;
        let mut reader = Reader::new(self, kind, key);
        let mut done = 0;
        while done < wanted {
            let position = offset + done as u64;
            let (leaf, skipped) = place_of(position)?;
            let contents = reader.leaf(disk, leaf)?;
            let length = (BLOCK_BYTES - skipped).min(wanted - done);
            into[done..done + length].copy_from_slice(&contents[skipped..skipped + length]);
            done += length;
        }
        Ok(done)
    }

    pub fn read_all(
        &self,
        disk: &mut impl Disk,
        sealed_as: (Kind, &Key),
    ) -> Result<Vec<u8>, StoreError> {
        let length = usize::try_from(self.length).map_err(|_| StoreError::Damaged)?;
        let mut contents = Vec::new();
        contents
            .try_reserve_exact(length)
            .map_err(|_| StoreError::OutOfMemory)?;
        contents.resize(length, 0);
        self.read(disk, sealed_as, 0, &mut contents)?;
        Ok(contents)
    }

    pub fn visit_blocks(
        &self,
        disk: &mut impl Disk,
        (kind, key): (Kind, &Key),
        visit: &mut impl FnMut(u32) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        let widths = Widths::of(self.length)?;
        if widths.levels == 0 {
            return Ok(());
        }
        let top = widths.levels - 1;
        visit(self.top.block)?;
        let mut reader = Reader::new(self, kind, key);
        for level in (1..=top).rev() {
            for index in 0..widths.at[level - 1] {
                let child = reader.reference(disk, level - 1, index)?;
                visit(child.block)?;
            }
        }
        Ok(())
    }
}

pub fn blocks_for(length: u64) -> Result<u32, StoreError> {
    let widths = Widths::of(length)?;
    Ok(widths.at[..widths.levels].iter().sum())
}

fn place_of(position: u64) -> Result<(u32, usize), StoreError> {
    let leaf = u32::try_from(position / BLOCK_BYTES as u64).map_err(|_| StoreError::Damaged)?;
    let skipped =
        usize::try_from(position % BLOCK_BYTES as u64).map_err(|_| StoreError::Damaged)?;
    Ok((leaf, skipped))
}

struct Widths {
    at: [u32; LEVELS + 1],
    levels: usize,
}

impl Widths {
    fn of(length: u64) -> Result<Self, StoreError> {
        if length > MOST_BYTES {
            return Err(StoreError::Damaged);
        }
        let leaves =
            u32::try_from(length.div_ceil(BLOCK_BYTES as u64)).map_err(|_| StoreError::Damaged)?;
        let mut widths = Self {
            at: [0; LEVELS + 1],
            levels: 0,
        };
        let mut width = leaves;
        while width > 0 {
            widths.at[widths.levels] = width;
            widths.levels += 1;
            width = if width == 1 {
                0
            } else {
                width.div_ceil(REFERENCES)
            };
        }
        Ok(widths)
    }
}

fn nonce(salt: &[u8; SALT_BYTES], level: usize, index: u32) -> [u8; NONCE_BYTES] {
    let mut nonce = [0; NONCE_BYTES];
    nonce[..SALT_BYTES].copy_from_slice(salt);
    nonce[SALT_BYTES..SALT_BYTES + 4].copy_from_slice(&index.to_le_bytes());
    nonce[SALT_BYTES + 4] = u8::try_from(level).expect("objects have few levels");
    nonce
}

struct Reader<'object> {
    object: &'object Object,
    kind: Kind,
    key: &'object Key,
    nodes: [Option<(u32, Box<Block>)>; LEVELS + 1],
}

impl<'object> Reader<'object> {
    const fn new(object: &'object Object, kind: Kind, key: &'object Key) -> Self {
        Self {
            object,
            kind,
            key,
            nodes: [const { None }; LEVELS + 1],
        }
    }

    fn leaf(&mut self, disk: &mut impl Disk, index: u32) -> Result<&Block, StoreError> {
        self.node(disk, 0, index)
    }

    fn reference(
        &mut self,
        disk: &mut impl Disk,
        level: usize,
        index: u32,
    ) -> Result<Reference, StoreError> {
        if level + 1 >= Widths::of(self.object.length)?.levels {
            return Ok(self.object.top);
        }
        let parent = self.node(disk, level + 1, index / REFERENCES)?;
        let start = (index % REFERENCES) as usize * Reference::BYTES;
        Reference::read(&parent[start..]).ok_or(StoreError::Damaged)
    }

    fn node(
        &mut self,
        disk: &mut impl Disk,
        level: usize,
        index: u32,
    ) -> Result<&Block, StoreError> {
        let is_kept = matches!(&self.nodes[level], Some((kept, _)) if *kept == index);
        if !is_kept {
            let reference = self.reference(disk, level, index)?;
            let mut contents = match self.nodes[level].take() {
                Some((_, kept)) => kept,
                None => Box::new([0; BLOCK_BYTES]),
            };
            disk.read(reference.block, &mut contents)?;
            self.key.open(
                nonce(&self.object.salt, level, index),
                &[self.kind as u8],
                &mut contents[..],
                reference.tag,
            )?;
            self.nodes[level] = Some((index, contents));
        }
        match &self.nodes[level] {
            Some((_, contents)) => Ok(contents),
            None => Err(StoreError::Damaged),
        }
    }
}

pub struct Writer {
    kind: Kind,
    key: Key,
    salt: [u8; SALT_BYTES],
    length: u64,
    waiting: Box<Block>,
    filled: usize,
    leaves: Vec<Reference>,
    blocks: Vec<u32>,
    kept_free: u32,
}

impl Writer {
    pub fn new(kind: Kind, key: &Key, random: &mut impl Randomness, kept_free: u32) -> Self {
        Self {
            kind,
            key: key.clone(),
            salt: random.bytes(),
            length: 0,
            waiting: Box::new([0; BLOCK_BYTES]),
            filled: 0,
            leaves: Vec::new(),
            blocks: Vec::new(),
            kept_free,
        }
    }

    pub const fn length(&self) -> u64 {
        self.length
    }

    pub const fn key(&self) -> &Key {
        &self.key
    }

    pub fn into_blocks(self) -> Vec<u32> {
        self.blocks
    }

    pub fn append(
        &mut self,
        disk: &mut impl Disk,
        space: &mut Space,
        mut contents: &[u8],
    ) -> Result<(), StoreError> {
        if self.length + contents.len() as u64 > MOST_BYTES {
            return Err(StoreError::AppFull);
        }
        while !contents.is_empty() {
            let length = contents.len().min(BLOCK_BYTES - self.filled);
            let (now, later) = contents.split_at(length);
            self.waiting[self.filled..self.filled + length].copy_from_slice(now);
            self.filled += length;
            self.length += length as u64;
            contents = later;
            if self.filled == BLOCK_BYTES {
                self.write_leaf(disk, space)?;
            }
        }
        Ok(())
    }

    pub fn finish(
        &mut self,
        disk: &mut impl Disk,
        space: &mut Space,
    ) -> Result<Object, StoreError> {
        if self.filled > 0 {
            self.write_leaf(disk, space)?;
        }
        let mut level = 1;
        let mut below = core::mem::take(&mut self.leaves);
        while below.len() > 1 {
            let mut above = Vec::new();
            for (index, children) in (0..).zip(below.chunks(REFERENCES as usize)) {
                let mut node = Box::new([0; BLOCK_BYTES]);
                for (slot, child) in node
                    .as_chunks_mut::<{ Reference::BYTES }>()
                    .0
                    .iter_mut()
                    .zip(children)
                {
                    child.write(slot);
                }
                above.push(self.write_node(disk, space, level, index, &mut node)?);
            }
            below = above;
            level += 1;
        }
        Ok(Object {
            length: self.length,
            salt: self.salt,
            top: below.first().copied().unwrap_or_default(),
        })
    }

    fn write_leaf(&mut self, disk: &mut impl Disk, space: &mut Space) -> Result<(), StoreError> {
        let index = u32::try_from(self.leaves.len()).map_err(|_| StoreError::AppFull)?;
        let mut contents = core::mem::replace(&mut self.waiting, Box::new([0; BLOCK_BYTES]));
        let leaf = self.write_node(disk, space, 0, index, &mut contents)?;
        self.leaves.push(leaf);
        self.filled = 0;
        Ok(())
    }

    fn write_node(
        &mut self,
        disk: &mut impl Disk,
        space: &mut Space,
        level: usize,
        index: u32,
        contents: &mut Block,
    ) -> Result<Reference, StoreError> {
        let block = space.take(self.kept_free)?;
        self.blocks.push(block);
        let tag = self.key.seal(
            nonce(&self.salt, level, index),
            &[self.kind as u8],
            contents,
        );
        disk.write(block, contents)?;
        Ok(Reference { block, tag })
    }
}
