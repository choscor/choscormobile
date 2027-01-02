use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use choscormobile_script::heap::Value;
use choscormobile_script::object::Kind;
use choscormobile_script::{Engine, Native, method};

use super::{bytes, fail, option, string, text_of, world};
use crate::digest::digest;

const MOST: usize = 65_536;
const START: [u32; 4] = [0x6170_7865, 0x3320_646E, 0x7962_2D32, 0x6B20_6574];

pub struct Secrets {
    key: [u32; 8],
    count: u64,
}

fn mix(state: &mut [u32; 16], [a, b, c, d]: [usize; 4]) {
    for (one, two, three, turn) in [(a, b, d, 16), (c, d, b, 12), (a, b, d, 8), (c, d, b, 7)] {
        state[one] = state[one].wrapping_add(state[two]);
        state[three] = (state[three] ^ state[one]).rotate_left(turn);
    }
}

impl Secrets {
    pub const fn new(key: [u32; 8]) -> Self {
        Self { key, count: 0 }
    }

    fn block(&mut self) -> [u8; 64] {
        let [low, high] = [self.count & 0xFFFF_FFFF, self.count >> 32];
        let part = |half: u64| u32::try_from(half).unwrap_or(0);
        self.count += 1;
        let mut start = [0; 16];
        start[..4].copy_from_slice(&START);
        start[4..12].copy_from_slice(&self.key);
        start[12..14].copy_from_slice(&[part(low), part(high)]);
        let mut state = start;
        for _ in 0..10 {
            for turn in [
                [0, 4, 8, 12],
                [1, 5, 9, 13],
                [2, 6, 10, 14],
                [3, 7, 11, 15],
                [0, 5, 10, 15],
                [1, 6, 11, 12],
                [2, 7, 8, 13],
                [3, 4, 9, 14],
            ] {
                mix(&mut state, turn);
            }
        }
        let mut out = [0; 64];
        for (place, (one, two)) in state.into_iter().zip(start).enumerate() {
            out[place * 4..place * 4 + 4].copy_from_slice(&one.wrapping_add(two).to_le_bytes());
        }
        out
    }

    pub fn take(&mut self, length: usize) -> Vec<u8> {
        let mut out = Vec::new();
        while out.len() < length {
            out.extend(self.block());
        }
        out.truncate(length);
        out
    }
}

pub fn name(engine: &mut Engine) -> String {
    let mut bytes = world(engine).secrets.take(16);
    bytes[6] = bytes[6] & 0x0F | 0x40;
    bytes[8] = bytes[8] & 0x3F | 0x80;
    let mut out = String::new();
    for (place, byte) in bytes.iter().enumerate() {
        if matches!(place, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub static CRYPTO: &[Native] = &[
    method("getRandomValues", 1, |e, c| {
        let view = e.argument(c, 0);
        let is_view = view
            .object()
            .is_some_and(|object| matches!(e.heap.object(object).kind, Kind::View(_)));
        if !is_view {
            return Err(fail(e, "TypeMismatchError", "This is not a typed array"));
        }
        let length = e.view_bytes(view)?.len();
        if length > MOST {
            return Err(fail(e, "QuotaExceededError", "This asks for too much"));
        }
        let random = world(e).secrets.take(length);
        e.write_bytes(view, &random)?;
        Ok(view)
    }),
    method("get subtle", 0, |e, _| {
        Ok(Value::Object(super::held(
            e,
            super::classes::Sort::SubtleCrypto,
            Vec::new(),
        )))
    }),
    method("randomUUID", 0, |e, _| {
        let name = name(e);
        Ok(string(e, &name))
    }),
];

pub static SUBTLE: &[Native] = &[method("digest", 2, |e, c| {
    let given = e.argument(c, 0);
    let name = match option(e, given, "name")? {
        Value::Undefined => given,
        name => name,
    };
    let name = text_of(e, name)?;
    let data = e.argument(c, 1);
    let data = e.view_bytes(data)?;
    let found = digest(&name, &data).filter(|_| name.contains('-'));
    let Some(found) = found else {
        let promise = e.new_promise();
        let problem = fail(e, "NotSupportedError", "This digest is not known here");
        if let choscormobile_script::Thrown::Value(problem) = problem {
            e.reject(promise, problem);
        }
        return Ok(Value::Object(promise));
    };
    e.spend(data.len() as u64);
    let buffer = e.buffer(found);
    bytes::promised(e, Value::Object(buffer))
})];

#[cfg(test)]
mod tests {
    use super::Secrets;

    #[test]
    fn random_bytes_follow_the_published_cipher() {
        let block = Secrets::new([0; 8]).take(8);
        assert_eq!(block, [0x76, 0xB8, 0xE0, 0xAD, 0xA0, 0xF1, 0x3D, 0x90]);
    }
}
