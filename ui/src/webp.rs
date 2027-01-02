use alloc::vec;
use alloc::vec::Vec;

use choscormobile_unpack::bits::Bits;

use crate::jpeg::Decoded;
use crate::picture::{PictureError, PictureLimits};
use lossy::{Frame, clip, frame};

mod edges;
mod lossless;
mod lossy;
mod tables;

const MOST_PIXELS: usize = 1 << 24;
const LARGEST_SIDE: usize = 8192;

pub fn is_webp(file: &[u8]) -> bool {
    file.starts_with(b"RIFF") && file.get(8..12) == Some(b"WEBP")
}

pub fn decode(file: &[u8], limits: &PictureLimits) -> Result<Decoded, PictureError> {
    let most = MOST_PIXELS.min(limits.work / 4);
    let mut canvas = None;
    let mut rest = file.get(12..).unwrap_or_default();
    let mut alpha = None;
    while let Some((name, body, next)) = chunk(rest) {
        rest = next;
        match name {
            b"VP8X" => {
                let side = |place: usize| long(body, place).map(|side| side + 1);
                let (Some(width), Some(height)) = (side(4), side(7)) else {
                    return Err(PictureError::Damaged);
                };
                if width.max(height) > LARGEST_SIDE || width * height > most {
                    return Err(PictureError::TooLarge);
                }
                canvas = Some((width, height));
            }
            b"ALPH" => alpha = Some(body),
            b"VP8 " | b"VP8L" => {
                return still(name == b"VP8L", body, alpha, most).ok_or(PictureError::Damaged);
            }
            b"ANMF" => {
                let first = canvas.and_then(|canvas| placed(body, canvas, most));
                return first.ok_or(PictureError::Damaged);
            }
            _ => {}
        }
    }
    Err(PictureError::Damaged)
}

fn long(body: &[u8], place: usize) -> Option<usize> {
    let &[low, middle, high] = body.get(place..)?.first_chunk()?;
    Some(usize::from(low) | usize::from(middle) << 8 | usize::from(high) << 16)
}

fn chunk(bytes: &[u8]) -> Option<(&[u8; 4], &[u8], &[u8])> {
    let (name, rest) = bytes.split_first_chunk()?;
    let (length, rest) = rest.split_first_chunk()?;
    let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
    let body = rest.get(..length).unwrap_or(rest);
    let next = rest.get(length.checked_next_multiple_of(2)?..);
    Some((name, body, next.unwrap_or_default()))
}

fn placed(body: &[u8], (width, height): (usize, usize), most: usize) -> Option<Decoded> {
    let (left, top) = (long(body, 0)? * 2, long(body, 3)? * 2);
    let (mut rest, mut alpha) = (body.get(16..)?, None);
    while let Some((name, body, next)) = chunk(rest) {
        rest = next;
        match name {
            b"ALPH" => alpha = Some(body),
            b"VP8 " | b"VP8L" => {
                let part = still(name == b"VP8L", body, alpha, most)?;
                return part.within(width, height, [left, top]);
            }
            _ => {}
        }
    }
    None
}

fn still(is_exact: bool, body: &[u8], alpha: Option<&[u8]>, most: usize) -> Option<Decoded> {
    if is_exact {
        return whole(body, most);
    }
    let frame = frame(body, most)?;
    let (width, height) = (frame.width, frame.height);
    let mut pixels = colors(&frame);
    if let Some(shades) = alpha.and_then(|alpha| shades(alpha, width, height)) {
        for (pixel, shade) in pixels.iter_mut().zip(shades) {
            pixel[3] = shade;
        }
    }
    Some(Decoded {
        width,
        height,
        pixels,
    })
}

fn whole(body: &[u8], most: usize) -> Option<Decoded> {
    let mut input = Bits::new(body.strip_prefix(&[0x2F])?);
    let (width, height) = (input.take(14)? + 1, input.take(14)? + 1);
    let has_alpha = input.flag()?;
    if input.take(3)? != 0 || width * height > most {
        return None;
    }
    let pixels = lossless::picture(&mut input, width, height)?;
    let pixels = pixels.iter().map(|pixel| {
        let [alpha, red, green, blue] = pixel.to_be_bytes();
        [red, green, blue, if has_alpha { alpha } else { 255 }]
    });
    Some(Decoded {
        width,
        height,
        pixels: pixels.collect(),
    })
}

fn shades(body: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    let (&info, body) = body.split_first()?;
    let mut shades = match info & 3 {
        0 => body.get(..width * height)?.to_vec(),
        1 => {
            let pixels = lossless::picture(&mut Bits::new(body), width, height)?;
            pixels.iter().map(|pixel| pixel.to_be_bytes()[2]).collect()
        }
        _ => return None,
    };
    let filter = info >> 2 & 3;
    for place in 1..shades.len() {
        let (x, y) = (place % width, place / width);
        let guess = match (filter, x, y) {
            (0, ..) => break,
            (1 | 3, 0, _) | (2, _, 1..) => shades[place - width],
            (_, _, 0) | (1, ..) => shades[place - 1],
            _ => {
                let [left, top, corner] = [1, width, width + 1].map(|away| shades[place - away]);
                clip(i32::from(left) + i32::from(top) - i32::from(corner))
            }
        };
        shades[place] = shades[place].wrapping_add(guess);
    }
    Some(shades)
}

fn colors(frame: &Frame) -> Vec<[u8; 4]> {
    let [light, blues, reds] = &frame.planes;
    let (wide, high) = (frame.width.div_ceil(2), frame.height.div_ceil(2));
    let mut out = Vec::with_capacity(frame.width * frame.height);
    let mut rows = [vec![0; frame.width], vec![0; frame.width]];
    for y in 0..frame.height {
        let near = y / 2;
        let other = if y % 2 == 1 {
            (near + 1).min(high - 1)
        } else {
            near.saturating_sub(1)
        };
        for (row, plane) in rows.iter_mut().zip([blues, reds]) {
            let line = |y: usize| &plane.pixels[plane.stride * (y + 1) + 1..][..wide];
            widen(line(near), line(other), row);
        }
        let start = light.stride * (y + 1) + 1;
        let line = &light.pixels[start..start + frame.width];
        for ((light, blue), red) in line.iter().zip(&rows[0]).zip(&rows[1]) {
            let light = (i32::from(*light) * 19077) >> 8;
            let share = |part: i32, by: i32| (part * by) >> 8;
            out.push([
                clip((light + share(*red, 26149) - 14234) >> 6),
                clip((light - share(*blue, 6419) - share(*red, 13320) + 8708) >> 6),
                clip((light + share(*blue, 33050) - 17685) >> 6),
                255,
            ]);
        }
    }
    out
}

fn widen(near: &[u8], other: &[u8], out: &mut [i32]) {
    for (x, value) in out.iter_mut().enumerate() {
        let place = x / 2;
        let beside = if x % 2 == 1 {
            Some(place + 1)
        } else {
            place.checked_sub(1)
        };
        let (here, across) = (i32::from(near[place]), i32::from(other[place]));
        let beside = beside.and_then(|beside| Some((*near.get(beside)?, *other.get(beside)?)));
        *value = match beside {
            Some((side, corner)) => {
                let (side, corner) = (i32::from(side), i32::from(corner));
                (((here + side + across + corner + 8 + 2 * (side + across)) >> 3) + here) >> 1
            }
            None => (3 * here + across + 2) >> 2,
        };
    }
}
