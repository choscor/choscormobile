use crate::address::Address;
use crate::body::Body;
use crate::coding::Scheme;
use crate::reader::Reader;
use crate::time::Moment;
use crate::writer::Writer;

pub const MOST_OCTETS: usize = 176;

const KIND: u8 = 0b11;
const DELIVER: u8 = 0b00;
const SUBMIT: u8 = 0b01;
const REPORT: u8 = 0b10;
const NO_MORE_WAITING: u8 = 1 << 2;
const VALIDITY: u8 = 0b11 << 3;
const RELATIVE_VALIDITY: u8 = 0b10 << 3;
const WANTS_REPORT: u8 = 1 << 5;
const HAS_HEADER: u8 = 1 << 6;
const SILENT: u8 = 0x40;
const FIRST_FOR_THE_CHIP: u8 = 0x7C;
const LAST_FOR_THE_CHIP: u8 = 0x7F;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Encoded {
    octets: [u8; MOST_OCTETS],
    length: u8,
}

impl Encoded {
    pub const UNREADABLE: Self = Self {
        octets: [0; MOST_OCTETS],
        length: 0,
    };

    pub(crate) const fn new(octets: [u8; MOST_OCTETS], length: usize) -> Self {
        Self {
            octets,
            length: length.to_le_bytes()[0],
        }
    }

    pub fn from_octets(octets: &[u8]) -> Option<Self> {
        let mut all = [0; MOST_OCTETS];
        all.get_mut(..octets.len())?.copy_from_slice(octets);
        Some(Self::new(all, octets.len()))
    }

    pub fn octets(&self) -> &[u8] {
        self.octets.get(..self.length.into()).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Purpose {
    Person,
    Program,
    Chip,
    Indicator,
    Silent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Deliver {
    pub from: Address,
    pub sent_at: Option<Moment>,
    pub purpose: Purpose,
    pub body: Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Submit {
    pub reference: u8,
    pub to: Address,
    pub wants_report: bool,
    pub body: Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Delivery {
    Delivered,
    Unconfirmed,
    StillTrying,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Report {
    pub reference: u8,
    pub to: Address,
    pub sent_at: Option<Moment>,
    pub done_at: Option<Moment>,
    pub delivery: Delivery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Incoming {
    Deliver(Deliver),
    Report(Report),
}

impl Incoming {
    pub fn decode(octets: &[u8]) -> Option<Self> {
        let mut reader = Reader(octets);
        let first = reader.octet()?;
        match first & KIND {
            REPORT => Report::decode(&mut reader).map(Self::Report),
            SUBMIT => None,
            _ => Deliver::decode(&mut reader, first & HAS_HEADER != 0).map(Self::Deliver),
        }
    }
}

impl Deliver {
    fn decode(reader: &mut Reader<'_>, has_header: bool) -> Option<Self> {
        let from = Address::decode(reader)?;
        let [protocol, scheme] = reader.array()?;
        let scheme = Scheme::from_octet(scheme);
        let sent_at = Moment::decode(reader.array()?);
        let body = Body::decode(reader, scheme.coding, has_header)?;
        let purpose = match protocol {
            SILENT => Purpose::Silent,
            FIRST_FOR_THE_CHIP..=LAST_FOR_THE_CHIP => Purpose::Chip,
            _ if scheme.only_an_indicator => Purpose::Indicator,
            _ if body.is_for_a_program() => Purpose::Program,
            _ => Purpose::Person,
        };
        Some(Self {
            from,
            sent_at,
            purpose,
            body,
        })
    }

    pub fn encode_text(from: &Address, sent_at: Moment, body: &Body) -> Encoded {
        let mut writer = Writer::new();
        writer.octets(&[DELIVER | NO_MORE_WAITING | header_flag(body)]);
        from.encode(&mut writer);
        writer.octets(&[0, body.coding().to_octet()]);
        writer.octets(&sent_at.encode());
        write_body(&mut writer, body);
        writer.finish()
    }
}

impl Submit {
    pub fn encode(&self) -> Encoded {
        let report = if self.wants_report { WANTS_REPORT } else { 0 };
        let mut writer = Writer::new();
        writer.octets(&[SUBMIT | report | header_flag(&self.body), self.reference]);
        self.to.encode(&mut writer);
        writer.octets(&[0, self.body.coding().to_octet()]);
        write_body(&mut writer, &self.body);
        writer.finish()
    }

    pub fn decode(octets: &[u8]) -> Option<Self> {
        let mut reader = Reader(octets);
        let [first, reference] = reader.array()?;
        if first & KIND != SUBMIT {
            return None;
        }
        let to = Address::decode(&mut reader)?;
        let [_, scheme] = reader.array()?;
        reader.octets(match first & VALIDITY {
            0 => 0,
            RELATIVE_VALIDITY => 1,
            _ => 7,
        })?;
        let coding = Scheme::from_octet(scheme).coding;
        let body = Body::decode(&mut reader, coding, first & HAS_HEADER != 0)?;
        Some(Self {
            reference,
            to,
            wants_report: first & WANTS_REPORT != 0,
            body,
        })
    }
}

impl Report {
    fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        let reference = reader.octet()?;
        let to = Address::decode(reader)?;
        let sent_at = Moment::decode(reader.array()?);
        let done_at = Moment::decode(reader.array()?);
        let delivery = Delivery::from_octet(reader.octet()?);
        Some(Self {
            reference,
            to,
            sent_at,
            done_at,
            delivery,
        })
    }

    pub fn encode(
        reference: u8,
        to: &Address,
        sent_at: Moment,
        done_at: Moment,
        delivery: Delivery,
    ) -> Encoded {
        let mut writer = Writer::new();
        writer.octets(&[REPORT | NO_MORE_WAITING, reference]);
        to.encode(&mut writer);
        writer.octets(&sent_at.encode());
        writer.octets(&done_at.encode());
        writer.octets(&[delivery.to_octet()]);
        writer.finish()
    }
}

impl Delivery {
    const fn from_octet(octet: u8) -> Self {
        match octet {
            0x00 => Self::Delivered,
            0x01 | 0x02 | 0x10..=0x1F => Self::Unconfirmed,
            0x20..=0x25 | 0x30..=0x3F => Self::StillTrying,
            _ => Self::Failed,
        }
    }

    const fn to_octet(self) -> u8 {
        match self {
            Self::Delivered => 0x00,
            Self::Unconfirmed => 0x01,
            Self::StillTrying => 0x20,
            Self::Failed => 0x41,
        }
    }
}

const fn header_flag(body: &Body) -> u8 {
    if body.has_header() { HAS_HEADER } else { 0 }
}

fn write_body(writer: &mut Writer, body: &Body) {
    writer.octets(&[body.length()]);
    writer.octets(body.octets());
}
