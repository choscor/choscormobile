use alloc::vec::Vec;
use choscormobile_signature::{MAKER_BYTES, Maker, SIGNATURE_BYTES, Secret};

const START: &[u8; 8] = b"CHOSAPP1";
const CONTEXT: &str = "choscormobile app 1";

pub const SIGNED_BYTES: usize = START.len() + MAKER_BYTES + SIGNATURE_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signed<'a> {
    pub maker: Maker,
    pub contents: &'a [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distrust {
    Unsigned,
    Changed,
}

impl<'a> Signed<'a> {
    pub fn open(file: &'a [u8]) -> Result<Self, Distrust> {
        let rest = file.strip_prefix(START).ok_or(Distrust::Unsigned)?;
        let (maker, rest) = rest.split_first_chunk().ok_or(Distrust::Changed)?;
        let (signature, contents) = rest
            .split_first_chunk::<SIGNATURE_BYTES>()
            .ok_or(Distrust::Changed)?;
        let maker = Maker::from_bytes(maker);
        if maker.signed(CONTEXT, contents, signature) {
            Ok(Self { maker, contents })
        } else {
            Err(Distrust::Changed)
        }
    }
}

#[must_use]
pub fn sign(contents: &[u8], secret: &Secret) -> Option<Vec<u8>> {
    let signature = secret.sign(CONTEXT, contents)?;
    Some([START, &secret.maker().bytes()[..], &signature, contents].concat())
}
