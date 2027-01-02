use alloc::vec::Vec;

use choscormobile_unpack::bits::Bits;

use crate::jpeg::Decoded;
use crate::picture::{PictureError, PictureLimits};

const MOST_PIXELS: usize = 1 << 24;
const LARGEST_SIDE: usize = 8192;
const MOST_WORDS: usize = 4096;

pub fn is_gif(file: &[u8]) -> bool {
    file.starts_with(b"GIF87a") || file.starts_with(b"GIF89a")
}

pub fn decode(file: &[u8], limits: &PictureLimits) -> Result<Decoded, PictureError> {
    let side = |place: usize| short(file, place).ok_or(PictureError::Damaged);
    let (width, height) = (side(6)?, side(8)?);
    let most = MOST_PIXELS.min(limits.work / 4);
    if width.max(height) > LARGEST_SIDE || width * height > most {
        return Err(PictureError::TooLarge);
    }
    first(file, width, height, most).ok_or(PictureError::Damaged)
}

fn short(bytes: &[u8], place: usize) -> Option<usize> {
    let bytes = bytes.get(place..)?.first_chunk()?;
    Some(u16::from_le_bytes(*bytes).into())
}

fn palette(flags: u8, rest: &[u8]) -> Option<(&[[u8; 3]], &[u8])> {
    if flags & 0x80 == 0 {
        return Some((&[], rest));
    }
    let (colors, rest) = rest.split_at_checked(3 << ((flags & 7) + 1))?;
    Some((colors.as_chunks().0, rest))
}

fn blocks(mut rest: &[u8]) -> (Vec<u8>, &[u8]) {
    let mut body = Vec::new();
    while let Some((&length, next)) = rest.split_first() {
        let (part, next) = next.split_at(usize::from(length).min(next.len()));
        body.extend_from_slice(part);
        rest = next;
        if length == 0 {
            break;
        }
    }
    (body, rest)
}

fn first(file: &[u8], width: usize, height: usize, most: usize) -> Option<Decoded> {
    let (shared, mut rest) = palette(*file.get(10)?, file.get(13..)?)?;
    let mut clear = None;
    loop {
        let (&kind, next) = rest.split_first()?;
        if kind == 0x21 {
            let (&name, next) = next.split_first()?;
            let (body, next) = blocks(next);
            if let (0xF9, &[flags, _, _, color, ..]) = (name, body.as_slice()) {
                clear = (flags & 1 == 1).then_some(color);
            }
            rest = next;
            continue;
        }
        if kind != 0x2C {
            return None;
        }
        let (part, next) = next.split_first_chunk::<9>()?;
        let [left, top, wide, high] = [0, 2, 4, 6].map(|place| short(part, place).unwrap_or(0));
        if wide == 0 || high == 0 || wide * high > most {
            return None;
        }
        let (own, next) = palette(part[8], next)?;
        let colors = if own.is_empty() { shared } else { own };
        let (&size, next) = next.split_first()?;
        let mut indexes = unpacked(&blocks(next).0, size.into(), wide * high)?;
        indexes.resize(wide * high, clear.unwrap_or(0));
        let pixel = |index: &u8| match colors.get(usize::from(*index)) {
            Some(&[red, green, blue]) if Some(*index) != clear => [red, green, blue, 255],
            _ => [0; 4],
        };
        let rows = indexes.chunks_exact(wide);
        let pixels = if part[8] & 0x40 == 0 {
            indexes.iter().map(pixel).collect()
        } else {
            let mut pixels = alloc::vec![[0; 4]; wide * high];
            let order = [(0, 8), (4, 8), (2, 4), (1, 2)];
            let order = order
                .iter()
                .flat_map(|(start, step)| (*start..high).step_by(*step));
            for (row, y) in rows.zip(order) {
                let place = pixels.iter_mut().skip(y * wide);
                place.zip(row).for_each(|(out, index)| *out = pixel(index));
            }
            pixels
        };
        let part = Decoded {
            width: wide,
            height: high,
            pixels,
        };
        return part.within(width.max(1), height.max(1), [left, top]);
    }
}

fn unpacked(packed: &[u8], size: usize, most: usize) -> Option<Vec<u8>> {
    if !(1..=8).contains(&size) {
        return None;
    }
    let reset = 1 << size;
    let mut input = Bits::new(packed);
    let mut out: Vec<u8> = Vec::with_capacity(most);
    let mut words: Vec<(usize, usize)> = Vec::new();
    let (mut wide, mut last) = (size + 1, None);
    while out.len() < most {
        let Some(code) = input.take(wide) else {
            break;
        };
        if code == reset {
            words.clear();
            (wide, last) = (size + 1, None);
            continue;
        }
        if code == reset + 1 {
            break;
        }
        let start = out.len();
        if code < reset {
            out.push(u8::try_from(code).ok()?);
        } else {
            let (from, length) = match words.get(code - reset - 2) {
                Some(word) => *word,
                None if code - reset - 2 == words.len() => {
                    last.map(|(from, length)| (from, length + 1))?
                }
                None => break,
            };
            for place in from..from + length {
                out.push(*out.get(place)?);
            }
        }
        if let Some((from, length)) = last
            && words.len() + reset + 2 < MOST_WORDS
        {
            words.push((from, length + 1));
        }
        last = Some((start, out.len() - start));
        if words.len() + reset + 2 == 1 << wide && wide < 12 {
            wide += 1;
        }
    }
    out.truncate(most);
    Some(out)
}
