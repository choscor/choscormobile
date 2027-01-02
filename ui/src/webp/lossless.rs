use alloc::vec;
use alloc::vec::Vec;
use core::array::from_fn;

use choscormobile_unpack::bits::{Bits, Codes, repeat};

const SOLID: u32 = 0xFF00_0000;
const MOST_GROUPS: usize = 8192;
const LENGTHS: usize = 24;
const NEAREST: usize = 120;
const LENGTH_ORDER: [usize; 19] = [
    17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
];
const NEAR: [u8; NEAREST] = [
    0x18, 0x07, 0x17, 0x19, 0x28, 0x06, 0x27, 0x29, 0x16, 0x1a, 0x26, 0x2a, 0x38, 0x05, 0x37, 0x39,
    0x15, 0x1b, 0x36, 0x3a, 0x25, 0x2b, 0x48, 0x04, 0x47, 0x49, 0x14, 0x1c, 0x35, 0x3b, 0x46, 0x4a,
    0x24, 0x2c, 0x58, 0x45, 0x4b, 0x34, 0x3c, 0x03, 0x57, 0x59, 0x13, 0x1d, 0x56, 0x5a, 0x23, 0x2d,
    0x44, 0x4c, 0x55, 0x5b, 0x33, 0x3d, 0x68, 0x02, 0x67, 0x69, 0x12, 0x1e, 0x66, 0x6a, 0x22, 0x2e,
    0x54, 0x5c, 0x43, 0x4d, 0x65, 0x6b, 0x32, 0x3e, 0x78, 0x01, 0x77, 0x79, 0x53, 0x5d, 0x11, 0x1f,
    0x64, 0x6c, 0x42, 0x4e, 0x76, 0x7a, 0x21, 0x2f, 0x75, 0x7b, 0x31, 0x3f, 0x63, 0x6d, 0x52, 0x5e,
    0x00, 0x74, 0x7c, 0x41, 0x4f, 0x10, 0x20, 0x62, 0x6e, 0x30, 0x73, 0x7d, 0x51, 0x5f, 0x40, 0x72,
    0x7e, 0x61, 0x6f, 0x50, 0x71, 0x7f, 0x60, 0x70,
];

type Group = [Codes; 5];

enum Change {
    Guess(Tiles),
    Tint(Tiles),
    Green,
    Palette {
        colors: Vec<u32>,
        bits: usize,
        width: usize,
    },
}

struct Tiles {
    bits: usize,
    across: usize,
    values: Vec<u32>,
}

impl Tiles {
    fn read(input: &mut Bits<'_>, width: usize, height: usize) -> Option<Self> {
        let bits = input.take(3)? + 2;
        let across = width.div_ceil(1 << bits);
        let values = coded(input, across, height.div_ceil(1 << bits), false)?;
        Some(Self {
            bits,
            across,
            values,
        })
    }

    fn at(&self, x: usize, y: usize) -> u32 {
        self.values[(y >> self.bits) * self.across + (x >> self.bits)]
    }
}

pub fn picture(input: &mut Bits<'_>, width: usize, height: usize) -> Option<Vec<u32>> {
    let mut changes = Vec::new();
    let (mut seen, mut across) = (0, width);
    while input.flag()? {
        let kind = input.take(2)?;
        if seen >> kind & 1 == 1 {
            return None;
        }
        seen |= 1 << kind;
        changes.push(match kind {
            0 => Change::Guess(Tiles::read(input, across, height)?),
            1 => Change::Tint(Tiles::read(input, across, height)?),
            2 => Change::Green,
            _ => {
                let count = input.take(8)? + 1;
                let mut colors = coded(input, count, 1, false)?;
                for place in 1..count {
                    colors[place] = sum(colors[place], colors[place - 1]);
                }
                let bits = match count {
                    0..=2 => 3,
                    3..=4 => 2,
                    5..=16 => 1,
                    _ => 0,
                };
                let width = across;
                across = across.div_ceil(1 << bits);
                Change::Palette {
                    colors,
                    bits,
                    width,
                }
            }
        });
    }
    let mut pixels = coded(input, across, height, true)?;
    for change in changes.iter().rev() {
        match change {
            Change::Green => {
                for pixel in &mut pixels {
                    let green = *pixel >> 8 & 0xFF;
                    *pixel = sum(*pixel, green << 16 | green);
                }
            }
            Change::Tint(tiles) => tint(&mut pixels, across, tiles),
            Change::Guess(tiles) => guess(&mut pixels, across, tiles),
            Change::Palette {
                colors,
                bits,
                width,
            } => {
                pixels = colored(&pixels, across, *width, colors, *bits);
                across = *width;
            }
        }
    }
    Some(pixels)
}

fn colored(pixels: &[u32], across: usize, width: usize, colors: &[u32], bits: usize) -> Vec<u32> {
    let each = 8 >> bits;
    let mut out = Vec::with_capacity(pixels.len() / across * width);
    for row in pixels.chunks_exact(across) {
        for x in 0..width {
            let packed = row[x >> bits] >> 8 & 0xFF;
            let index = packed >> (each * (x & ((1 << bits) - 1))) & ((1 << each) - 1);
            let index = usize::try_from(index).unwrap_or(0);
            out.push(colors.get(index).copied().unwrap_or(0));
        }
    }
    out
}

fn tint(pixels: &mut [u32], width: usize, tiles: &Tiles) {
    let share = |by: u8, of: u8| {
        let share = (i32::from(by.cast_signed()) * i32::from(of.cast_signed())) >> 5;
        share.to_le_bytes()[0]
    };
    for (y, row) in pixels.chunks_exact_mut(width).enumerate() {
        for (x, pixel) in row.iter_mut().enumerate() {
            let [_, blue_by_red, blue_by_green, red_by_green] = tiles.at(x, y).to_be_bytes();
            let [alpha, red, green, blue] = pixel.to_be_bytes();
            let red = red.wrapping_add(share(red_by_green, green));
            let blue = blue
                .wrapping_add(share(blue_by_green, green))
                .wrapping_add(share(blue_by_red, red));
            *pixel = u32::from_be_bytes([alpha, red, green, blue]);
        }
    }
}

const fn sum(one: u32, two: u32) -> u32 {
    let even = (one & 0x00FF_00FF).wrapping_add(two & 0x00FF_00FF) & 0x00FF_00FF;
    let odd = (one & 0xFF00_FF00).wrapping_add(two & 0xFF00_FF00) & 0xFF00_FF00;
    even | odd
}

const fn average(one: u32, two: u32) -> u32 {
    (one & two) + ((one ^ two) >> 1 & 0x7F7F_7F7F)
}

fn each(pixels: [u32; 3], mix: impl Fn([i32; 3]) -> i32) -> u32 {
    let parts = pixels.map(u32::to_be_bytes);
    u32::from_be_bytes(from_fn(|place| {
        let value = mix(from_fn(|pixel| i32::from(parts[pixel][place])));
        u8::try_from(value.clamp(0, 255)).unwrap_or(0)
    }))
}

fn nearer(left: u32, top: u32, corner: u32) -> u32 {
    let [left_parts, top_parts, corner] = [left, top, corner].map(u32::to_be_bytes);
    let away = |from: [u8; 4]| -> u32 {
        let parts = from.iter().zip(&corner);
        parts.map(|(one, two)| u32::from(one.abs_diff(*two))).sum()
    };
    if away(top_parts) < away(left_parts) {
        left
    } else {
        top
    }
}

fn guess(pixels: &mut [u32], width: usize, tiles: &Tiles) {
    for place in 0..pixels.len() {
        let (x, y) = (place % width, place / width);
        let guess = match (x, y) {
            (0, 0) => SOLID,
            (_, 0) => pixels[place - 1],
            (0, _) => pixels[place - width],
            _ => {
                let left = pixels[place - 1];
                let above = place - width;
                let (corner, top, right) = (pixels[above - 1], pixels[above], pixels[above + 1]);
                match tiles.at(x, y) >> 8 & 15 {
                    1 => left,
                    2 => top,
                    3 => right,
                    4 => corner,
                    5 => average(average(left, right), top),
                    6 => average(left, corner),
                    7 => average(left, top),
                    8 => average(corner, top),
                    9 => average(top, right),
                    10 => average(average(left, corner), average(top, right)),
                    11 => nearer(left, top, corner),
                    12 => each([left, top, corner], |[left, top, corner]| {
                        left + top - corner
                    }),
                    13 => each([average(left, top), corner, 0], |[middle, corner, _]| {
                        middle + (middle - corner) / 2
                    }),
                    _ => SOLID,
                }
            }
        };
        pixels[place] = sum(pixels[place], guess);
    }
}

fn codes(input: &mut Bits<'_>, size: usize) -> Option<Codes> {
    let mut lengths = vec![0_u8; size];
    if input.flag()? {
        let has_second = input.flag()?;
        let wide = if input.flag()? { 8 } else { 1 };
        *lengths.get_mut(input.take(wide)?)? = 1;
        if has_second {
            *lengths.get_mut(input.take(8)?)? = 1;
        }
        return settled(&lengths);
    }
    let mut short = [0_u8; 19];
    let count = input.take(4)? + 4;
    for place in LENGTH_ORDER.iter().take(count) {
        short[*place] = u8::try_from(input.take(3)?).ok()?;
    }
    let short = settled(&short)?;
    let mut left = size;
    if input.flag()? {
        let wide = 2 + 2 * input.take(3)?;
        left = 2 + input.take(wide)?;
    }
    let (mut place, mut last) = (0, 8);
    while place < size && left > 0 {
        left -= 1;
        let symbol = input.symbol(&short)?;
        let (value, count) = match symbol {
            16 => (last, 3 + input.take(2)?),
            17 => (0, 3 + input.take(3)?),
            18 => (0, 11 + input.take(7)?),
            _ => (u8::try_from(symbol).ok()?, 1),
        };
        if value != 0 {
            last = value;
        }
        lengths.get_mut(place..place + count)?.fill(value);
        place += count;
    }
    settled(&lengths)
}

fn settled(lengths: &[u8]) -> Option<Codes> {
    let mut used = (0_u16..).zip(lengths).filter(|(_, length)| **length > 0);
    let (only, _) = used.next()?;
    if used.next().is_none() {
        return Some(Codes::one(only));
    }
    Codes::new(lengths)
}

fn run(input: &mut Bits<'_>, symbol: usize) -> Option<usize> {
    if symbol < 4 {
        return Some(symbol + 1);
    }
    let more = (symbol - 2) >> 1;
    Some(((2 + (symbol & 1)) << more) + input.take(more)? + 1)
}

fn distance(far: usize, width: usize) -> usize {
    let Some(near) = NEAR.get(far - 1) else {
        return far - NEAREST;
    };
    let near = usize::from(*near);
    ((near >> 4) * width + 8).saturating_sub(near & 15).max(1)
}

fn coded(input: &mut Bits<'_>, width: usize, height: usize, is_whole: bool) -> Option<Vec<u32>> {
    let recent_bits = if input.flag()? {
        let bits = input.take(4)?;
        if !(1..=11).contains(&bits) {
            return None;
        }
        bits
    } else {
        0
    };
    let mut recent = vec![
        0;
        if recent_bits == 0 {
            0
        } else {
            1 << recent_bits
        }
    ];
    let tiles = if is_whole && input.flag()? {
        Some(Tiles::read(input, width, height)?)
    } else {
        None
    };
    let group_of = |value: u32| usize::try_from(value >> 8 & 0xFFFF).unwrap_or(0);
    let count = tiles.as_ref().map_or(1, |tiles| {
        let most = tiles.values.iter().map(|value| group_of(*value)).max();
        most.unwrap_or(0) + 1
    });
    if count > MOST_GROUPS {
        return None;
    }
    let mut groups: Vec<Group> = Vec::new();
    for _ in 0..count {
        groups.push([
            codes(input, 256 + LENGTHS + recent.len())?,
            codes(input, 256)?,
            codes(input, 256)?,
            codes(input, 256)?,
            codes(input, 40)?,
        ]);
    }
    let total = width * height;
    let mut out: Vec<u32> = Vec::with_capacity(total);
    while out.len() < total {
        let group = tiles.as_ref().map_or(0, |tiles| {
            group_of(tiles.at(out.len() % width, out.len() / width))
        });
        let [greens, reds, blues, alphas, distances] = &groups[group];
        let symbol = input.symbol(greens)?;
        let start = out.len();
        if symbol < 256 {
            let red = input.symbol(reds)?;
            let blue = input.symbol(blues)?;
            let alpha = input.symbol(alphas)?;
            let pixel = alpha << 24 | red << 16 | symbol << 8 | blue;
            out.push(u32::try_from(pixel).ok()?);
        } else if symbol < 256 + LENGTHS {
            let length = run(input, symbol - 256)?;
            let far = input.symbol(distances)?;
            let far = distance(run(input, far)?, width);
            if length > total - start {
                return None;
            }
            repeat(&mut out, far, length)?;
        } else {
            out.push(*recent.get(symbol - 256 - LENGTHS)?);
        }
        if recent_bits > 0 {
            for pixel in &out[start..] {
                let place = pixel.wrapping_mul(0x1E35_A7BD) >> (32 - recent_bits);
                recent[usize::try_from(place).ok()?] = *pixel;
            }
        }
    }
    Some(out)
}
