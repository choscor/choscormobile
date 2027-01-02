use alloc::vec;
use alloc::vec::Vec;

use crate::bits::{Bits, Codes, repeat};
use crate::words::Words;

const INSERTS: [(usize, usize); 24] = [
    (0, 0),
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 1),
    (8, 1),
    (10, 2),
    (14, 2),
    (18, 3),
    (26, 3),
    (34, 4),
    (50, 4),
    (66, 5),
    (98, 5),
    (130, 6),
    (194, 7),
    (322, 8),
    (578, 9),
    (1090, 10),
    (2114, 12),
    (6210, 14),
    (22594, 24),
];
const COPIES: [(usize, usize); 24] = [
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 1),
    (12, 1),
    (14, 2),
    (18, 2),
    (22, 3),
    (30, 3),
    (38, 4),
    (54, 4),
    (70, 5),
    (102, 5),
    (134, 6),
    (198, 7),
    (326, 8),
    (582, 9),
    (1094, 10),
    (2118, 24),
];
const BLOCKS: [(usize, usize); 26] = [
    (1, 2),
    (5, 2),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 3),
    (41, 3),
    (49, 4),
    (65, 4),
    (81, 4),
    (97, 4),
    (113, 5),
    (145, 5),
    (177, 5),
    (209, 5),
    (241, 6),
    (305, 6),
    (369, 7),
    (497, 8),
    (753, 9),
    (1265, 10),
    (2289, 11),
    (4337, 12),
    (8433, 13),
    (16625, 24),
];
const CELLS: [(usize, usize); 11] = [
    (0, 0),
    (0, 8),
    (0, 0),
    (0, 8),
    (8, 0),
    (8, 8),
    (0, 16),
    (16, 0),
    (8, 16),
    (16, 8),
    (16, 16),
];
const CODE_ORDER: [usize; 18] = [1, 2, 3, 4, 0, 5, 17, 6, 16, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const CODE_LENGTHS: [(u8, usize); 16] = [
    (0, 2),
    (4, 2),
    (3, 2),
    (2, 3),
    (0, 2),
    (4, 2),
    (3, 2),
    (1, 4),
    (0, 2),
    (4, 2),
    (3, 2),
    (2, 3),
    (0, 2),
    (4, 2),
    (3, 2),
    (5, 4),
];
const LAST: [u8; 128] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 4, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    8, 12, 16, 12, 12, 20, 12, 16, 24, 28, 12, 12, 32, 12, 36, 12, 44, 44, 44, 44, 44, 44, 44, 44,
    44, 44, 32, 32, 24, 40, 28, 12, 12, 48, 52, 52, 52, 48, 52, 52, 52, 48, 52, 52, 52, 52, 52, 48,
    52, 52, 52, 52, 52, 48, 52, 52, 52, 52, 52, 24, 12, 28, 12, 12, 12, 56, 60, 60, 60, 56, 60, 60,
    60, 56, 60, 60, 60, 60, 60, 56, 60, 60, 60, 60, 60, 56, 60, 60, 60, 60, 60, 24, 12, 28, 12, 0,
];
const NEARBY: [isize; 6] = [-1, 1, -2, 2, -3, 3];
const MOST_EMPTY_WORDS: u32 = 1 << 16;

struct Kind {
    count: usize,
    types: Codes,
    lengths: Codes,
    left: usize,
    now: usize,
    before: usize,
}

struct Block {
    size: usize,
    literals: Kind,
    commands: Kind,
    distances: Kind,
    tail: usize,
    direct: usize,
    modes: Vec<usize>,
    literal_map: Vec<u8>,
    distance_map: Vec<u8>,
    literal_codes: Vec<Codes>,
    command_codes: Vec<Codes>,
    distance_codes: Vec<Codes>,
}

struct Unpacker<'b> {
    bits: Bits<'b>,
    out: Vec<u8>,
    most: usize,
    window: usize,
    recent: [usize; 4],
    words: Words,
    empty: u32,
}

fn coded(bits: &mut Bits<'_>, table: &[(usize, usize)], code: usize) -> Option<usize> {
    let &(base, extra) = table.get(code)?;
    Some(base + bits.take(extra)?)
}

fn count(bits: &mut Bits<'_>) -> Option<usize> {
    if !bits.flag()? {
        return Some(1);
    }
    let extra = bits.take(3)?;
    Some((1 << extra) + 1 + bits.take(extra)?)
}

fn codes(bits: &mut Bits<'_>, size: usize) -> Option<Codes> {
    let skipped = bits.take(2)?;
    if skipped == 1 {
        return few_codes(bits, size);
    }
    let mut lengths = [0_u8; 18];
    let (mut space, mut found) = (32_i32, 0);
    for &place in CODE_ORDER.iter().skip(skipped) {
        let (length, used) = *CODE_LENGTHS.get(bits.peek(4))?;
        bits.skip(used)?;
        *lengths.get_mut(place)? = length;
        if length > 0 {
            space -= 32 >> length;
            found += 1;
            if space <= 0 {
                break;
            }
        }
    }
    if space != 0 && found != 1 {
        return None;
    }
    let inner = if found == 1 {
        let only = lengths.iter().position(|length| *length > 0)?;
        Codes::one(u16::try_from(only).ok()?)
    } else {
        Codes::new(&lengths)?
    };
    let mut lengths = Vec::with_capacity(size);
    let mut space = 1 << 15;
    let (mut last, mut again) = (8_u8, (0, 0));
    while lengths.len() < size && space > 0 {
        let symbol = bits.symbol(&inner)?;
        if let Some(extra) = symbol.checked_sub(14).filter(|extra| *extra >= 2) {
            let before = if again.0 == symbol { again.1 } else { 0 };
            let base = if before > 0 { (before - 2) << extra } else { 0 };
            let whole = base + bits.take(extra)? + 3;
            again = (symbol, whole);
            let value = if symbol == 16 { last } else { 0 };
            let more = whole - before;
            if more > size - lengths.len() {
                return None;
            }
            lengths.extend(core::iter::repeat_n(value, more));
            if value > 0 {
                space -= i32::try_from(more).ok()? << (15 - value);
            }
        } else {
            let length = u8::try_from(symbol).ok()?;
            lengths.push(length);
            again = (0, 0);
            if length > 0 {
                last = length;
                space -= 1 << (15 - length);
            }
        }
    }
    (space == 0).then(|| Codes::new(&lengths))?
}

fn few_codes(bits: &mut Bits<'_>, size: usize) -> Option<Codes> {
    let wide = usize::try_from((size - 1).checked_ilog2().map_or(0, |bits| bits + 1)).ok()?;
    let count = bits.take(2)? + 1;
    let mut symbols = Vec::new();
    for _ in 0..count {
        let symbol = bits.take(wide)?;
        if symbol >= size || symbols.contains(&symbol) {
            return None;
        }
        symbols.push(symbol);
    }
    let shape: &[u8] = match count {
        1 => return Some(Codes::one(u16::try_from(*symbols.first()?).ok()?)),
        2 => &[1, 1],
        3 => &[1, 2, 2],
        _ if bits.flag()? => &[1, 2, 3, 3],
        _ => &[2, 2, 2, 2],
    };
    let mut lengths = vec![0; symbols.iter().max()? + 1];
    for (symbol, length) in symbols.iter().zip(shape) {
        *lengths.get_mut(*symbol)? = *length;
    }
    Codes::new(&lengths)
}

fn many_codes(bits: &mut Bits<'_>, count: usize, size: usize) -> Option<Vec<Codes>> {
    (0..count).map(|_| codes(bits, size)).collect()
}

fn map(bits: &mut Bits<'_>, size: usize) -> Option<(Vec<u8>, usize)> {
    let trees = count(bits)?;
    if trees == 1 {
        return Some((vec![0; size], 1));
    }
    let longest = if bits.flag()? { bits.take(4)? + 1 } else { 0 };
    let codes = codes(bits, trees + longest)?;
    let mut found = Vec::with_capacity(size);
    while found.len() < size {
        let symbol = bits.symbol(&codes)?;
        if symbol == 0 || symbol > longest {
            found.push(u8::try_from(symbol.saturating_sub(longest)).ok()?);
        } else {
            let zeros = (1 << symbol) + bits.take(symbol)?;
            if zeros > size - found.len() {
                return None;
            }
            found.extend(core::iter::repeat_n(0, zeros));
        }
    }
    if bits.flag()? {
        let mut order: Vec<u8> = (0..=u8::MAX).collect();
        for value in &mut found {
            let place = usize::from(*value);
            *value = *order.get(place)?;
            order.get_mut(..=place)?.rotate_right(1);
        }
    }
    Some((found, trees))
}

impl Kind {
    fn read(bits: &mut Bits<'_>) -> Option<Self> {
        let count = count(bits)?;
        let mut kind = Self {
            count,
            types: Codes::one(0),
            lengths: Codes::one(0),
            left: usize::MAX,
            now: 0,
            before: 1,
        };
        if count > 1 {
            kind.types = codes(bits, count + 2)?;
            kind.lengths = codes(bits, BLOCKS.len())?;
            let code = bits.symbol(&kind.lengths)?;
            kind.left = coded(bits, &BLOCKS, code)?;
        }
        Some(kind)
    }

    fn step(&mut self, bits: &mut Bits<'_>) -> Option<usize> {
        if self.left == 0 {
            let next = match bits.symbol(&self.types)? {
                0 => self.before,
                1 => (self.now + 1) % self.count,
                code => code - 2,
            };
            self.before = self.now;
            self.now = next;
            let code = bits.symbol(&self.lengths)?;
            self.left = coded(bits, &BLOCKS, code)?;
        }
        self.left -= 1;
        Some(self.now)
    }
}

impl Block {
    fn read(bits: &mut Bits<'_>, size: usize) -> Option<Self> {
        let literals = Kind::read(bits)?;
        let commands = Kind::read(bits)?;
        let distances = Kind::read(bits)?;
        let tail = bits.take(2)?;
        let direct = bits.take(4)? << tail;
        let modes: Option<Vec<usize>> = (0..literals.count).map(|_| bits.take(2)).collect();
        let (literal_map, literal_trees) = map(bits, literals.count * 64)?;
        let (distance_map, distance_trees) = map(bits, distances.count * 4)?;
        Some(Self {
            size,
            tail,
            direct,
            modes: modes?,
            literal_map,
            distance_map,
            literal_codes: many_codes(bits, literal_trees, 256)?,
            command_codes: many_codes(bits, commands.count, 704)?,
            distance_codes: many_codes(bits, distance_trees, 16 + direct + (48 << tail))?,
            literals,
            commands,
            distances,
        })
    }
}

const fn is_signed(byte: u8) -> usize {
    match byte {
        0 => 0,
        1..=15 => 1,
        16..=63 => 2,
        64..=127 => 3,
        128..=191 => 4,
        192..=239 => 5,
        240..=254 => 6,
        u8::MAX => 7,
    }
}

fn context(mode: usize, last: u8, earlier: u8) -> usize {
    match mode {
        0 => usize::from(last & 63),
        1 => usize::from(last >> 2),
        2 => {
            let first = match last {
                0..=127 => LAST.get(usize::from(last)).copied().unwrap_or(0),
                128..=191 => last & 1,
                _ => 2 + (last & 1),
            };
            let second = match earlier {
                b'a'..=b'z' => 3,
                b'0'..=b'9' | b'A'..=b'Z' | 224..=u8::MAX => 2,
                b'!'..=b'~' => 1,
                _ => 0,
            };
            usize::from(first | second)
        }
        _ => is_signed(last) * 8 + is_signed(earlier),
    }
}

impl Unpacker<'_> {
    fn run(mut self) -> Option<Vec<u8>> {
        self.window = self.window()?;
        loop {
            let is_last = self.bits.flag()?;
            if is_last && self.bits.flag()? {
                return Some(self.out);
            }
            let digits = match self.bits.take(2)? {
                3 => {
                    if is_last {
                        return None;
                    }
                    self.note()?;
                    continue;
                }
                digits => digits + 4,
            };
            let size = self.bits.take(digits * 4)? + 1;
            if size > self.most - self.out.len() {
                return None;
            }
            if !is_last && self.bits.flag()? {
                self.bits.align()?;
                self.bits.copy(size, &mut self.out)?;
                continue;
            }
            let block = Block::read(&mut self.bits, size)?;
            self.block(block)?;
            if is_last {
                return Some(self.out);
            }
        }
    }

    fn window(&mut self) -> Option<usize> {
        let bits = if self.bits.flag()? {
            match self.bits.take(3)? {
                0 => match self.bits.take(3)? {
                    0 => 17,
                    1 => return None,
                    more => 8 + more,
                },
                more => 17 + more,
            }
        } else {
            16
        };
        Some((1 << bits) - 16)
    }

    fn note(&mut self) -> Option<()> {
        if self.bits.flag()? {
            return None;
        }
        let bytes = self.bits.take(2)?;
        let size = if bytes == 0 {
            0
        } else {
            self.bits.take(bytes * 8)? + 1
        };
        self.bits.align()?;
        let mut skipped = Vec::new();
        self.bits.copy(size, &mut skipped)
    }

    fn block(&mut self, mut block: Block) -> Option<()> {
        let end = self.out.len() + block.size;
        while self.out.len() < end {
            let kind = block.commands.step(&mut self.bits)?;
            let symbol = self.bits.symbol(block.command_codes.get(kind)?)?;
            let &(insert, copy) = CELLS.get(symbol >> 6)?;
            let insert = coded(&mut self.bits, &INSERTS, insert + (symbol >> 3 & 7))?;
            let copy = coded(&mut self.bits, &COPIES, copy + (symbol & 7))?;
            if insert > end - self.out.len() {
                return None;
            }
            self.literals(&mut block, insert)?;
            if self.out.len() == end {
                break;
            }
            let farthest = self.window.min(self.out.len());
            let (distance, is_new) = if symbol < 128 {
                (self.recent[0], false)
            } else {
                self.distance(&mut block, copy)?
            };
            if distance <= farthest {
                if copy > end - self.out.len() {
                    return None;
                }
                repeat(&mut self.out, distance, copy)?;
                if is_new {
                    self.recent.rotate_right(1);
                    self.recent[0] = distance;
                }
            } else {
                let before = self.out.len();
                let place = distance - farthest - 1;
                self.words.write(copy, place, &mut self.out)?;
                if self.out.len() == before {
                    self.empty += 1;
                }
                if self.out.len() > end || self.empty > MOST_EMPTY_WORDS {
                    return None;
                }
            }
        }
        Some(())
    }

    fn literals(&mut self, block: &mut Block, count: usize) -> Option<()> {
        for _ in 0..count {
            let kind = block.literals.step(&mut self.bits)?;
            let mut before = self.out.iter().rev().copied();
            let last = before.next().unwrap_or(0);
            let context = context(*block.modes.get(kind)?, last, before.next().unwrap_or(0));
            let tree = *block.literal_map.get(kind * 64 + context)?;
            let codes = block.literal_codes.get(usize::from(tree))?;
            let byte = self.bits.symbol(codes)?;
            self.out.push(u8::try_from(byte).ok()?);
        }
        Some(())
    }

    fn distance(&mut self, block: &mut Block, copy: usize) -> Option<(usize, bool)> {
        let kind = block.distances.step(&mut self.bits)?;
        let context = copy.min(5) - 2;
        let tree = *block.distance_map.get(kind * 4 + context)?;
        let codes = block.distance_codes.get(usize::from(tree))?;
        let symbol = self.bits.symbol(codes)?;
        if let Some(near) = symbol.checked_sub(4).filter(|near| *near < 12) {
            let base = *self.recent.get(near / 6)?;
            let distance = base.checked_add_signed(*NEARBY.get(near % 6)?)?;
            return (distance > 0).then_some((distance, true));
        }
        if symbol < 4 {
            return Some((*self.recent.get(symbol)?, symbol > 0));
        }
        let symbol = symbol - 16;
        if symbol < block.direct {
            return Some((symbol + 1, true));
        }
        let rest = symbol - block.direct;
        let (high, low) = (rest >> block.tail, rest & ((1 << block.tail) - 1));
        let extra = 1 + (high >> 1);
        let base = ((2 + (high & 1)) << extra) - 4;
        let more = self.bits.take(extra)?;
        let distance = ((base + more) << block.tail) + low + block.direct + 1;
        Some((distance, true))
    }
}

pub fn brotli(bytes: &[u8], most: usize) -> Option<Vec<u8>> {
    let unpacker = Unpacker {
        bits: Bits::new(bytes),
        out: Vec::new(),
        most,
        window: 0,
        recent: [4, 11, 15, 16],
        words: Words::new(),
        empty: 0,
    };
    unpacker.run()
}
