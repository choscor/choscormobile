use crate::alphabet::{Septets, octets_for, read_septet, write_septet};
use crate::body::Body;
use crate::coding::Coding;
use crate::reader::Reader;
use crate::text::characters;
use crate::vietnam;
use crate::writer::Writer;
use core::fmt;

pub const MOST_DIGITS: usize = 20;
const MOST_OCTETS: usize = MOST_DIGITS / 2;
const MOST_NAME: usize = 11;
const SYMBOLS: [char; 15] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '*', '#', 'a', 'b', 'c',
];
const FILLER: u8 = 0xF;
const KIND: u8 = 0x70;
const INTERNATIONAL: u8 = 0x10;
const NAME: u8 = 0x50;
const LOCAL_NUMBER: u8 = 0x81;
const INTERNATIONAL_NUMBER: u8 = 0x91;
const NAME_IN_SEPTETS: u8 = 0xD0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Address {
    International(Digits),
    Local(Digits),
    Name(Name),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Digits {
    values: [u8; MOST_DIGITS],
    length: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Name {
    septets: [u8; MOST_NAME],
    length: u8,
}

impl Digits {
    fn collect(values: impl IntoIterator<Item = u8>) -> Option<Self> {
        let mut digits = Self::default();
        for value in values {
            *digits.values.get_mut(usize::from(digits.length))? = value;
            digits.length += 1;
        }
        Some(digits)
    }

    fn values(&self) -> &[u8] {
        self.values.get(..self.length.into()).unwrap_or_default()
    }
}

impl Address {
    pub fn parse(written: &str) -> Option<Self> {
        let written = written.trim();
        let (is_international, rest) = written
            .strip_prefix('+')
            .map_or((false, written), |rest| (true, rest));
        let mut digits = Digits::default();
        for character in rest.chars() {
            if matches!(character, ' ' | '.' | '-' | '(' | ')' | '\u{A0}') {
                continue;
            }
            let value = SYMBOLS.iter().position(|symbol| *symbol == character)?;
            let value = u8::try_from(value).ok().filter(|value| *value < 12)?;
            *digits.values.get_mut(usize::from(digits.length))? = value;
            digits.length += 1;
        }
        let is_plain = digits.values().iter().all(|value| *value < 10);
        let is_complete = digits.length >= if is_international { 7 } else { 2 };
        (is_complete && (is_plain || !is_international))
            .then(|| Self::number(digits, is_international))
    }

    fn number(digits: Digits, is_international: bool) -> Self {
        let values = digits.values();
        let national = vietnam::after_country(values).or_else(|| {
            (!is_international)
                .then(|| vietnam::after_trunk_zero(values))
                .flatten()
        });
        if let Some(digits) =
            national.and_then(|national| Digits::collect(vietnam::with_country(national)))
        {
            return Self::International(digits);
        }
        if is_international {
            return Self::International(digits);
        }
        let abroad = values
            .strip_prefix(&[0, 0])
            .filter(|rest| rest.len() >= 7 && rest.iter().all(|value| *value < 10));
        match abroad {
            Some(rest) => Digits::collect(rest.iter().copied())
                .map_or(Self::Local(digits), |digits| Self::number(digits, true)),
            None => Self::Local(digits),
        }
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        let [length, kind] = reader.array()?;
        let length = usize::from(length);
        if length > MOST_DIGITS {
            return None;
        }
        let octets = reader.octets(length.div_ceil(2))?;
        if kind & KIND == NAME {
            let mut name = Name {
                septets: [0; MOST_NAME],
                length: 0,
            };
            for index in 0..length * 4 / 7 {
                *name.septets.get_mut(index)? = read_septet(octets, index)?;
                name.length += 1;
            }
            return Some(Self::Name(name));
        }
        let mut digits = Digits::default();
        for index in 0..length {
            let pair = *octets.get(index / 2)?;
            let value = if index % 2 == 0 {
                pair & 0xF
            } else {
                pair >> 4
            };
            if value == FILLER {
                break;
            }
            *digits.values.get_mut(index)? = value;
            digits.length += 1;
        }
        Some(Self::number(digits, kind & KIND == INTERNATIONAL))
    }

    pub(crate) fn encode(&self, writer: &mut Writer) {
        let mut octets = [0; MOST_OCTETS];
        let (kind, length) = match self {
            Self::International(digits) | Self::Local(digits) => {
                let values = digits.values();
                for (octet, pair) in octets.iter_mut().zip(values.chunks(2)) {
                    let [low, high] =
                        [0, 1].map(|index| pair.get(index).copied().unwrap_or(FILLER));
                    *octet = high << 4 | low;
                }
                let kind = if matches!(self, Self::International(_)) {
                    INTERNATIONAL_NUMBER
                } else {
                    LOCAL_NUMBER
                };
                (kind, digits.length)
            }
            Self::Name(name) => {
                for (index, septet) in name.septets().iter().enumerate() {
                    let _ = write_septet(&mut octets, index, *septet);
                }
                (NAME_IN_SEPTETS, (name.length * 7).div_ceil(4))
            }
        };
        writer.octets(&[length, kind]);
        writer.octets(
            octets
                .get(..usize::from(length).div_ceil(2))
                .unwrap_or_default(),
        );
    }
}

impl Name {
    pub fn new(text: &str) -> Option<Self> {
        let mut name = Self {
            septets: [0; MOST_NAME],
            length: 0,
        };
        for character in text.chars() {
            let Septets::One(septet) = Septets::of(character)? else {
                return None;
            };
            *name.septets.get_mut(usize::from(name.length))? = septet;
            name.length += 1;
        }
        (name.length > 0).then_some(name)
    }

    fn septets(&self) -> &[u8] {
        self.septets.get(..self.length.into()).unwrap_or_default()
    }
}

impl fmt::Display for Address {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::International(digits) => write!(formatter, "+{digits}"),
            Self::Local(digits) => digits.fmt(formatter),
            Self::Name(name) => name.fmt(formatter),
        }
    }
}

impl fmt::Display for Digits {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        use fmt::Write as _;
        for value in self.values() {
            formatter.write_char(SYMBOLS.get(usize::from(*value)).copied().unwrap_or('?'))?;
        }
        Ok(())
    }
}

impl fmt::Display for Name {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        use fmt::Write as _;
        let mut body = Body::empty(Coding::Septets);
        for septet in self.septets() {
            let _ = body.push_septet(*septet);
        }
        for character in characters([&body]) {
            formatter.write_char(character)?;
        }
        Ok(())
    }
}

const _: () = assert!(octets_for(MOST_NAME) == MOST_OCTETS);
