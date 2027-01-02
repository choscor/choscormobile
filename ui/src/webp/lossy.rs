use alloc::vec;
use alloc::vec::Vec;

use super::edges::Filter;
use super::tables::{CHANGES, Chances, LIVELY, STEADY, USUAL, WAYS};

const ZIGZAG: [usize; 16] = [0, 1, 4, 8, 5, 2, 3, 6, 9, 12, 13, 10, 7, 11, 14, 15];
const BANDS: [usize; 17] = [0, 1, 2, 3, 6, 4, 5, 6, 6, 6, 6, 6, 6, 6, 6, 7, 0];
const LARGE: [(i32, &[u8]); 6] = [
    (5, &[159]),
    (7, &[165, 145]),
    (11, &[173, 148, 140]),
    (19, &[176, 155, 140, 135]),
    (35, &[180, 157, 141, 134, 130]),
    (67, &[254, 254, 243, 230, 196, 177, 153, 140, 133, 130, 129]),
];
const AVERAGE: u8 = 0;
const SLOPE: u8 = 1;
const DOWN: u8 = 2;
const ACROSS: u8 = 3;
const SLANTS: [[u8; 16]; 8] = [
    [
        13, 15, 17, 19, 13, 15, 17, 19, 13, 15, 17, 19, 13, 15, 17, 19,
    ],
    [9, 9, 9, 9, 7, 7, 7, 7, 5, 5, 5, 5, 3, 3, 3, 3],
    [11, 13, 15, 17, 9, 11, 13, 15, 7, 9, 11, 13, 5, 7, 9, 11],
    [10, 12, 14, 16, 11, 13, 15, 17, 9, 10, 12, 14, 7, 11, 13, 15],
    [
        15, 17, 19, 21, 17, 19, 21, 23, 19, 21, 23, 25, 21, 23, 25, 27,
    ],
    [
        12, 14, 16, 18, 15, 17, 19, 21, 14, 16, 18, 23, 17, 19, 21, 25,
    ],
    [8, 11, 13, 15, 6, 9, 8, 11, 4, 7, 6, 9, 2, 5, 4, 7],
    [6, 7, 4, 5, 4, 5, 2, 3, 2, 3, 0, 0, 0, 0, 0, 0],
];

pub struct Coder<'f> {
    bytes: &'f [u8],
    value: u64,
    count: u32,
    range: u32,
}

pub struct Plane {
    pub stride: usize,
    pub pixels: Vec<u8>,
}

#[derive(Clone, Copy, Default)]
struct Strength {
    fine: [i32; 2],
    coarse: [i32; 2],
    color: [i32; 2],
}

#[derive(Default)]
struct Segments {
    is_mapped: bool,
    chances: [u8; 3],
    is_absolute: bool,
    strengths: [i32; 4],
    levels: [i32; 4],
}

#[derive(Clone, Copy, Default)]
struct Near {
    ways: [u8; 4],
    filled: [bool; 9],
}

pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub planes: [Plane; 3],
}

impl<'f> Coder<'f> {
    const fn new(bytes: &'f [u8]) -> Self {
        Self {
            bytes,
            value: 0,
            count: 0,
            range: 255,
        }
    }

    fn flag(&mut self, chance: u8) -> bool {
        if self.count < 8 {
            while self.count <= 48 {
                let mut byte = 0;
                if let Some((first, rest)) = self.bytes.split_first() {
                    (byte, self.bytes) = (*first, rest);
                }
                self.value = self.value << 8 | u64::from(byte);
                self.count += 8;
            }
        }
        let split = 1 + (((self.range - 1) * u32::from(chance)) >> 8);
        let edge = u64::from(split) << (self.count - 8);
        let is_set = self.value >= edge;
        if is_set {
            self.value -= edge;
            self.range -= split;
        } else {
            self.range = split;
        }
        let shift = self.range.leading_zeros() - 24;
        self.range <<= shift;
        self.count -= shift;
        is_set
    }

    fn even(&mut self) -> bool {
        self.flag(128)
    }

    fn number(&mut self, bits: u32) -> i32 {
        (0..bits).fold(0, |value, _| value << 1 | i32::from(self.even()))
    }

    fn byte(&mut self) -> u8 {
        u8::try_from(self.number(8)).unwrap_or(0)
    }

    fn signed(&mut self, bits: u32) -> i32 {
        let value = self.number(bits);
        if self.even() { -value } else { value }
    }

    fn maybe(&mut self, bits: u32) -> i32 {
        if self.even() { self.signed(bits) } else { 0 }
    }

    fn way(&mut self, chances: &[u8; 9]) -> u8 {
        let mut go = |place: usize| self.flag(chances[place]);
        if !go(0) {
            AVERAGE
        } else if !go(1) {
            SLOPE
        } else if !go(2) {
            DOWN
        } else if !go(3) {
            match (go(4), ()) {
                (false, ()) => ACROSS,
                _ => 4 + u8::from(go(5)),
            }
        } else if !go(6) {
            6
        } else if !go(7) {
            7
        } else {
            8 + u8::from(go(8))
        }
    }

    fn large(&mut self, chances: &[u8; 11]) -> i32 {
        if !self.flag(chances[3]) {
            if !self.flag(chances[4]) {
                return 2;
            }
            return 3 + i32::from(self.flag(chances[5]));
        }
        let place = if !self.flag(chances[6]) {
            usize::from(self.flag(chances[7]))
        } else if self.flag(chances[8]) {
            4 + usize::from(self.flag(chances[10]))
        } else {
            2 + usize::from(self.flag(chances[9]))
        };
        let (base, more) = LARGE[place];
        more.iter().fold(0, |value, chance| {
            value << 1 | i32::from(self.flag(*chance))
        }) + base
    }

    fn waves(
        &mut self,
        chances: &[[[u8; 11]; 3]; 8],
        near: usize,
        start: usize,
        strength: [i32; 2],
        out: &mut [i32; 16],
    ) -> bool {
        let mut chance = &chances[BANDS[start]][near];
        let mut place = start;
        while place < 16 {
            if !self.flag(chance[0]) {
                return place > start;
            }
            while !self.flag(chance[1]) {
                place += 1;
                if place == 16 {
                    return true;
                }
                chance = &chances[BANDS[place]][0];
            }
            let value = if self.flag(chance[2]) {
                self.large(chance)
            } else {
                1
            };
            chance = &chances[BANDS[place + 1]][if value > 1 { 2 } else { 1 }];
            let value = if self.even() { -value } else { value };
            out[ZIGZAG[place]] = value * strength[usize::from(place > 0)];
            place += 1;
        }
        true
    }
}

impl Segments {
    fn read(&mut self, coder: &mut Coder<'_>) {
        self.is_mapped = coder.even();
        if coder.even() {
            self.is_absolute = coder.even();
            self.strengths = [0; 4].map(|_: i32| coder.maybe(7));
            self.levels = [0; 4].map(|_: i32| coder.maybe(6));
        }
        if self.is_mapped {
            self.chances = [0; 3].map(|_: u8| if coder.even() { coder.byte() } else { 255 });
        }
    }

    const fn of(&self, values: [i32; 4], segment: usize, base: i32) -> i32 {
        if self.is_absolute {
            values[segment]
        } else {
            base + values[segment]
        }
    }
}

impl Strength {
    fn read(base: i32, more: [i32; 5]) -> Self {
        let place = |more: i32| usize::try_from((base + more).clamp(0, 127)).unwrap_or(0);
        let steady = |more: i32| i32::from(STEADY[place(more)]);
        let lively = |more: i32| i32::from(LIVELY[place(more)]);
        Self {
            fine: [steady(more[0]), lively(0)],
            coarse: [steady(more[1]) * 2, (lively(more[2]) * 155 / 100).max(8)],
            color: [steady(more[3]).min(132), lively(more[4])],
        }
    }
}

impl Plane {
    fn new(width: usize, height: usize) -> Self {
        let stride = width + 1;
        let mut pixels = vec![127; stride * (height + 1)];
        for row in pixels.chunks_exact_mut(stride).skip(1) {
            row[0] = 129;
        }
        Self { stride, pixels }
    }

    fn square(&mut self, start: usize, side: usize, way: u8, [has_left, has_top]: [bool; 2]) {
        let stride = self.stride;
        let above = start - stride;
        let corner = i32::from(self.pixels[above - 1]);
        let mut level = 128;
        if way == AVERAGE && (has_left || has_top) {
            let (mut total, mut count) = (0, 0);
            if has_top {
                let row = &self.pixels[above..above + side];
                total += row.iter().map(|pixel| usize::from(*pixel)).sum::<usize>();
                count += side;
            }
            if has_left {
                let column = (0..side).map(|row| self.pixels[start + row * stride - 1]);
                total += column.map(usize::from).sum::<usize>();
                count += side;
            }
            level = u8::try_from((total + count / 2) / count).unwrap_or(128);
        }
        for row in 0..side {
            let begin = start + row * stride;
            let left = self.pixels[begin - 1];
            match way {
                DOWN => self.pixels.copy_within(above..above + side, begin),
                SLOPE => {
                    for column in 0..side {
                        let top = i32::from(self.pixels[above + column]);
                        self.pixels[begin + column] = clip(i32::from(left) + top - corner);
                    }
                }
                _ => {
                    let value = if way == ACROSS { left } else { level };
                    self.pixels[begin..begin + side].fill(value);
                }
            }
        }
    }

    fn small(&mut self, start: usize, way: u8, beyond: [u8; 4]) {
        let stride = self.stride;
        let above = start - stride;
        if way == SLOPE {
            return self.square(start, 4, SLOPE, [true; 2]);
        }
        let mut edge = [0; 15];
        for place in 0..4 {
            edge[4 - place] = self.pixels[start + place * stride - 1];
        }
        edge[0] = edge[1];
        edge[5..10].copy_from_slice(&self.pixels[above - 1..above + 4]);
        edge[10..14].copy_from_slice(&beyond);
        edge[14] = edge[13];
        let edge = edge.map(u32::from);
        let level = (edge[1..5].iter().sum::<u32>() + edge[6..10].iter().sum::<u32>() + 4) >> 3;
        for place in 0..16 {
            let value = if way == AVERAGE {
                level
            } else {
                let code = usize::from(SLANTS[usize::from(way) - 2][place]);
                let at = code / 2;
                if code % 2 == 0 {
                    (edge[at] + edge[at + 1] + 1) >> 1
                } else {
                    (edge[at - 1] + 2 * edge[at] + edge[at + 1] + 2) >> 2
                }
            };
            self.pixels[start + place / 4 * stride + place % 4] = u8::try_from(value).unwrap_or(0);
        }
    }

    fn add(&mut self, start: usize, waves: &[i32; 16]) {
        let more = |value: i32| ((value * 20091) >> 16) + value;
        let less = |value: i32| (value * 35468) >> 16;
        let turn = |values: [i32; 4]| {
            let narrow = |value: i32| value.clamp(-0x8000, 0x7FFF);
            let [first, second, third, fourth] = values.map(narrow);
            let (sum, rest) = (first + third, first - third);
            let low = less(second) - more(fourth);
            let high = more(second) + less(fourth);
            [sum + high, rest + low, rest - low, sum - high]
        };
        let mut half = [[0; 4]; 4];
        for (place, column) in half.iter_mut().enumerate() {
            *column = turn([0, 4, 8, 12].map(|row| waves[row + place]));
        }
        for row in 0..4 {
            let mut values = half.map(|column| column[row]);
            values[0] += 4;
            for (column, value) in turn(values).iter().enumerate() {
                let pixel = &mut self.pixels[start + row * self.stride + column];
                *pixel = clip(i32::from(*pixel) + (value >> 3));
            }
        }
    }
}

pub fn clip(value: i32) -> u8 {
    u8::try_from(value.clamp(0, 255)).unwrap_or(0)
}

fn spread(coarse: &[i32; 16], waves: &mut [[i32; 16]; 25]) {
    let turn = |[first, second, third, fourth]: [i32; 4]| {
        let (outer, inner) = (first + fourth, second + third);
        let (near, far) = (first - fourth, second - third);
        [outer + inner, near + far, outer - inner, near - far]
    };
    let mut half = [[0; 4]; 4];
    for (place, column) in half.iter_mut().enumerate() {
        *column = turn([0, 4, 8, 12].map(|row| coarse[row + place]));
    }
    for row in 0..4 {
        let mut values = half.map(|column| column[row]);
        values[0] += 3;
        for (column, value) in turn(values).iter().enumerate() {
            waves[row * 4 + column][0] = value >> 3;
        }
    }
}

struct Painter<'f> {
    segments: Segments,
    strengths: [Strength; 4],
    chances: Chances,
    skip: Option<u8>,
    filter: Filter,
    parts: Vec<Coder<'f>>,
    across: usize,
    frame: Frame,
}

pub fn frame(file: &[u8], most: usize) -> Option<Frame> {
    let (&[first, second, third, 0x9D, 1, 0x2A, a, b, c, d], rest) = file.split_first_chunk()?
    else {
        return None;
    };
    if first & 1 == 1 {
        return None;
    }
    let of = |low: u8, high: u8| usize::from(low) | usize::from(high & 0x3F) << 8;
    let (width, height) = (of(a, b), of(c, d));
    if width == 0 || height == 0 || width * height > most {
        return None;
    }
    let size = usize::from(first >> 5) | usize::from(second) << 3 | usize::from(third) << 11;
    let (head, mut rest) = rest.split_at(size.min(rest.len()));
    let mut coder = Coder::new(head);
    coder.number(2);
    let mut segments = Segments::default();
    if coder.even() {
        segments.read(&mut coder);
    } else {
        segments.levels = [0; 4];
    }
    let mut filter = Filter {
        is_simple: coder.even(),
        level: coder.number(6),
        sharpness: coder.number(3),
        ..Filter::default()
    };
    if coder.even() && coder.even() {
        let mut more = [0; 8];
        for value in &mut more {
            *value = coder.maybe(6);
        }
        (filter.whole, filter.small) = (more[0], more[4]);
    }
    let count = 1_usize << coder.number(2);
    let base = coder.number(7);
    let more = [0; 5].map(|_: i32| coder.maybe(4));
    let strengths = [0, 1, 2, 3]
        .map(|segment| Strength::read(segments.of(segments.strengths, segment, base), more));
    coder.even();
    let mut chances = USUAL;
    let updates = CHANGES.as_flattened().as_flattened().as_flattened();
    let all = chances.as_flattened_mut().as_flattened_mut();
    for (chance, change) in all.as_flattened_mut().iter_mut().zip(updates) {
        if coder.flag(*change) {
            *chance = coder.byte();
        }
    }
    let skip = coder.even().then(|| coder.byte());
    let (sizes, parts) = rest.split_at_checked(3 * (count - 1))?;
    rest = parts;
    let mut parts = Vec::new();
    for &[low, middle, high] in sizes.as_chunks().0 {
        let size = usize::from(low) | usize::from(middle) << 8 | usize::from(high) << 16;
        let (part, next) = rest.split_at(size.min(rest.len()));
        parts.push(Coder::new(part));
        rest = next;
    }
    parts.push(Coder::new(rest));
    let (across, down) = (width.div_ceil(16), height.div_ceil(16));
    let mut painter = Painter {
        segments,
        strengths,
        chances,
        skip,
        filter,
        parts,
        across,
        frame: Frame {
            width,
            height,
            planes: [16, 8, 8].map(|side| Plane::new(across * side, down * side)),
        },
    };
    let mut above = vec![Near::default(); across];
    for y in 0..down {
        let mut left = Near::default();
        for (x, above) in above.iter_mut().enumerate() {
            painter.block(&mut coder, [x, y], &mut left, above);
        }
    }
    let Painter {
        mut frame, filter, ..
    } = painter;
    filter.run(&mut frame.planes, across);
    Some(frame)
}

impl Painter<'_> {
    fn block(
        &mut self,
        coder: &mut Coder<'_>,
        [x, y]: [usize; 2],
        left: &mut Near,
        above: &mut Near,
    ) {
        let mut segment = 0;
        if self.segments.is_mapped {
            let [first, low, high] = self.segments.chances;
            segment = if coder.flag(first) {
                2 + usize::from(coder.flag(high))
            } else {
                usize::from(coder.flag(low))
            };
        }
        let is_skipped = self.skip.is_some_and(|chance| coder.flag(chance));
        let whole = coder.flag(145).then(|| match coder.flag(156) {
            true if coder.flag(128) => SLOPE,
            true => ACROSS,
            false if coder.flag(163) => DOWN,
            false => AVERAGE,
        });
        let mut ways = [0; 16];
        if let Some(way) = whole {
            (left.ways, above.ways) = ([way; 4], [way; 4]);
        } else {
            for (place, way) in ways.iter_mut().enumerate() {
                let (left, above) = (&mut left.ways[place / 4], &mut above.ways[place % 4]);
                *way = coder.way(&WAYS[usize::from(*above)][usize::from(*left)]);
                (*left, *above) = (*way, *way);
            }
        }
        let color = match coder.flag(142) {
            false => AVERAGE,
            true if !coder.flag(114) => DOWN,
            true if coder.flag(183) => SLOPE,
            true => ACROSS,
        };
        let mut waves = [[0; 16]; 25];
        let mut has_waves = false;
        if is_skipped {
            let coarse = [left.filled[8], above.filled[8]];
            (left.filled, above.filled) = ([false; 9], [false; 9]);
            if whole.is_none() {
                [left.filled[8], above.filled[8]] = coarse;
            }
        } else {
            has_waves = self.read([y, segment], whole.is_some(), left, above, &mut waves);
        }
        let base = self
            .segments
            .of(self.segments.levels, segment, self.filter.level);
        self.filter.plan(base, whole.is_none(), has_waves);
        let sides = [x > 0, y > 0];
        let plane = &mut self.frame.planes[0];
        let start = plane.stride * (y * 16 + 1) + x * 16 + 1;
        if let Some(way) = whole {
            plane.square(start, 16, way, sides);
        }
        let mut beyond = [127; 4];
        if y > 0 {
            let end = start - plane.stride + 16;
            beyond = if x + 1 < self.across {
                [0, 1, 2, 3].map(|place| plane.pixels[end + place])
            } else {
                [plane.pixels[end - 1]; 4]
            };
        }
        for (place, way) in ways.iter().enumerate() {
            let start = start + place / 4 * 4 * plane.stride + place % 4 * 4;
            if whole.is_none() {
                let end = start - plane.stride + 4;
                let beyond = if place % 4 == 3 {
                    beyond
                } else {
                    [0, 1, 2, 3].map(|place| plane.pixels[end + place])
                };
                plane.small(start, *way, beyond);
            }
            if has_waves {
                plane.add(start, &waves[place]);
            }
        }
        for (plane, waves) in self.frame.planes[1..]
            .iter_mut()
            .zip([16, 20])
            .map(|(plane, first)| (plane, &waves[first..first + 4]))
        {
            let start = plane.stride * (y * 8 + 1) + x * 8 + 1;
            plane.square(start, 8, color, sides);
            if has_waves {
                for (place, waves) in waves.iter().enumerate() {
                    plane.add(start + place / 2 * 4 * plane.stride + place % 2 * 4, waves);
                }
            }
        }
    }

    fn read(
        &mut self,
        [y, segment]: [usize; 2],
        is_whole: bool,
        left: &mut Near,
        above: &mut Near,
        waves: &mut [[i32; 16]; 25],
    ) -> bool {
        let count = self.parts.len();
        let coder = &mut self.parts[y % count];
        let strength = self.strengths[segment];
        let mut any = false;
        let mut get = |kind: usize, [row, column]: [usize; 2], first, strength, out: &mut _| {
            let (left, above) = (&mut left.filled[row], &mut above.filled[column]);
            let near = usize::from(*left) + usize::from(*above);
            let has = coder.waves(&self.chances[kind], near, first, strength, out);
            (*left, *above) = (has, has);
            any |= has;
        };
        let (mut kind, mut first) = (3, 0);
        if is_whole {
            let mut coarse = [0; 16];
            get(1, [8, 8], 0, strength.coarse, &mut coarse);
            spread(&coarse, waves);
            (kind, first) = (0, 1);
        }
        for (place, out) in waves.iter_mut().enumerate().take(24) {
            if place < 16 {
                get(kind, [place / 4, place % 4], first, strength.fine, out);
            } else {
                let (row, column) = (place / 2 % 2, place % 2);
                let side = 4 + (place - 16) / 4 * 2;
                get(2, [side + row, side + column], 0, strength.color, out);
            }
        }
        any
    }
}
