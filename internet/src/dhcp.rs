use crate::ethernet::Station;
use crate::ip::can_send_v4;
use crate::reader::Reader;
use crate::writer::Writer;
use core::net::Ipv4Addr;

pub const SERVER_PORT: u16 = 67;
pub const CLIENT_PORT: u16 = 68;
pub const MOST_NAME_SERVERS: usize = 3;
pub const REQUEST_BYTES: usize = 300;

const FROM_CLIENT: u8 = 1;
const FROM_SERVER: u8 = 2;
const ETHERNET: [u8; 2] = [1, 6];
const COOKIE: [u8; 4] = [99, 130, 83, 99];
const NAMES_BYTES: usize = 64 + 128;

const PADDING: u8 = 0;
const SUBNET_MASK: u8 = 1;
const ROUTER: u8 = 3;
const NAME_SERVERS: u8 = 6;
const WANTED_ADDRESS: u8 = 50;
const LEASE_SECONDS: u8 = 51;
const KIND: u8 = 53;
const SERVER: u8 = 54;
const WANTED_OPTIONS: u8 = 55;
const END: u8 = 255;

const DISCOVER: u8 = 1;
const OFFER: u8 = 2;
const REQUEST: u8 = 3;
const AGREE: u8 = 5;
const REFUSE: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Discover,
    Accept { address: Ipv4Addr, server: Ipv4Addr },
    Renew { address: Ipv4Addr },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lease {
    pub address: Ipv4Addr,
    pub prefix_bits: u8,
    pub router: Option<Ipv4Addr>,
    pub name_servers: [Option<Ipv4Addr>; MOST_NAME_SERVERS],
    pub seconds: u32,
    pub server: Ipv4Addr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Offer(Lease),
    Agree(Lease),
    Refuse,
}

impl Request {
    #[must_use]
    pub fn encode(&self, station: Station, number: u32, room: &mut [u8]) -> Option<usize> {
        let room = room.get_mut(..REQUEST_BYTES)?;
        room.fill(0);
        let current = match self {
            Self::Renew { address } => *address,
            Self::Discover | Self::Accept { .. } => Ipv4Addr::UNSPECIFIED,
        };
        let mut writer = Writer::new(room);
        writer.put(&[FROM_CLIENT])?;
        writer.put(&ETHERNET)?;
        writer.put(&[0])?;
        writer.four(number)?;
        writer.four(0)?;
        writer.put(&current.octets())?;
        writer.put(&[0; 12])?;
        writer.put(&station.0)?;
        writer.put(&[0; 10 + NAMES_BYTES])?;
        writer.put(&COOKIE)?;
        let kind = if *self == Self::Discover {
            DISCOVER
        } else {
            REQUEST
        };
        writer.put(&[KIND, 1, kind])?;
        if let Self::Accept { address, server } = self {
            writer.put(&[WANTED_ADDRESS, 4])?;
            writer.put(&address.octets())?;
            writer.put(&[SERVER, 4])?;
            writer.put(&server.octets())?;
        }
        writer.put(&[
            WANTED_OPTIONS,
            4,
            SUBNET_MASK,
            ROUTER,
            NAME_SERVERS,
            LEASE_SECONDS,
            END,
        ])?;
        Some(REQUEST_BYTES)
    }
}

#[derive(Default)]
pub(crate) struct Options {
    kind: Option<u8>,
    mask: Option<u32>,
    router: Option<Ipv4Addr>,
    name_servers: [Option<Ipv4Addr>; MOST_NAME_SERVERS],
    seconds: Option<u32>,
    server: Option<Ipv4Addr>,
}

impl Options {
    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        let mut options = Self::default();
        loop {
            let kind = reader.octet()?;
            if kind == END {
                return Some(options);
            }
            if kind != PADDING {
                let length = reader.octet()?;
                options.learn(kind, reader.take(usize::from(length))?);
            }
        }
    }

    fn learn(&mut self, kind: u8, value: &[u8]) {
        let mut reader = Reader(value);
        match kind {
            KIND => self.kind = reader.octet(),
            SUBNET_MASK => self.mask = reader.four(),
            ROUTER => self.router = next_address(&mut reader),
            NAME_SERVERS => {
                self.name_servers = [(); MOST_NAME_SERVERS].map(|()| next_address(&mut reader));
            }
            LEASE_SECONDS => self.seconds = reader.four(),
            SERVER => self.server = next_address(&mut reader),
            _ => {}
        }
    }
}

impl Answer {
    #[must_use]
    pub fn decode(station: Station, number: u32, contents: &[u8]) -> Option<Self> {
        let mut reader = Reader(contents);
        let is_answer = reader.octet()? == FROM_SERVER && reader.array()? == ETHERNET;
        reader.octet()?;
        let is_for_this_question = reader.four()? == number;
        reader.take(8)?;
        let address = Ipv4Addr::from(reader.array()?);
        reader.take(8)?;
        let is_for_this_phone = Station(reader.array()?) == station;
        reader.take(10 + NAMES_BYTES)?;
        if !(is_answer && is_for_this_question && is_for_this_phone) || reader.array()? != COOKIE {
            return None;
        }
        Self::from_options(address, &Options::decode(reader.0)?)
    }

    pub(crate) fn from_options(address: Ipv4Addr, options: &Options) -> Option<Self> {
        let kind = options.kind?;
        if kind == REFUSE {
            return Some(Self::Refuse);
        }
        let prefix_bits = prefix_bits(options.mask?)?;
        if !is_usable(address, prefix_bits) {
            return None;
        }
        let lease = Lease {
            address,
            prefix_bits,
            router: options.router,
            name_servers: options.name_servers,
            seconds: options.seconds?,
            server: options.server?,
        };
        match kind {
            OFFER => Some(Self::Offer(lease)),
            AGREE => Some(Self::Agree(lease)),
            _ => None,
        }
    }
}

impl Lease {
    #[must_use]
    pub fn is_on_this_network(&self, address: Ipv4Addr) -> bool {
        let others = u32::MAX
            .checked_shr(self.prefix_bits.into())
            .unwrap_or_default();
        (address.to_bits() ^ self.address.to_bits()) & !others == 0
    }
}

fn next_address(reader: &mut Reader<'_>) -> Option<Ipv4Addr> {
    reader
        .array()
        .map(Ipv4Addr::from)
        .filter(|address| can_send_v4(*address))
}

pub(crate) fn prefix_bits(mask: u32) -> Option<u8> {
    let bits = mask.leading_ones();
    (bits + mask.trailing_zeros() == u32::BITS)
        .then(|| u8::try_from(bits).ok())
        .flatten()
}

fn is_usable(address: Ipv4Addr, prefix_bits: u8) -> bool {
    let others = u32::MAX.checked_shr(prefix_bits.into()).unwrap_or_default();
    let own = address.to_bits() & others;
    can_send_v4(address) && prefix_bits >= 8 && (prefix_bits >= 31 || (own != 0 && own != others))
}
