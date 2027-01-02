use alloc::vec;
use alloc::vec::Vec;
use core::mem;

use crate::num::{cosine, count_to_f32, round};
use crate::picture::{PictureError, PictureLimits};

pub const SIGNATURE: [u8; 3] = [0xFF, 0xD8, 0xFF];
const LARGEST_SIDE: usize = 8192;
const MOST_PIXELS: usize = 1 << 24;
const MOST_SCANS: usize = 32;
const LONGEST_CODE: u32 = 16;
const SHARPEST: f32 = 0.707_106_77;
const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

type Block = [i16; 64];
type Waves = [[f32; 8]; 8];

pub struct Decoded {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 4]>,
}

impl Decoded {
    pub fn within(self, width: usize, height: usize, [left, top]: [usize; 2]) -> Option<Self> {
        if (left, top, width, height) == (0, 0, self.width, self.height) {
            return Some(self);
        }
        let mut pixels = vec![[0; 4]; width * height];
        let wide = self.width.min(width.saturating_sub(left));
        let rows = self.pixels.chunks_exact(self.width);
        for (row, out) in rows.zip(pixels.chunks_exact_mut(width).skip(top)) {
            out.get_mut(left..left + wide)
                .unwrap_or_default()
                .copy_from_slice(row.get(..wide)?);
        }
        Some(Self {
            width,
            height,
            pixels,
        })
    }
}

struct Part {
    id: u8,
    across: usize,
    down: usize,
    scale: usize,
    wide: usize,
    blocks: Vec<Block>,
    last: i32,
    steady: usize,
    lively: usize,
}

#[derive(Default)]
struct Codes(Vec<(u8, u8)>);

#[derive(Clone, Copy)]
struct Band {
    from: usize,
    to: usize,
    high: u32,
    low: u32,
}

struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
    held: u32,
    count: u32,
    missing: u32,
}

#[derive(Default)]
struct Reader {
    width: usize,
    height: usize,
    is_gradual: bool,
    parts: Vec<Part>,
    scales: Vec<[u16; 64]>,
    steady: [Codes; 4],
    lively: [Codes; 4],
    pause: usize,
    transform: Option<u8>,
    turn: u8,
    scans: usize,
}

impl Codes {
    fn read(body: &[u8]) -> Option<(Self, &[u8])> {
        let (counts, rest) = body.split_first_chunk::<16>()?;
        let total = counts.iter().map(|&count| usize::from(count)).sum();
        let (symbols, rest) = rest.split_at_checked(total)?;
        let mut symbols = symbols.iter();
        let mut table = Vec::with_capacity(1 << LONGEST_CODE);
        for (length, &count) in (1_u8..).zip(counts) {
            for &symbol in symbols.by_ref().take(usize::from(count)) {
                let end = table.len() + (1 << (LONGEST_CODE - u32::from(length)));
                if end > 1 << LONGEST_CODE {
                    return None;
                }
                table.resize(end, (symbol, length));
            }
        }
        table.resize(1 << LONGEST_CODE, (0, 0));
        Some((Self(table), rest))
    }
}

impl Bits<'_> {
    fn fill(&mut self) {
        while self.count <= 24 {
            let byte = match self.bytes.get(self.at..) {
                Some([0xFF, 0, ..]) => {
                    self.at += 2;
                    0xFF
                }
                Some([0xFF, ..] | []) | None => {
                    self.missing += 8;
                    0
                }
                Some([byte, ..]) => {
                    self.at += 1;
                    *byte
                }
            };
            self.held |= u32::from(byte) << (24 - self.count);
            self.count += 8;
        }
    }

    const fn is_spent(&self) -> bool {
        self.missing > self.count
    }

    fn take(&mut self, count: u32) -> i32 {
        if count == 0 {
            return 0;
        }
        self.fill();
        let value = self.held >> (32 - count);
        self.held <<= count;
        self.count -= count;
        i32::try_from(value).unwrap_or(0)
    }

    fn is_set(&mut self) -> bool {
        self.take(1) == 1
    }

    fn symbol(&mut self, codes: &Codes) -> Option<u8> {
        self.fill();
        let place = usize::try_from(self.held >> (32 - LONGEST_CODE)).ok()?;
        let &(symbol, length) = codes.0.get(place).filter(|(_, length)| *length > 0)?;
        self.held <<= length;
        self.count -= u32::from(length);
        Some(symbol)
    }

    fn signed(&mut self, count: u32) -> i32 {
        if count == 0 {
            return 0;
        }
        let value = self.take(count);
        if value < 1 << (count - 1) {
            value - (1 << count) + 1
        } else {
            value
        }
    }

    fn restart(&mut self) {
        (self.held, self.count, self.missing) = (0, 0, 0);
        if let Some([0xFF, 0xD0..=0xD7, ..]) = self.bytes.get(self.at..) {
            self.at += 2;
        }
    }
}

fn small(value: i32) -> i16 {
    i16::try_from(value).unwrap_or(0)
}

fn entry(block: &mut Block, place: usize) -> Option<&mut i16> {
    block.get_mut(usize::from(*ZIGZAG.get(place)?))
}

fn read_whole(
    bits: &mut Bits,
    block: &mut Block,
    last: &mut i32,
    (steady, lively): (&Codes, &Codes),
) -> Option<()> {
    let size = u32::from(bits.symbol(steady)?).min(LONGEST_CODE);
    *last = last.saturating_add(bits.signed(size));
    *entry(block, 0)? = small(*last);
    let mut place = 1;
    while place < 64 {
        let symbol = bits.symbol(lively)?;
        let (skipped, size) = (usize::from(symbol >> 4), u32::from(symbol & 15));
        if size == 0 && skipped < 15 {
            break;
        }
        place += skipped;
        if size > 0 {
            *entry(block, place)? = small(bits.signed(size));
        }
        place += 1;
    }
    Some(())
}

fn read_first(
    bits: &mut Bits,
    block: &mut Block,
    codes: &Codes,
    band: Band,
    empty: &mut u32,
) -> Option<()> {
    if *empty > 0 {
        *empty -= 1;
        return Some(());
    }
    let mut place = band.from;
    while place <= band.to {
        let symbol = bits.symbol(codes)?;
        let (skipped, size) = (u32::from(symbol >> 4), u32::from(symbol & 15));
        if size == 0 && skipped < 15 {
            *empty = (1 << skipped) - 1 + u32::try_from(bits.take(skipped)).ok()?;
            break;
        }
        place += usize::try_from(skipped).ok()?;
        if size > 0 {
            *entry(block, place)? = small(bits.signed(size) << band.low);
        }
        place += 1;
    }
    Some(())
}

fn refine(bits: &mut Bits, value: &mut i16, step: i16) {
    if bits.is_set() && value.unsigned_abs() & step.unsigned_abs() == 0 {
        *value = value.saturating_add(if *value > 0 { step } else { -step });
    }
}

fn read_finer(
    bits: &mut Bits,
    block: &mut Block,
    codes: &Codes,
    band: Band,
    empty: &mut u32,
) -> Option<()> {
    let step = small(1 << band.low);
    let mut place = band.from;
    while *empty == 0 && place <= band.to {
        let symbol = bits.symbol(codes)?;
        let (mut skipped, size) = (u32::from(symbol >> 4), symbol & 15);
        let mut fresh = 0;
        if size == 0 && skipped < 15 {
            *empty = (1 << skipped) + u32::try_from(bits.take(skipped)).ok()?;
            break;
        }
        if size > 0 {
            fresh = if bits.is_set() { step } else { -step };
        }
        while place <= band.to {
            let value = entry(block, place)?;
            place += 1;
            if *value != 0 {
                refine(bits, value, step);
            } else if skipped == 0 {
                *value = fresh;
                break;
            } else {
                skipped -= 1;
            }
        }
    }
    if *empty > 0 {
        for place in place..=band.to {
            let value = entry(block, place)?;
            if *value != 0 {
                refine(bits, value, step);
            }
        }
        *empty -= 1;
    }
    Some(())
}

impl Reader {
    fn scale_tables(&mut self, mut body: &[u8]) -> Option<()> {
        while let Some((&head, mut rest)) = body.split_first() {
            let table = self.scales.get_mut(usize::from(head & 15))?;
            for place in ZIGZAG {
                let value = if head >> 4 == 0 {
                    let (&value, after) = rest.split_first()?;
                    rest = after;
                    u16::from(value)
                } else {
                    let (value, after) = rest.split_first_chunk()?;
                    rest = after;
                    u16::from_be_bytes(*value)
                };
                table[usize::from(place)] = value;
            }
            body = rest;
        }
        Some(())
    }

    fn code_tables(&mut self, mut body: &[u8]) -> Option<()> {
        while let Some((&head, rest)) = body.split_first() {
            let (codes, rest) = Codes::read(rest)?;
            let tables = if head >> 4 == 0 {
                &mut self.steady
            } else {
                &mut self.lively
            };
            *tables.get_mut(usize::from(head & 15))? = codes;
            body = rest;
        }
        Some(())
    }

    fn frame(&mut self, body: &[u8], limits: &PictureLimits) -> Result<(), PictureError> {
        let Some((&[depth, top, bottom, left, right, count], parts)) = body.split_first_chunk()
        else {
            return Err(PictureError::Damaged);
        };
        if depth != 8 || count == 4 {
            return Err(PictureError::Unusual);
        }
        self.height = usize::from(u16::from_be_bytes([top, bottom]));
        self.width = usize::from(u16::from_be_bytes([left, right]));
        let is_sound = self.width > 0 && self.height > 0 && matches!(count, 1 | 3);
        if !is_sound || !self.parts.is_empty() || parts.len() != usize::from(count) * 3 {
            return Err(PictureError::Damaged);
        }
        if self.width.max(self.height) > LARGEST_SIDE || self.width * self.height > MOST_PIXELS {
            return Err(PictureError::TooLarge);
        }
        for part in parts.as_chunks().0 {
            let &[id, sides, scale] = part;
            let (across, down) = (usize::from(sides >> 4), usize::from(sides & 15));
            if !matches!(across, 1 | 2 | 4) || !matches!(down, 1 | 2 | 4) || scale > 3 {
                return Err(PictureError::Damaged);
            }
            self.parts.push(Part {
                id,
                across,
                down,
                scale: usize::from(scale),
                wide: 0,
                blocks: Vec::new(),
                last: 0,
                steady: 0,
                lively: 0,
            });
        }
        if let [only] = &mut self.parts[..] {
            (only.across, only.down) = (1, 1);
        }
        let (across, down) = self.units();
        let blocks = |part: &Part| across * part.across * down * part.down;
        let blocks: usize = self.parts.iter().map(blocks).sum();
        if blocks * size_of::<Block>() > limits.work {
            return Err(PictureError::TooLarge);
        }
        for part in &mut self.parts {
            part.wide = across * part.across;
            part.blocks = vec![[0; 64]; part.wide * down * part.down];
        }
        Ok(())
    }

    fn most(&self) -> (usize, usize) {
        let across = self.parts.iter().map(|part| part.across).max();
        let down = self.parts.iter().map(|part| part.down).max();
        (across.unwrap_or(1), down.unwrap_or(1))
    }

    fn units(&self) -> (usize, usize) {
        let (across, down) = self.most();
        (
            self.width.div_ceil(8 * across),
            self.height.div_ceil(8 * down),
        )
    }

    fn choose(&mut self, body: &[u8]) -> Option<(Vec<usize>, Band)> {
        let (&count, rest) = body.split_first()?;
        let (chosen, rest) = rest.split_at_checked(usize::from(count) * 2)?;
        let &[from, to, steps] = rest else {
            return None;
        };
        let mut order = Vec::new();
        for pair in chosen.as_chunks().0 {
            let &[id, tables] = pair;
            let place = self.parts.iter().position(|part| part.id == id)?;
            let part = self.parts.get_mut(place)?;
            (part.steady, part.lively) = (usize::from(tables >> 4), usize::from(tables & 15));
            if order.contains(&place) || part.steady > 3 || part.lively > 3 {
                return None;
            }
            order.push(place);
        }
        let band = Band {
            from: usize::from(from),
            to: usize::from(to),
            high: u32::from(steps >> 4),
            low: u32::from(steps & 15),
        };
        let is_sound = if self.is_gradual {
            let is_steady = band.from == 0 && band.to == 0;
            let is_lively = band.from > 0 && band.from <= band.to && order.len() == 1;
            (is_steady || is_lively) && band.to < 64 && band.low < 14
        } else {
            true
        };
        (is_sound && !order.is_empty()).then_some((order, band))
    }

    fn scan(&mut self, body: &[u8], bytes: &[u8], at: usize) -> Option<usize> {
        self.scans += 1;
        let (order, band) = self.choose(body)?;
        if self.scans > MOST_SCANS {
            return None;
        }
        let units = self.units();
        let most = self.most();
        let mut bits = Bits {
            bytes,
            at,
            held: 0,
            count: 0,
            missing: 0,
        };
        let (wide, tall) = match order[..] {
            [only] => {
                let part = self.parts.get(only)?;
                (
                    (self.width * part.across).div_ceil(8 * most.0),
                    (self.height * part.down).div_ceil(8 * most.1),
                )
            }
            _ => units,
        };
        let mut empty = 0;
        for unit in 0..wide * tall {
            if unit % self.pause.max(1) == 0 {
                if self.pause > 0 && unit > 0 {
                    bits.restart();
                }
                if unit == 0 || self.pause > 0 {
                    empty = 0;
                    self.parts.iter_mut().for_each(|part| part.last = 0);
                }
            }
            let (column, row) = (unit % wide, unit / wide);
            for &place in &order {
                let part = self.parts.get_mut(place)?;
                let (across, down) = if order.len() == 1 {
                    (1, 1)
                } else {
                    (part.across, part.down)
                };
                for inner in 0..across * down {
                    let x = column * across + inner % across;
                    let y = row * down + inner / across;
                    let steady = &self.steady[part.steady];
                    let lively = &self.lively[part.lively];
                    let block = part.blocks.get_mut(y * part.wide + x)?;
                    if !self.is_gradual {
                        read_whole(&mut bits, block, &mut part.last, (steady, lively))?;
                    } else if band.from > 0 && band.high == 0 {
                        read_first(&mut bits, block, lively, band, &mut empty)?;
                    } else if band.from > 0 {
                        read_finer(&mut bits, block, lively, band, &mut empty)?;
                    } else if band.high == 0 {
                        let size = u32::from(bits.symbol(steady)?).min(LONGEST_CODE);
                        part.last = part.last.saturating_add(bits.signed(size));
                        block[0] = small(part.last.saturating_mul(1 << band.low));
                    } else if bits.is_set() {
                        block[0] |= small(1 << band.low);
                    }
                }
            }
            if bits.is_spent() {
                break;
            }
        }
        Some(bits.at)
    }

    fn picture(mut self, limits: &PictureLimits) -> Decoded {
        let shrink = limits.shrink(self.width, self.height);
        let (width, height) = (self.width.div_ceil(shrink), self.height.div_ceil(shrink));
        let waves = waves();
        let (across, down) = self.most();
        let mut planes: Vec<Vec<u8>> = Vec::new();
        for part in &mut self.parts {
            planes.push(part.plane(&self.scales[part.scale], &waves, shrink));
        }
        let keeps = match self.transform {
            Some(transform) => transform == 0,
            None => self.parts.iter().map(|part| part.id).eq(*b"RGB"),
        };
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let mut parts = self.parts.iter().zip(&planes).map(|(part, plane)| {
                    let (x, y) = (x * part.across / across, y * part.down / down);
                    plane
                        .get(y * part.wide * 8 / shrink + x)
                        .copied()
                        .unwrap_or(0)
                });
                let first = parts.next().unwrap_or(0);
                pixels.push(match (parts.next(), parts.next()) {
                    (Some(second), Some(third)) if keeps => [first, second, third, u8::MAX],
                    (Some(blue), Some(red)) => mixed(first, blue, red),
                    _ => [first, first, first, u8::MAX],
                });
            }
        }
        Decoded {
            width,
            height,
            pixels,
        }
    }
}

impl Part {
    fn plane(&mut self, scales: &[u16; 64], waves: &Waves, shrink: usize) -> Vec<u8> {
        let side = 8 / shrink;
        let stride = self.wide * side;
        let blocks = mem::take(&mut self.blocks);
        let mut plane = vec![0; blocks.len() * side * side];
        for (number, block) in blocks.iter().enumerate() {
            let start = number / self.wide * stride * side + number % self.wide * side;
            let shades = shrunk(shades(block, scales, waves), shrink);
            for (row, line) in shades.as_chunks::<8>().0.iter().take(side).enumerate() {
                let start = start + row * stride;
                if let (Some(target), Some(line)) =
                    (plane.get_mut(start..start + side), line.get(..side))
                {
                    target.copy_from_slice(line);
                }
            }
        }
        plane
    }
}

fn mixed(light: u8, blue: u8, red: u8) -> [u8; 4] {
    let (light, blue, red) = (
        i32::from(light),
        i32::from(blue) - 128,
        i32::from(red) - 128,
    );
    let shade = |change: i32| {
        let value = light + ((change + (1 << 15)) >> 16);
        u8::try_from(value.clamp(0, 255)).unwrap_or(0)
    };
    [
        shade(91_881 * red),
        shade(-22_554 * blue - 46_802 * red),
        shade(116_130 * blue),
        u8::MAX,
    ]
}

fn waves() -> Waves {
    let mut waves = [[0.0; 8]; 8];
    for (place, row) in waves.iter_mut().enumerate() {
        for (wave, value) in row.iter_mut().enumerate() {
            let turn = count_to_f32((2 * place + 1) * wave) * 11.25;
            *value = cosine(turn) * if wave == 0 { SHARPEST } else { 1.0 } * 0.5;
        }
    }
    waves
}

fn shades(block: &Block, steps: &[u16; 64], waves: &Waves) -> [u8; 64] {
    let grown = |place: usize| f32::from(block[place]) * f32::from(steps[place]);
    if block[1..].iter().all(|&value| value == 0) {
        return [shade(grown(0) * 0.125); 64];
    }
    let mut halfway = [0.0_f32; 64];
    for column in 0..8 {
        for wave in 0..8 {
            let value = grown(wave * 8 + column);
            if value.abs() > 0.0 {
                for (row, line) in waves.iter().enumerate() {
                    halfway[row * 8 + column] += value * line[wave];
                }
            }
        }
    }
    let mut shades = [0; 64];
    for (line, target) in halfway
        .as_chunks::<8>()
        .0
        .iter()
        .zip(shades.as_chunks_mut::<8>().0)
    {
        for (wave, shown) in waves.iter().zip(target) {
            let sum = line.iter().zip(wave).map(|(value, wave)| value * wave);
            *shown = shade(sum.sum());
        }
    }
    shades
}

fn shrunk(mut shades: [u8; 64], shrink: usize) -> [u8; 64] {
    let mut side = 8;
    while side * shrink > 8 {
        side /= 2;
        for y in 0..side {
            for x in 0..side {
                let at = |right: usize, lower: usize| {
                    u16::from(shades[(y * 2 + lower) * 8 + x * 2 + right])
                };
                let sum = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                shades[y * 8 + x] = u8::try_from((sum + 2) / 4).unwrap_or(u8::MAX);
            }
        }
    }
    shades
}

fn shade(value: f32) -> u8 {
    u8::try_from(round(value.clamp(-128.0, 127.0)) + 128).unwrap_or(u8::MAX)
}

fn orientation(body: &[u8]) -> Option<u8> {
    let tiff = body.strip_prefix(b"Exif\0\0")?;
    let is_little = tiff.starts_with(b"II");
    let short = |at: usize| {
        let bytes = tiff.get(at..)?.first_chunk::<2>()?;
        Some(if is_little {
            u16::from_le_bytes(*bytes)
        } else {
            u16::from_be_bytes(*bytes)
        })
    };
    let (high, low) = if is_little { (6, 4) } else { (4, 6) };
    let start = usize::from(short(high)?) << 16 | usize::from(short(low)?);
    let count = usize::from(short(start)?);
    let mut entries = (0..count).map(|number| start + 2 + number * 12);
    let found = entries.find(|&at| short(at) == Some(0x0112))?;
    u8::try_from(short(found + 8)?).ok()
}

fn turned(picture: Decoded, turn: u8) -> Decoded {
    let Decoded {
        width,
        height,
        pixels,
    } = picture;
    if !(2..=8).contains(&turn) {
        return Decoded {
            width,
            height,
            pixels,
        };
    }
    let (wide, tall) = if turn < 5 {
        (width, height)
    } else {
        (height, width)
    };
    let mut placed = Vec::with_capacity(pixels.len());
    for y in 0..tall {
        for x in 0..wide {
            let (x, y) = match turn {
                2 => (width - 1 - x, y),
                3 => (width - 1 - x, height - 1 - y),
                4 => (x, height - 1 - y),
                5 => (y, x),
                6 => (y, height - 1 - x),
                7 => (width - 1 - y, height - 1 - x),
                _ => (width - 1 - y, x),
            };
            placed.push(pixels.get(y * width + x).copied().unwrap_or_default());
        }
    }
    Decoded {
        width: wide,
        height: tall,
        pixels: placed,
    }
}

pub fn decode(file: &[u8], limits: &PictureLimits) -> Result<Decoded, PictureError> {
    let mut reader = Reader {
        scales: vec![[0; 64]; 4],
        ..Reader::default()
    };
    let mut at = 2;
    let damaged = PictureError::Damaged;
    while let Some(&[mark, kind]) = file.get(at..).and_then(|rest| rest.first_chunk()) {
        if mark != 0xFF || matches!(kind, 0 | 0xFF | 0xD0..=0xD8) {
            at += 1;
            continue;
        }
        if kind == 0xD9 {
            break;
        }
        let rest = file.get(at + 2..).ok_or(damaged)?;
        let Some((length, _)) = rest.split_first_chunk() else {
            break;
        };
        let length = usize::from(u16::from_be_bytes(*length));
        let Some(body) = rest.get(2..length) else {
            break;
        };
        at += 2 + length;
        match kind {
            0xDB => reader.scale_tables(body).ok_or(damaged)?,
            0xC4 => reader.code_tables(body).ok_or(damaged)?,
            0xC0..=0xC2 => {
                reader.is_gradual = kind == 0xC2;
                reader.frame(body, limits)?;
            }
            0xC3 | 0xC5..=0xCF => return Err(PictureError::Unusual),
            0xDD => {
                let pause = body.first_chunk().ok_or(damaged)?;
                reader.pause = usize::from(u16::from_be_bytes(*pause));
            }
            0xDA => match reader.scan(body, file, at) {
                Some(after) => at = after,
                None if reader.scans > 1 => break,
                None => return Err(damaged),
            },
            0xE1 if reader.turn == 0 => reader.turn = orientation(body).unwrap_or(0),
            0xEE if body.starts_with(b"Adobe") => reader.transform = body.get(11).copied(),
            _ => {}
        }
    }
    if reader.scans == 0 || reader.parts.is_empty() {
        return Err(damaged);
    }
    let turn = reader.turn;
    Ok(turned(reader.picture(limits), turn))
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::{PictureError, PictureLimits};

    fn decode(file: &[u8]) -> Result<super::Decoded, PictureError> {
        super::decode(file, &PictureLimits::NONE)
    }

    const HALVED: [u8; 394] = [
        255, 216, 255, 224, 0, 16, 74, 70, 73, 70, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0, 255, 219, 0, 67,
        0, 6, 4, 5, 6, 5, 4, 6, 6, 5, 6, 7, 7, 6, 8, 10, 16, 10, 10, 9, 9, 10, 20, 14, 15, 12, 16,
        23, 20, 24, 24, 23, 20, 22, 22, 26, 29, 37, 31, 26, 27, 35, 28, 22, 22, 32, 44, 32, 35, 38,
        39, 41, 42, 41, 25, 31, 45, 48, 45, 40, 48, 37, 40, 41, 40, 255, 219, 0, 67, 1, 7, 7, 7,
        10, 8, 10, 19, 10, 10, 19, 40, 26, 22, 26, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40,
        40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40,
        40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 255, 192, 0, 17, 8, 0, 16, 0,
        24, 3, 1, 34, 0, 2, 17, 1, 3, 17, 1, 255, 196, 0, 24, 0, 0, 3, 1, 1, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 6, 7, 3, 5, 255, 196, 0, 31, 16, 0, 2, 1, 2, 7, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 97, 65, 5, 161, 7, 67, 69, 130, 131, 193, 195, 255, 196, 0, 22, 1, 1, 1, 1, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 2, 7, 255, 196, 0, 39, 17, 0, 1, 1, 4, 9, 5, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 17, 1, 0, 2, 4, 18, 3, 5, 6, 19, 21, 33, 49, 81, 225, 22, 98, 99,
        161, 162, 255, 221, 0, 4, 0, 1, 255, 218, 0, 12, 3, 1, 0, 2, 17, 3, 17, 0, 63, 0, 82, 133,
        99, 169, 68, 206, 219, 216, 168, 202, 166, 6, 235, 124, 30, 133, 215, 214, 115, 9, 128,
        164, 141, 189, 154, 81, 144, 4, 188, 137, 169, 93, 246, 101, 171, 59, 69, 142, 195, 61, 87,
        93, 201, 56, 204, 144, 21, 30, 208, 38, 195, 86, 255, 208, 201, 129, 105, 151, 112, 51,
        204, 95, 179, 223, 12, 87, 74, 121, 190, 121, 111, 255, 217,
    ];
    const GRADUAL: [u8; 631] = [
        255, 216, 255, 224, 0, 16, 74, 70, 73, 70, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0, 255, 225, 0, 34,
        69, 120, 105, 102, 0, 0, 77, 77, 0, 42, 0, 0, 0, 8, 0, 1, 1, 18, 0, 3, 0, 0, 0, 1, 0, 6, 0,
        0, 0, 0, 0, 0, 255, 219, 0, 67, 0, 6, 4, 5, 6, 5, 4, 6, 6, 5, 6, 7, 7, 6, 8, 10, 16, 10,
        10, 9, 9, 10, 20, 14, 15, 12, 16, 23, 20, 24, 24, 23, 20, 22, 22, 26, 29, 37, 31, 26, 27,
        35, 28, 22, 22, 32, 44, 32, 35, 38, 39, 41, 42, 41, 25, 31, 45, 48, 45, 40, 48, 37, 40, 41,
        40, 255, 219, 0, 67, 1, 7, 7, 7, 10, 8, 10, 19, 10, 10, 19, 40, 26, 22, 26, 40, 40, 40, 40,
        40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40,
        40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40,
        255, 194, 0, 17, 8, 0, 16, 0, 24, 3, 1, 17, 0, 2, 17, 1, 3, 17, 1, 255, 196, 0, 22, 0, 0,
        3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 5, 6, 255, 196, 0, 24, 1, 1, 0, 3, 1, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 2, 4, 5, 7, 255, 218, 0, 12, 3, 1, 0, 2, 16, 3, 16, 0, 0,
        1, 81, 156, 204, 168, 148, 42, 37, 16, 116, 13, 74, 162, 87, 170, 137, 94, 255, 196, 0, 23,
        16, 0, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 16, 5, 255, 218, 0, 8, 1, 1, 0,
        1, 5, 2, 19, 112, 231, 255, 196, 0, 27, 17, 0, 1, 4, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        16, 0, 4, 6, 65, 67, 129, 193, 255, 218, 0, 8, 1, 3, 1, 1, 63, 1, 82, 124, 91, 225, 103,
        99, 255, 196, 0, 26, 17, 0, 1, 5, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16, 0, 1, 6, 67,
        129, 193, 255, 218, 0, 8, 1, 2, 1, 1, 63, 1, 78, 101, 21, 111, 7, 255, 196, 0, 25, 16, 0,
        1, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 16, 0, 1, 3, 129, 193, 255, 218, 0, 8, 1, 1,
        0, 6, 63, 2, 78, 102, 173, 31, 255, 196, 0, 22, 16, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 32, 193, 255, 218, 0, 8, 1, 1, 0, 1, 63, 33, 38, 189, 255, 218, 0, 12, 3, 1, 0,
        2, 0, 3, 0, 0, 0, 16, 183, 132, 191, 255, 196, 0, 22, 17, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 193, 16, 32, 255, 218, 0, 8, 1, 3, 1, 1, 63, 16, 193, 155, 63, 255, 196, 0,
        20, 17, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32, 255, 218, 0, 8, 1, 2, 1, 1, 63,
        16, 91, 255, 196, 0, 26, 16, 0, 2, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 97, 65,
        161, 16, 129, 240, 255, 218, 0, 8, 1, 1, 0, 1, 63, 16, 133, 71, 77, 140, 120, 105, 118,
        127, 255, 217,
    ];
    const GRAY: [u8; 191] = [
        255, 216, 255, 224, 0, 16, 74, 70, 73, 70, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0, 255, 219, 0, 67,
        0, 6, 4, 5, 6, 5, 4, 6, 6, 5, 6, 7, 7, 6, 8, 10, 16, 10, 10, 9, 9, 10, 20, 14, 15, 12, 16,
        23, 20, 24, 24, 23, 20, 22, 22, 26, 29, 37, 31, 26, 27, 35, 28, 22, 22, 32, 44, 32, 35, 38,
        39, 41, 42, 41, 25, 31, 45, 48, 45, 40, 48, 37, 40, 41, 40, 255, 192, 0, 11, 8, 0, 16, 0,
        24, 1, 1, 17, 0, 255, 196, 0, 22, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5, 6,
        7, 255, 196, 0, 31, 16, 0, 2, 1, 2, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 97, 65, 5, 161,
        7, 67, 69, 130, 131, 193, 195, 255, 218, 0, 8, 1, 1, 0, 0, 63, 0, 82, 133, 96, 165, 19, 59,
        111, 97, 70, 32, 50, 169, 129, 186, 223, 7, 161, 84, 151, 115, 255, 217,
    ];

    const RED: [u8; 3] = [220, 40, 40];
    const GREEN: [u8; 3] = [40, 180, 60];
    const BLUE: [u8; 3] = [40, 70, 210];
    const YELLOW: [u8; 3] = [235, 215, 60];

    fn check(file: &[u8], size: (usize, usize), corners: [[u8; 3]; 4], expected: u64) {
        let photo = decode(file).expect("photo");
        assert_eq!((photo.width, photo.height), size);
        assert_eq!(photo.pixels.len(), size.0 * size.1);
        let print = photo
            .pixels
            .iter()
            .flatten()
            .fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3)
            });
        assert_eq!(print, expected, "{print:#X}");
        let places = [(1, 1), (3, 1), (1, 3), (3, 3)];
        for ((across, down), corner) in places.into_iter().zip(corners) {
            let place = size.1 * down / 4 * size.0 + size.0 * across / 4;
            let [red, green, blue, alpha] = photo.pixels[place];
            let apart = [red, green, blue]
                .iter()
                .zip(corner)
                .map(|(shown, expected)| shown.abs_diff(expected))
                .max();
            assert!(
                apart < Some(20) && alpha == 255,
                "{place}: {red} {green} {blue}"
            );
        }
    }

    #[test]
    fn photos_open_with_their_colours() {
        check(
            &HALVED,
            (24, 16),
            [RED, GREEN, BLUE, YELLOW],
            0x976C_3C82_2413_3F73,
        );
        check(
            &GRADUAL,
            (16, 24),
            [BLUE, RED, YELLOW, GREEN],
            0xE386_2123_0A15_E045,
        );
        check(
            &GRAY,
            (24, 16),
            [[94; 3], [124; 3], [77; 3], [203; 3]],
            0x66AE_6728_A768_53B5,
        );
    }

    #[test]
    fn damaged_photos_are_refused_or_opened_but_never_crash() {
        for file in [&HALVED[..], &GRADUAL, &GRAY] {
            let mut opened = 0;
            for place in 0..file.len() {
                for bit in 0..8 {
                    let mut damaged: Vec<u8> = file.to_vec();
                    damaged[place] ^= 1 << bit;
                    if let Ok(photo) = decode(&damaged) {
                        assert_eq!(photo.pixels.len(), photo.width * photo.height);
                        opened += 1;
                    }
                }
                drop(decode(&file[..place]));
            }
            assert!(opened > 0);
        }
    }

    #[test]
    fn photos_this_phone_cannot_show_are_named() {
        let frame = GRAY
            .windows(2)
            .position(|mark| mark == [0xFF, 0xC0])
            .expect("frame");
        let changed = |place: usize, value: u8| {
            let mut file = GRAY.to_vec();
            file[frame + place] = value;
            decode(&file).err()
        };
        assert_eq!(changed(1, 0xC9), Some(PictureError::Unusual));
        assert_eq!(changed(4, 12), Some(PictureError::Unusual));
        assert_eq!(changed(9, 4), Some(PictureError::Unusual));
        assert_eq!(changed(5, 0x80), Some(PictureError::TooLarge));
        assert_eq!(changed(9, 2), Some(PictureError::Damaged));
    }

    #[test]
    fn a_shrunk_photo_keeps_its_colours() {
        for (file, size, corners) in [
            (&HALVED[..], (12, 8), [RED, GREEN, BLUE, YELLOW]),
            (&GRADUAL, (8, 12), [BLUE, RED, YELLOW, GREEN]),
        ] {
            let limits = PictureLimits {
                side: 12,
                ..PictureLimits::NONE
            };
            let photo = super::decode(file, &limits).expect("photo");
            assert_eq!((photo.width, photo.height), size);
            assert_eq!(photo.pixels.len(), size.0 * size.1);
            for (place, corner) in corners.into_iter().enumerate() {
                let (right, lower) = (place % 2 * 2 + 1, place / 2 * 2 + 1);
                let pixel = photo.pixels[size.1 * lower / 4 * size.0 + size.0 * right / 4];
                let is_close = pixel
                    .iter()
                    .zip(corner)
                    .all(|(shown, expected)| shown.abs_diff(expected) < 20);
                assert!(is_close, "{pixel:?} {corner:?}");
            }
            let limits = PictureLimits {
                work: 128,
                ..PictureLimits::NONE
            };
            let refused = super::decode(file, &limits).err();
            assert_eq!(refused, Some(PictureError::TooLarge));
        }
    }
}
