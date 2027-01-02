use alloc::borrow::ToOwned as _;
use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Letters {
    Narrow(Rc<[u8]>),
    Wide(Rc<[u16]>),
}

impl Letters {
    #[must_use]
    pub fn narrow(bytes: &[u8]) -> Self {
        Self::Narrow(bytes.into())
    }

    #[must_use]
    pub fn of_units(units: &[u16]) -> Self {
        if units.iter().all(|unit| *unit < 256) {
            Self::Narrow(units.iter().map(|unit| unit.to_le_bytes()[0]).collect())
        } else {
            Self::Wide(units.into())
        }
    }

    #[must_use]
    pub fn of(text: &str) -> Self {
        if text.is_ascii() {
            return Self::narrow(text.as_bytes());
        }
        Self::of_units(&text.encode_utf16().collect::<Vec<_>>())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Narrow(bytes) => bytes.len(),
            Self::Wide(units) => units.len(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[must_use]
    pub fn at(&self, place: usize) -> Option<u16> {
        match self {
            Self::Narrow(bytes) => bytes.get(place).map(|byte| u16::from(*byte)),
            Self::Wide(units) => units.get(place).copied(),
        }
    }

    #[must_use]
    pub fn letter_at(&self, place: usize) -> Option<(u32, usize)> {
        let first = self.at(place)?;
        if (0xD800..0xDC00).contains(&first)
            && let Some(second) = self.at(place + 1)
            && (0xDC00..0xE000).contains(&second)
        {
            let high = u32::from(first - 0xD800) << 10;
            return Some((0x10000 + high + u32::from(second - 0xDC00), 2));
        }
        Some((first.into(), 1))
    }

    pub fn units(&self) -> impl DoubleEndedIterator<Item = u16> + '_ {
        let (narrow, wide): (&[u8], &[u16]) = match self {
            Self::Narrow(bytes) => (bytes, &[]),
            Self::Wide(units) => (&[], units),
        };
        let narrow = narrow.iter().map(|byte| u16::from(*byte));
        narrow.chain(wide.iter().copied())
    }

    #[must_use]
    pub fn part(&self, range: Range<usize>) -> Self {
        match self {
            Self::Narrow(bytes) => Self::narrow(&bytes[range]),
            Self::Wide(units) => Self::of_units(&units[range]),
        }
    }

    #[must_use]
    pub fn find(&self, sought: &Self, from: usize) -> Option<usize> {
        let (length, size) = (self.len(), sought.len());
        if size == 0 {
            return (from <= length).then_some(from);
        }
        if from + size > length {
            return None;
        }
        match (self, sought) {
            (Self::Narrow(all), Self::Narrow(sought)) => find(&all[from..], sought),
            (Self::Wide(all), Self::Wide(sought)) => find(&all[from..], sought),
            (Self::Wide(all), Self::Narrow(sought)) => {
                let sought: Vec<u16> = sought.iter().map(|byte| u16::from(*byte)).collect();
                find(&all[from..], &sought)
            }
            (Self::Narrow(_), Self::Wide(_)) => None,
        }
        .map(|place| place + from)
    }

    #[must_use]
    pub fn find_last(&self, sought: &Self, most: usize) -> Option<usize> {
        let last = self.len().checked_sub(sought.len())?.min(most);
        (0..=last).rev().find(|place| self.has_at(sought, *place))
    }

    #[must_use]
    pub fn has_at(&self, sought: &Self, place: usize) -> bool {
        place + sought.len() <= self.len()
            && match (self, sought) {
                (Self::Narrow(all), Self::Narrow(sought)) => all[place..].starts_with(sought),
                (Self::Wide(all), Self::Wide(sought)) => all[place..].starts_with(sought),
                _ => (0..sought.len()).all(|step| self.at(place + step) == sought.at(step)),
            }
    }

    #[must_use]
    pub fn joined(&self, other: &Self) -> Self {
        let mut all = Builder::default();
        all.push(self);
        all.push(other);
        all.finish()
    }

    #[must_use]
    pub fn as_ascii(&self) -> Option<&str> {
        match self {
            Self::Narrow(bytes) if bytes.is_ascii() => str::from_utf8(bytes).ok(),
            _ => None,
        }
    }

    #[must_use]
    pub fn text(&self) -> String {
        if let Some(text) = self.as_ascii() {
            return text.to_owned();
        }
        char::decode_utf16(self.units())
            .map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    }

    #[must_use]
    pub fn index(&self) -> Option<u32> {
        let Self::Narrow(bytes) = self else {
            return None;
        };
        let is_plain = match &**bytes {
            [b'0'] => true,
            [b'1'..=b'9', rest @ ..] => rest.len() < 10 && rest.iter().all(u8::is_ascii_digit),
            _ => false,
        };
        if !is_plain {
            return None;
        }
        let add = |sum: u32, byte: &u8| sum.checked_mul(10)?.checked_add(u32::from(*byte - b'0'));
        let value = bytes.iter().try_fold(0, add)?;
        (value < u32::MAX).then_some(value)
    }

    #[must_use]
    pub fn hash(&self) -> u32 {
        self.units().fold(0x811C_9DC5, |hash, unit| {
            (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193)
        })
    }
}

impl PartialOrd for Letters {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Letters {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Narrow(one), Self::Narrow(two)) => one.cmp(two),
            (Self::Wide(one), Self::Wide(two)) => one.cmp(two),
            _ => self.units().cmp(other.units()),
        }
    }
}

fn find<Unit: PartialEq>(all: &[Unit], sought: &[Unit]) -> Option<usize> {
    let (first, rest) = sought.split_first()?;
    let last = all.len().checked_sub(sought.len())?;
    let mut place = 0;
    while place <= last {
        place += all[place..=last].iter().position(|unit| unit == first)?;
        if all[place + 1..].starts_with(rest) {
            return Some(place);
        }
        place += 1;
    }
    None
}

#[derive(Default)]
pub struct Builder {
    narrow: Vec<u8>,
    wide: Vec<u16>,
}

impl Builder {
    #[must_use]
    pub const fn len(&self) -> usize {
        self.narrow.len() + self.wide.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn cut(&mut self, length: usize) {
        self.narrow.truncate(length);
        self.wide.truncate(length);
    }

    fn widen(&mut self) {
        if self.wide.is_empty() {
            self.wide = self.narrow.drain(..).map(u16::from).collect();
        }
    }

    pub fn push_unit(&mut self, unit: u16) {
        match u8::try_from(unit) {
            Ok(byte) if self.wide.is_empty() => self.narrow.push(byte),
            _ => {
                self.widen();
                self.wide.push(unit);
            }
        }
    }

    pub fn push_letter(&mut self, letter: u32) {
        if let Ok(unit) = u16::try_from(letter) {
            self.push_unit(unit);
        } else {
            let rest = letter - 0x10000;
            let half = |bits: u32| u16::try_from(bits & 0x3FF).unwrap_or(0);
            self.push_unit(0xD800 | half(rest >> 10));
            self.push_unit(0xDC00 | half(rest));
        }
    }

    pub fn push_str(&mut self, text: &str) {
        if text.is_ascii() && self.wide.is_empty() {
            self.narrow.extend_from_slice(text.as_bytes());
        } else {
            for unit in text.encode_utf16() {
                self.push_unit(unit);
            }
        }
    }

    pub fn push(&mut self, letters: &Letters) {
        self.push_part(letters, 0..letters.len());
    }

    pub fn push_part(&mut self, letters: &Letters, range: Range<usize>) {
        match letters {
            Letters::Narrow(bytes) if self.wide.is_empty() => {
                self.narrow.extend_from_slice(&bytes[range]);
            }
            Letters::Narrow(bytes) => {
                self.wide
                    .extend(bytes[range].iter().map(|byte| u16::from(*byte)));
            }
            Letters::Wide(units) if !range.is_empty() => {
                self.widen();
                self.wide.extend_from_slice(&units[range]);
            }
            Letters::Wide(_) => {}
        }
    }

    #[must_use]
    pub fn finish(self) -> Letters {
        if self.wide.is_empty() {
            Letters::Narrow(self.narrow.into())
        } else {
            Letters::of_units(&self.wide)
        }
    }

    #[must_use]
    pub fn into_units(mut self) -> Box<[u16]> {
        self.widen();
        self.wide.into()
    }
}
