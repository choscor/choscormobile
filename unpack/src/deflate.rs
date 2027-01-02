use alloc::vec::Vec;

use crate::bits::{Bits, Codes, repeat};

const LENGTHS: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];
const DISTANCES: [(u16, u8); 30] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 1),
    (7, 1),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 4),
    (49, 4),
    (65, 5),
    (97, 5),
    (129, 6),
    (193, 6),
    (257, 7),
    (385, 7),
    (513, 8),
    (769, 8),
    (1025, 9),
    (1537, 9),
    (2049, 10),
    (3073, 10),
    (4097, 11),
    (6145, 11),
    (8193, 12),
    (12289, 12),
    (16385, 13),
    (24577, 13),
];
const CODE_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

type Pair = (Codes, Codes);

fn fixed() -> Option<Pair> {
    let mut lengths = [8; 288];
    lengths.get_mut(144..256)?.fill(9);
    lengths.get_mut(256..280)?.fill(7);
    Some((Codes::new(&lengths)?, Codes::new(&[5; 30])?))
}

fn sent(bits: &mut Bits<'_>) -> Option<Pair> {
    let letters = bits.take(5)? + 257;
    let distances = bits.take(5)? + 1;
    let count = bits.take(4)? + 4;
    let mut lengths = [0; 19];
    for &place in CODE_ORDER.iter().take(count) {
        *lengths.get_mut(place)? = u8::try_from(bits.take(3)?).ok()?;
    }
    let codes = Codes::new(&lengths)?;
    let mut lengths = Vec::new();
    while lengths.len() < letters + distances {
        let (value, times) = match bits.symbol(&codes)? {
            16 => (*lengths.last()?, bits.take(2)? + 3),
            17 => (0, bits.take(3)? + 3),
            18 => (0, bits.take(7)? + 11),
            length => (u8::try_from(length).ok()?, 1),
        };
        lengths.extend(core::iter::repeat_n(value, times));
    }
    let (letters, rest) = lengths.split_at_checked(letters)?;
    Some((Codes::new(letters)?, Codes::new(rest.get(..distances)?)?))
}

pub fn inflate(bytes: &[u8], most: usize) -> Option<Vec<u8>> {
    let mut bits = Bits::new(bytes);
    let mut out = Vec::new();
    loop {
        let is_last = bits.flag()?;
        match bits.take(2)? {
            0 => {
                bits.align();
                let count = bits.take(16)?;
                bits.take(16)?;
                if count > most - out.len() {
                    return None;
                }
                bits.copy(count, &mut out)?;
            }
            1 => block(&mut bits, &fixed()?, &mut out, most)?,
            2 => {
                let codes = sent(&mut bits)?;
                block(&mut bits, &codes, &mut out, most)?;
            }
            _ => return None,
        }
        if is_last {
            return Some(out);
        }
    }
}

fn block(
    bits: &mut Bits<'_>,
    (letters, distances): &Pair,
    out: &mut Vec<u8>,
    most: usize,
) -> Option<()> {
    loop {
        let symbol = bits.symbol(letters)?;
        if symbol == 256 {
            return Some(());
        }
        if let Ok(byte) = u8::try_from(symbol) {
            if out.len() >= most {
                return None;
            }
            out.push(byte);
            continue;
        }
        let &(length, extra) = LENGTHS.get(symbol - 257)?;
        let length = usize::from(length) + bits.take(extra.into())?;
        let &(distance, extra) = DISTANCES.get(bits.symbol(distances)?)?;
        let distance = usize::from(distance) + bits.take(extra.into())?;
        if length > most - out.len() {
            return None;
        }
        repeat(out, distance, length)?;
    }
}

pub fn zlib(bytes: &[u8], size: usize) -> Option<Vec<u8>> {
    let (head, body) = bytes.split_at_checked(2)?;
    if head.first()? & 15 != 8 || head.get(1)? & 32 != 0 {
        return None;
    }
    inflate(body, size).filter(|out| out.len() == size)
}

pub fn gzip(bytes: &[u8], most: usize) -> Option<Vec<u8>> {
    let (head, mut body) = bytes.split_at_checked(10)?;
    let flags = *head.get(3)?;
    if !head.starts_with(&[0x1F, 0x8B, 8]) || flags & 0xE0 != 0 {
        return None;
    }
    if flags & 4 != 0 {
        let (length, rest) = body.split_first_chunk()?;
        body = rest.get(usize::from(u16::from_le_bytes(*length))..)?;
    }
    for flag in [8, 16] {
        if flags & flag != 0 {
            let end = body.iter().position(|byte| *byte == 0)?;
            body = body.get(end + 1..)?;
        }
    }
    if flags & 2 != 0 {
        body = body.get(2..)?;
    }
    inflate(body, most)
}
