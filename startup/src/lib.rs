#![no_std]

extern crate alloc;

use alloc::vec::Vec;
pub use choscormobile_signature::{MAKER_BYTES, Maker, SECRET_BYTES, SIGNATURE_BYTES, Secret};

const START: &[u8; 8] = b"CHOSSYS1";
const CONTEXT: &str = "choscormobile system 1";

pub const BYTES_BEFORE_SYSTEM: usize = START.len() + SIGNATURE_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unsigned,
    Changed,
}

pub fn trusted<'a>(image: &'a [u8], maker: &Maker) -> Result<&'a [u8], Refusal> {
    let rest = image.strip_prefix(START).ok_or(Refusal::Unsigned)?;
    let (signature, system) = rest
        .split_first_chunk::<SIGNATURE_BYTES>()
        .ok_or(Refusal::Changed)?;
    if !system.is_empty() && maker.signed(CONTEXT, system, signature) {
        Ok(system)
    } else {
        Err(Refusal::Changed)
    }
}

#[must_use]
pub fn sign(system: &[u8], secret: &Secret) -> Option<Vec<u8>> {
    let signature = secret.sign(CONTEXT, system)?;
    Some([&START[..], &signature, system].concat())
}
