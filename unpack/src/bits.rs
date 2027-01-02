use alloc::vec;
use alloc::vec::Vec;

const LONGEST: usize = 15;
const QUICK: usize = 9;

pub struct Bits<'b> {
    bytes: &'b [u8],
    held: u64,
    count: u32,
}

pub struct Codes {
    counts: [u16; LONGEST + 1],
    symbols: Vec<u16>,
    quick: Vec<(u16, u8)>,
    width: usize,
}

fn index(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

impl<'b> Bits<'b> {
    pub const fn new(bytes: &'b [u8]) -> Self {
        Self {
            bytes,
            held: 0,
            count: 0,
        }
    }

    fn fill(&mut self) {
        while self.count <= 56
            && let Some((first, rest)) = self.bytes.split_first()
        {
            self.held |= u64::from(*first) << self.count;
            self.count += 8;
            self.bytes = rest;
        }
    }

    pub fn peek(&mut self, count: usize) -> usize {
        if self.count < 32 {
            self.fill();
        }
        index(self.held & ((1 << count) - 1))
    }

    pub fn skip(&mut self, count: usize) -> Option<()> {
        let count = u32::try_from(count).ok()?;
        self.count = self.count.checked_sub(count)?;
        self.held >>= count;
        Some(())
    }

    pub fn take(&mut self, count: usize) -> Option<usize> {
        let value = self.peek(count);
        self.skip(count)?;
        Some(value)
    }

    pub fn flag(&mut self) -> Option<bool> {
        Some(self.take(1)? == 1)
    }

    pub fn align(&mut self) -> Option<()> {
        let odd = self.count % 8;
        let value = self.take(usize::try_from(odd).ok()?)?;
        (value == 0).then_some(())
    }

    pub fn whole(&mut self, count: usize) -> Option<&'b [u8]> {
        let held = usize::try_from(self.count / 8).ok()?;
        debug_assert_eq!(held, 0);
        let (found, rest) = self.bytes.split_at_checked(count)?;
        self.bytes = rest;
        Some(found)
    }

    pub fn copy(&mut self, mut count: usize, out: &mut Vec<u8>) -> Option<()> {
        while self.count >= 8 && count > 0 {
            out.push(u8::try_from(self.take(8)?).ok()?);
            count -= 1;
        }
        if count > 0 {
            out.extend_from_slice(self.whole(count)?);
        }
        Some(())
    }

    pub fn symbol(&mut self, codes: &Codes) -> Option<usize> {
        let ahead = self.peek(LONGEST);
        let (symbol, length) = *codes.quick.get(ahead & ((1 << codes.width) - 1))?;
        if usize::from(length) <= QUICK {
            self.skip(length.into())?;
            return Some(symbol.into());
        }
        let (mut code, mut first, mut place) = (0, 0, 0);
        for (length, &count) in codes.counts.iter().enumerate().skip(1) {
            code |= ahead >> (length - 1) & 1;
            let count = usize::from(count);
            if code < first + count {
                self.skip(length)?;
                return codes
                    .symbols
                    .get(place + code - first)
                    .map(|&symbol| symbol.into());
            }
            place += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

impl Codes {
    pub fn one(symbol: u16) -> Self {
        Self {
            counts: [0; LONGEST + 1],
            symbols: Vec::new(),
            quick: vec![(symbol, 0)],
            width: 0,
        }
    }

    pub fn new(lengths: &[u8]) -> Option<Self> {
        let mut counts = [0_u16; LONGEST + 1];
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
        let mut starts = [0_usize; LONGEST + 2];
        for (length, &count) in counts.iter().enumerate() {
            *starts.get_mut(length + 1)? = starts.get(length)? + usize::from(count);
        }
        let mut symbols = vec![0; *starts.last()?];
        for (symbol, &length) in (0_u16..).zip(lengths).filter(|(_, length)| **length > 0) {
            let start = starts.get_mut(usize::from(length))?;
            *symbols.get_mut(*start)? = symbol;
            *start += 1;
        }
        let longest = counts.iter().rposition(|&count| count > 0).unwrap_or(0);
        let width = longest.min(QUICK);
        let mut codes = Self {
            counts,
            symbols,
            quick: vec![(0, u8::MAX); 1 << width],
            width,
        };
        codes.hurry()?;
        Some(codes)
    }

    fn hurry(&mut self) -> Option<()> {
        let (mut code, mut place) = (0_usize, 0);
        for length in 1..=self.width {
            code <<= 1;
            for _ in 0..*self.counts.get(length)? {
                let symbol = *self.symbols.get(place)?;
                let start = code.reverse_bits() >> (usize::BITS as usize - length);
                let slots = self.quick.iter_mut().skip(start).step_by(1 << length);
                let length = u8::try_from(length).ok()?;
                slots.for_each(|slot| *slot = (symbol, length));
                code += 1;
                place += 1;
            }
        }
        Some(())
    }
}

pub fn repeat<Item: Copy>(out: &mut Vec<Item>, distance: usize, length: usize) -> Option<()> {
    let start = out.len().checked_sub(distance)?;
    if distance == 0 {
        return None;
    }
    let mut left = length;
    while left > 0 {
        let count = left.min(out.len() - start);
        out.extend_from_within(start..start + count);
        left -= count;
    }
    Some(())
}
