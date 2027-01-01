use crate::error::StoreError;
use alloc::vec::Vec;
use argon2::{Algorithm, Argon2, Params, Version};
use blake2::{Blake2s256, Digest as _};
use chacha20poly1305::aead::{AeadInOut as _, KeyInit as _};
use chacha20poly1305::{Tag, XChaCha20Poly1305, XNonce};
use zeroize::Zeroize as _;

pub const KEY_BYTES: usize = 32;
pub const NONCE_BYTES: usize = 24;
pub const TAG_BYTES: usize = 16;
pub const SALT_BYTES: usize = 16;
pub const CHECKSUM_BYTES: usize = 32;

const MOST_MEMORY_KIB: u32 = 64 * 1024;
const LEAST_MEMORY_KIB: u32 = Params::MIN_M_COST;
const MOST_PASSES: u32 = 16;
const ONE_LANE: u32 = 1;

#[derive(Clone, PartialEq, Eq)]
pub struct Key([u8; KEY_BYTES]);

impl Drop for Key {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl Key {
    pub const fn new(bytes: [u8; KEY_BYTES]) -> Self {
        Self(bytes)
    }

    pub const fn bytes(&self) -> &[u8; KEY_BYTES] {
        &self.0
    }

    #[must_use]
    pub fn following(&self) -> Self {
        let digest = Blake2s256::new()
            .chain_update(b"choscormobile next deposit 1")
            .chain_update(self.0)
            .finalize();
        Self(digest.into())
    }

    pub fn seal(
        &self,
        nonce: [u8; NONCE_BYTES],
        context: &[u8],
        contents: &mut [u8],
    ) -> [u8; TAG_BYTES] {
        XChaCha20Poly1305::new(&self.0.into())
            .encrypt_inout_detached(&XNonce::from(nonce), context, contents.into())
            .expect("the contents are far below the cipher's limit")
            .into()
    }

    pub fn open(
        &self,
        nonce: [u8; NONCE_BYTES],
        context: &[u8],
        contents: &mut [u8],
        tag: [u8; TAG_BYTES],
    ) -> Result<(), StoreError> {
        XChaCha20Poly1305::new(&self.0.into())
            .decrypt_inout_detached(
                &XNonce::from(nonce),
                context,
                contents.into(),
                &Tag::from(tag),
            )
            .map_err(|_| StoreError::Damaged)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effort {
    pub memory_kib: u32,
    pub passes: u32,
}

impl Effort {
    pub const RECOMMENDED: Self = Self {
        memory_kib: Params::DEFAULT_M_COST,
        passes: Params::DEFAULT_T_COST,
    };

    pub const fn is_allowed(self) -> bool {
        self.memory_kib >= LEAST_MEMORY_KIB
            && self.memory_kib <= MOST_MEMORY_KIB
            && self.passes >= 1
            && self.passes <= MOST_PASSES
    }

    pub fn key_from(self, passcode: &[u8], salt: &[u8; SALT_BYTES]) -> Result<Key, StoreError> {
        let params = Params::new(self.memory_kib, self.passes, ONE_LANE, Some(KEY_BYTES))
            .map_err(|_| StoreError::Damaged)?;
        let mut memory = Vec::new();
        memory
            .try_reserve_exact(params.block_count())
            .map_err(|_| StoreError::OutOfMemory)?;
        memory.resize(params.block_count(), argon2::Block::new());
        let mut key = [0; KEY_BYTES];
        let made = Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into_with_memory(passcode, salt, &mut key, &mut memory[..]);
        for block in &mut memory {
            block.zeroize();
        }
        let result = Key::new(key);
        key.zeroize();
        made.map(|()| result).map_err(|_| StoreError::WrongPasscode)
    }
}

pub fn checksum(contents: &[u8]) -> [u8; CHECKSUM_BYTES] {
    Blake2s256::digest(contents).into()
}
