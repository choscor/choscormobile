use alloc::vec;
use alloc::vec::Vec;

const LONGEST_CODE: usize = 15;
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

struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
    held: u32,
    count: u32,
}

struct Codes {
    counts: [u16; LONGEST_CODE + 1],
    symbols: Vec<u16>,
}

impl Bits<'_> {
    fn take(&mut self, count: u8) -> Option<usize> {
        let count = u32::from(count);
        while self.count < count {
            self.held |= u32::from(*self.bytes.get(self.at)?) << self.count;
            self.at += 1;
            self.count += 8;
        }
        let value = self.held & ((1 << count) - 1);
        self.held >>= count;
        self.count -= count;
        usize::try_from(value).ok()
    }

    fn symbol(&mut self, codes: &Codes) -> Option<usize> {
        let (mut code, mut first, mut index) = (0, 0, 0);
        for &count in codes.counts.iter().skip(1) {
            code |= self.take(1)?;
            let count = usize::from(count);
            if code < first + count {
                return codes
                    .symbols
                    .get(index + code - first)
                    .map(|&symbol| symbol.into());
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }

    fn whole_bytes(&mut self, count: usize) -> Option<&[u8]> {
        self.at -= usize::try_from(self.count / 8).ok()?;
        (self.held, self.count) = (0, 0);
        let bytes = self.bytes.get(self.at..self.at.checked_add(count)?)?;
        self.at += count;
        Some(bytes)
    }
}

impl Codes {
    fn new(lengths: &[u8]) -> Option<Self> {
        let mut counts = [0_u16; LONGEST_CODE + 1];
        for &length in lengths.iter().filter(|&&length| length > 0) {
            *counts.get_mut(usize::from(length))? += 1;
        }
        let mut left = 1_i32;
        for &count in counts.iter().skip(1) {
            left = left * 2 - i32::from(count);
            if left < 0 {
                return None;
            }
        }
        let mut symbols = Vec::new();
        for wanted in 1..=LONGEST_CODE {
            for (symbol, &length) in (0_u16..).zip(lengths) {
                if usize::from(length) == wanted {
                    symbols.push(symbol);
                }
            }
        }
        Some(Self { counts, symbols })
    }

    fn fixed() -> Option<(Self, Self)> {
        let mut lengths = [8; 288];
        lengths.get_mut(144..256)?.fill(9);
        lengths.get_mut(256..280)?.fill(7);
        Some((Self::new(&lengths)?, Self::new(&[5; 30])?))
    }

    fn sent(bits: &mut Bits<'_>) -> Option<(Self, Self)> {
        let letters = bits.take(5)? + 257;
        let distances = bits.take(5)? + 1;
        let count = bits.take(4)? + 4;
        let mut lengths = [0; 19];
        for &place in CODE_ORDER.iter().take(count) {
            *lengths.get_mut(place)? = u8::try_from(bits.take(3)?).ok()?;
        }
        let codes = Self::new(&lengths)?;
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
        Some((Self::new(letters)?, Self::new(rest.get(..distances)?)?))
    }
}

pub fn inflate(bytes: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut bits = Bits {
        bytes: bytes.get(2..)?,
        at: 0,
        held: 0,
        count: 0,
    };
    if bytes.first()? & 15 != 8 || bytes.get(1)? & 32 != 0 {
        return None;
    }
    let mut output = vec![0; size];
    let mut written = 0;
    loop {
        let is_last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => {
                let header = bits.whole_bytes(4)?;
                let count = u16::from_le_bytes([*header.first()?, *header.get(1)?]);
                let block = bits.whole_bytes(count.into())?;
                output
                    .get_mut(written..written + block.len())?
                    .copy_from_slice(block);
                written += block.len();
            }
            1 => written = unpack(&mut bits, &Codes::fixed()?, &mut output, written)?,
            2 => {
                let codes = Codes::sent(&mut bits)?;
                written = unpack(&mut bits, &codes, &mut output, written)?;
            }
            _ => return None,
        }
        if is_last {
            return (written == size).then_some(output);
        }
    }
}

fn unpack(
    bits: &mut Bits<'_>,
    (letters, distances): &(Codes, Codes),
    output: &mut [u8],
    mut written: usize,
) -> Option<usize> {
    loop {
        let symbol = bits.symbol(letters)?;
        if let Ok(byte) = u8::try_from(symbol) {
            *output.get_mut(written)? = byte;
            written += 1;
            continue;
        }
        if symbol == 256 {
            return Some(written);
        }
        let &(length, extra) = LENGTHS.get(symbol - 257)?;
        let length = usize::from(length) + bits.take(extra)?;
        let &(distance, extra) = DISTANCES.get(bits.symbol(distances)?)?;
        let start = written.checked_sub(usize::from(distance) + bits.take(extra)?)?;
        if written + length > output.len() {
            return None;
        }
        for place in start..start + length {
            *output.get_mut(written)? = *output.get(place)?;
            written += 1;
        }
    }
}
