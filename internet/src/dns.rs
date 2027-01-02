use crate::name::Name;
use crate::reader::Reader;
use crate::writer::Writer;
use core::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub const SERVER_PORT: u16 = 53;
pub const MOST_ADDRESSES: usize = 4;
pub const LONGEST_QUESTION: usize = HEADER_BYTES + crate::name::LONGEST_NAME + 4;

const HEADER_BYTES: usize = 12;
const MOST_RECORDS: u16 = 32;
const MOST_ALIASES: usize = 8;
const INTERNET: u16 = 1;
const ADDRESS_V4: u16 = 1;
const ALIAS: u16 = 5;
const ADDRESS_V6: u16 = 28;
const PLEASE_ASK_OTHERS: u16 = 1 << 8;
const IS_ANSWER: u16 = 1 << 15;
const PURPOSE: u16 = 0xF << 11;
const OUTCOME: u16 = 0xF;
const NO_PROBLEM: u16 = 0;
const NO_SUCH_NAME: u16 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    V4,
    V6,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Question {
    pub number: u16,
    pub name: Name,
    pub family: Family,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub addresses: [Option<IpAddr>; MOST_ADDRESSES],
    pub seconds: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Found(Found),
    NoAddress,
    NoSuchName,
    ServerFailed,
}

struct Record<'a> {
    owner: Name,
    kind: u16,
    seconds: u32,
    value: &'a [u8],
    value_start: usize,
}

impl Question {
    const fn kind(&self) -> u16 {
        match self.family {
            Family::V4 => ADDRESS_V4,
            Family::V6 => ADDRESS_V6,
        }
    }

    fn address_in(&self, value: &[u8]) -> Option<IpAddr> {
        let mut reader = Reader(value);
        let address = match self.family {
            Family::V4 => Ipv4Addr::from(reader.array::<4>()?).into(),
            Family::V6 => Ipv6Addr::from(reader.array::<16>()?).into(),
        };
        reader.0.is_empty().then_some(address)
    }

    #[must_use]
    pub fn encode(&self, room: &mut [u8]) -> Option<usize> {
        let mut writer = Writer::new(room);
        writer.two(self.number)?;
        writer.two(PLEASE_ASK_OTHERS)?;
        writer.put(&[0, 1, 0, 0, 0, 0, 0, 0])?;
        writer.put(self.name.octets())?;
        writer.two(self.kind())?;
        writer.two(INTERNET)?;
        Some(writer.used())
    }

    #[must_use]
    pub fn read_answer(&self, message: &[u8]) -> Option<Answer> {
        let mut reader = Reader(message);
        let number = reader.two()?;
        let flags = reader.two()?;
        let questions = reader.two()?;
        let records = reader.two()?.min(MOST_RECORDS);
        let (name, end) = Name::read(message, HEADER_BYTES)?;
        let mut reader = Reader(message.get(end..)?);
        let is_for_this_question = number == self.number
            && flags & (IS_ANSWER | PURPOSE) == IS_ANSWER
            && questions == 1
            && name == self.name
            && reader.two()? == self.kind()
            && reader.two()? == INTERNET;
        if !is_for_this_question {
            return None;
        }
        let start = message.len() - reader.0.len();
        match flags & OUTCOME {
            NO_PROBLEM => Some(self.follow(message, start, records)),
            NO_SUCH_NAME => Some(Answer::NoSuchName),
            _ => Some(Answer::ServerFailed),
        }
    }

    fn follow(&self, message: &[u8], start: usize, records: u16) -> Answer {
        let mut name = self.name;
        let mut most_seconds = u32::MAX;
        for _ in 0..MOST_ALIASES {
            let mut found = Found {
                addresses: [None; MOST_ADDRESSES],
                seconds: most_seconds,
            };
            let mut count = 0;
            let mut alias = None;
            let mut next = start;
            for _ in 0..records {
                let Some((record, end)) = Record::read(message, next) else {
                    break;
                };
                next = end;
                if record.owner != name {
                    continue;
                }
                if record.kind == ALIAS {
                    alias = Name::read(message, record.value_start)
                        .map(|(target, _)| (target, record.seconds));
                } else if record.kind == self.kind()
                    && let Some(address) = self.address_in(record.value)
                    && let Some(place) = found.addresses.get_mut(count)
                {
                    *place = Some(address);
                    count += 1;
                    found.seconds = found.seconds.min(record.seconds);
                }
            }
            if count > 0 {
                return Answer::Found(found);
            }
            let Some((target, seconds)) = alias else {
                return Answer::NoAddress;
            };
            name = target;
            most_seconds = most_seconds.min(seconds);
        }
        Answer::NoAddress
    }
}

impl<'a> Record<'a> {
    fn read(message: &'a [u8], start: usize) -> Option<(Self, usize)> {
        let (owner, end) = Name::read(message, start)?;
        let mut reader = Reader(message.get(end..)?);
        let kind = reader.two()?;
        let is_internet = reader.two()? == INTERNET;
        let seconds = reader.four()?;
        let length = usize::from(reader.two()?);
        let value_start = message.len() - reader.0.len();
        let value = reader.take(length)?;
        let record = Self {
            owner,
            kind: if is_internet { kind } else { 0 },
            seconds,
            value,
            value_start,
        };
        Some((record, value_start + length))
    }
}
