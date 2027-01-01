use crate::error::StoreError;
use alloc::vec::Vec;

const BITS: u32 = u64::BITS;

pub struct Space {
    used: Vec<u64>,
    first: u32,
    blocks: u32,
    free: u32,
    cursor: u32,
}

impl Space {
    pub fn new(first: u32, blocks: u32, cursor: u32) -> Result<Self, StoreError> {
        if first >= blocks {
            return Err(StoreError::DiskTooSmall);
        }
        let words = blocks.div_ceil(BITS) as usize;
        let mut used = Vec::new();
        used.try_reserve_exact(words)
            .map_err(|_| StoreError::OutOfMemory)?;
        used.resize(words, 0);
        Ok(Self {
            used,
            first,
            blocks,
            free: blocks - first,
            cursor: if (first..blocks).contains(&cursor) {
                cursor
            } else {
                first
            },
        })
    }

    pub const fn free(&self) -> u32 {
        self.free
    }

    pub const fn blocks(&self) -> u32 {
        self.blocks
    }

    pub const fn cursor(&self) -> u32 {
        self.cursor
    }

    pub fn is_used(&self, block: u32) -> bool {
        self.used
            .get((block / BITS) as usize)
            .is_some_and(|word| word & bit(block) != 0)
    }

    pub fn claim(&mut self, block: u32) -> Result<(), StoreError> {
        if !(self.first..self.blocks).contains(&block) || self.is_used(block) {
            return Err(StoreError::Damaged);
        }
        self.used[(block / BITS) as usize] |= bit(block);
        self.free -= 1;
        Ok(())
    }

    pub fn take(&mut self, kept_free: u32) -> Result<u32, StoreError> {
        if self.free <= kept_free {
            return Err(StoreError::DiskFull);
        }
        let mut block = self.cursor;
        while self.is_used(block) {
            let is_full = self.used[(block / BITS) as usize] == u64::MAX;
            let step = if is_full { BITS - block % BITS } else { 1 };
            block = self.after(block, step);
        }
        self.claim(block)?;
        self.cursor = self.after(block, 1);
        Ok(block)
    }

    pub fn release(&mut self, block: u32) {
        if self.is_used(block) {
            self.used[(block / BITS) as usize] &= !bit(block);
            self.free += 1;
        }
    }

    const fn after(&self, block: u32, step: u32) -> u32 {
        if step < self.blocks - block {
            block + step
        } else {
            self.first
        }
    }
}

const fn bit(block: u32) -> u64 {
    1 << (block % BITS)
}
