#![no_std]

extern crate alloc;

pub mod install;
pub mod place;

use alloc::vec::Vec;
pub use choscormobile_signature::{MAKER_BYTES, Maker, SECRET_BYTES, SIGNATURE_BYTES, Secret};
use core::array;

const START: &[u8; 8] = b"CHOSSYS3";
const CONTEXT: &str = "choscormobile system 3";

const WORD: usize = size_of::<u32>();
const NUMBERS: usize = 3;
const BYTES_BEFORE_NUMBERS: usize = START.len() + SIGNATURE_BYTES;

pub const BYTES_BEFORE_SYSTEM: usize = BYTES_BEFORE_NUMBERS + NUMBERS * WORD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct System<'a> {
    pub age: u32,
    pub version: u32,
    pub bytes: &'a [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claim {
    pub age: u32,
    pub version: u32,
    length: u32,
}

impl Claim {
    #[must_use]
    pub fn read(image: &[u8]) -> Option<Self> {
        let (words, _) = image
            .strip_prefix(START)?
            .get(SIGNATURE_BYTES..)?
            .split_first_chunk::<{ NUMBERS * WORD }>()?;
        let [age, version, length] = [0, 1, 2].map(|number| {
            let word: [u8; WORD] = array::from_fn(|byte| words[number * WORD + byte]);
            u32::from_le_bytes(word)
        });
        Some(Self {
            age,
            version,
            length,
        })
    }

    #[must_use]
    pub const fn image_bytes(self) -> u64 {
        BYTES_BEFORE_SYSTEM as u64 + self.length as u64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unsigned,
    Changed,
    Outdated,
}

pub fn trusted<'a>(image: &'a [u8], maker: &Maker, least_age: u32) -> Result<System<'a>, Refusal> {
    let claim = Claim::read(image).ok_or(Refusal::Unsigned)?;
    let (before, signed) = image
        .split_at_checked(BYTES_BEFORE_NUMBERS)
        .ok_or(Refusal::Unsigned)?;
    let signature = before
        .last_chunk::<SIGNATURE_BYTES>()
        .ok_or(Refusal::Unsigned)?;
    let is_whole = claim.length > 0 && claim.image_bytes() == image.len() as u64;
    if !is_whole || !maker.signed(CONTEXT, signed, signature) {
        return Err(Refusal::Changed);
    }
    if claim.age < least_age {
        return Err(Refusal::Outdated);
    }
    Ok(System {
        age: claim.age,
        version: claim.version,
        bytes: &image[BYTES_BEFORE_SYSTEM..],
    })
}

#[must_use]
pub fn sign(system: System, secret: &Secret) -> Option<Vec<u8>> {
    let length = u32::try_from(system.bytes.len()).ok()?;
    let numbers = [system.age, system.version, length].map(u32::to_le_bytes);
    let signed = [numbers.as_flattened(), system.bytes].concat();
    let signature = secret.sign(CONTEXT, &signed)?;
    Some([&START[..], &signature, &signed].concat())
}
