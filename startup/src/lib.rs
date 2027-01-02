#![no_std]

extern crate alloc;

pub mod counter;
pub mod place;

use alloc::vec::Vec;
pub use choscormobile_signature::{MAKER_BYTES, Maker, SECRET_BYTES, SIGNATURE_BYTES, Secret};

const START: &[u8; 8] = b"CHOSSYS2";
const CONTEXT: &str = "choscormobile system 2";

const AGE_BYTES: usize = size_of::<u32>();

pub const BYTES_BEFORE_SYSTEM: usize = START.len() + SIGNATURE_BYTES + AGE_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct System<'a> {
    pub age: u32,
    pub bytes: &'a [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unsigned,
    Changed,
    Outdated,
}

pub fn trusted<'a>(image: &'a [u8], maker: &Maker, least_age: u32) -> Result<System<'a>, Refusal> {
    let rest = image.strip_prefix(START).ok_or(Refusal::Unsigned)?;
    let (signature, signed) = rest
        .split_first_chunk::<SIGNATURE_BYTES>()
        .ok_or(Refusal::Changed)?;
    if !maker.signed(CONTEXT, signed, signature) {
        return Err(Refusal::Changed);
    }
    let (age, bytes) = signed
        .split_first_chunk::<AGE_BYTES>()
        .filter(|(_, bytes)| !bytes.is_empty())
        .ok_or(Refusal::Changed)?;
    let age = u32::from_le_bytes(*age);
    if age < least_age {
        return Err(Refusal::Outdated);
    }
    Ok(System { age, bytes })
}

#[must_use]
pub fn sign(system: System, secret: &Secret) -> Option<Vec<u8>> {
    let signed = [&system.age.to_le_bytes(), system.bytes].concat();
    let signature = secret.sign(CONTEXT, &signed)?;
    Some([&START[..], &signature, &signed].concat())
}
