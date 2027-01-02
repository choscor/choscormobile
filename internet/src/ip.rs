use crate::checksum::{Sum, between};
use crate::ethernet::Kind;
use crate::reader::Reader;
use crate::writer::Writer;
use core::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub const MOST_HOPS: u8 = 255;
pub const USUAL_HOPS: u8 = 64;
pub const LONGEST_PACKET_V4: usize = 1500;
pub const LONGEST_PACKET_V6: usize = 1280;

const SHORTEST_HEADER_V4: usize = 20;
const HEADER_V6: usize = 40;
const WORD_BYTES: usize = 4;
const VERSION_4: u8 = 4;
const VERSION_6: u32 = 6;
const IS_A_PIECE: u16 = 0x3FFF;
const TCP: u8 = 6;
const UDP: u8 = 17;
const ICMP_V6: u8 = 58;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    Tcp,
    Udp,
    IcmpV6,
}

impl Protocol {
    const fn from_number(number: u8) -> Option<Self> {
        match number {
            TCP => Some(Self::Tcp),
            UDP => Some(Self::Udp),
            ICMP_V6 => Some(Self::IcmpV6),
            _ => None,
        }
    }

    const fn number(self) -> u8 {
        match self {
            Self::Tcp => TCP,
            Self::Udp => UDP,
            Self::IcmpV6 => ICMP_V6,
        }
    }

    const fn checksum_place(self) -> usize {
        match self {
            Self::Tcp => 16,
            Self::Udp => 6,
            Self::IcmpV6 => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    pub from: IpAddr,
    pub to: IpAddr,
    pub protocol: Protocol,
    pub hops: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet<'a> {
    pub route: Route,
    pub contents: &'a [u8],
}

impl<'a> Packet<'a> {
    #[must_use]
    pub fn decode(kind: Kind, bytes: &'a [u8]) -> Option<Self> {
        match kind {
            Kind::V4 => Self::decode_v4(bytes),
            Kind::V6 => Self::decode_v6(bytes),
            Kind::Arp => None,
        }
    }

    fn decode_v4(bytes: &'a [u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        let first = reader.octet()?;
        let header = usize::from(first & 0xF) * WORD_BYTES;
        reader.octet()?;
        let length = usize::from(reader.two()?);
        reader.two()?;
        let piece = reader.two()?;
        let hops = reader.octet()?;
        let protocol = Protocol::from_number(reader.octet()?)?;
        reader.two()?;
        let from = Ipv4Addr::from(reader.array()?);
        let to = Ipv4Addr::from(reader.array()?);
        let (whole_header, contents) = bytes.get(..length)?.split_at_checked(header)?;
        let is_sound = first >> 4 == VERSION_4
            && header >= SHORTEST_HEADER_V4
            && piece & IS_A_PIECE == 0
            && protocol != Protocol::IcmpV6
            && can_send_v4(from)
            && Sum::default().add(whole_header).finish() == 0;
        is_sound.then_some(Self {
            route: Route {
                from: from.into(),
                to: to.into(),
                protocol,
                hops,
            },
            contents,
        })
    }

    fn decode_v6(bytes: &'a [u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        let first = reader.four()?;
        let length = usize::from(reader.two()?);
        let protocol = Protocol::from_number(reader.octet()?)?;
        let hops = reader.octet()?;
        let from = Ipv6Addr::from(reader.array::<16>()?);
        let to = Ipv6Addr::from(reader.array::<16>()?);
        let contents = reader.take(length)?;
        let has_sender =
            can_send_v6(from) || (from.is_unspecified() && protocol == Protocol::IcmpV6);
        (first >> 28 == VERSION_6 && has_sender).then_some(Self {
            route: Route {
                from: from.into(),
                to: to.into(),
                protocol,
                hops,
            },
            contents,
        })
    }

    pub(crate) fn has_right_checksum(&self) -> bool {
        let Route {
            from, to, protocol, ..
        } = self.route;
        between(from, to, protocol.number(), self.contents).finish() == 0
    }
}

pub(crate) fn write(
    route: Route,
    room: &mut [u8],
    write_contents: impl FnOnce(&mut Writer<'_>) -> Option<()>,
) -> Option<usize> {
    let (header_bytes, longest) = match (route.from, route.to) {
        (IpAddr::V4(_), IpAddr::V4(_)) => (SHORTEST_HEADER_V4, LONGEST_PACKET_V4),
        (IpAddr::V6(_), IpAddr::V6(_)) => (HEADER_V6, LONGEST_PACKET_V6),
        _ => return None,
    };
    let limit = room.len().min(longest);
    let (header, rest) = room[..limit].split_at_mut_checked(header_bytes)?;
    let mut writer = Writer::new(rest);
    write_contents(&mut writer)?;
    let contents = writer.written();
    let sum = between(route.from, route.to, route.protocol.number(), contents).finish();
    let sum = if sum == 0 { u16::MAX } else { sum };
    contents
        .get_mut(route.protocol.checksum_place()..)?
        .first_chunk_mut()
        .map(|place| *place = sum.to_be_bytes())?;
    let contents_bytes = contents.len();
    let used = header_bytes + contents_bytes;
    let mut writer = Writer::new(header);
    match (route.from, route.to) {
        (IpAddr::V4(from), IpAddr::V4(to)) => {
            writer.put(&[0x45, 0])?;
            writer.two(u16::try_from(used).ok()?)?;
            writer.put(&[0, 0, 0, 0, route.hops, route.protocol.number(), 0, 0])?;
            writer.put(&from.octets())?;
            writer.put(&to.octets())?;
            let sum = Sum::default().add(header).finish();
            header[10..12].copy_from_slice(&sum.to_be_bytes());
        }
        (IpAddr::V6(from), IpAddr::V6(to)) => {
            writer.put(&[0x60, 0, 0, 0])?;
            writer.two(u16::try_from(contents_bytes).ok()?)?;
            writer.put(&[route.protocol.number(), route.hops])?;
            writer.put(&from.octets())?;
            writer.put(&to.octets())?;
        }
        _ => return None,
    }
    Some(used)
}

#[must_use]
pub const fn can_send_v4(address: Ipv4Addr) -> bool {
    let first = address.octets()[0];
    first != 0 && first != 127 && first < 224
}

#[must_use]
pub const fn can_send_v6(address: Ipv6Addr) -> bool {
    !address.is_unspecified()
        && !address.is_loopback()
        && !address.is_multicast()
        && address.to_ipv4_mapped().is_none()
}
