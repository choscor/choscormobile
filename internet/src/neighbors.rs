use crate::ethernet::Station;
use crate::ip::{MOST_HOPS, Packet, Protocol, Route, can_send_v6, write};
use crate::reader::Reader;
use crate::writer::Writer;
use core::net::{IpAddr, Ipv6Addr};

pub const MOST_NAME_SERVERS: usize = 3;
pub const EVERY_ROUTER: Ipv6Addr = Ipv6Addr::new(0xFF02, 0, 0, 0, 0, 0, 0, 2);
pub const EVERYONE: Ipv6Addr = Ipv6Addr::new(0xFF02, 0, 0, 0, 0, 0, 0, 1);

const ROUTER_QUESTION: u8 = 133;
const ROUTER_ANSWER: u8 = 134;
const NEIGHBOR_QUESTION: u8 = 135;
const NEIGHBOR_ANSWER: u8 = 136;
const OPTION_UNIT: usize = 8;
const STATION_OF_SENDER: u8 = 1;
const STATION_OF_TARGET: u8 = 2;
const PREFIX: u8 = 3;
const NAME_SERVERS: u8 = 25;
const PREFIX_OPTION_BYTES: usize = 30;
const PREFIX_BITS: u8 = 64;
const FOR_OWN_ADDRESS: u8 = 1 << 6;
const ON_THIS_NETWORK: u8 = 1 << 7;
const WAS_ASKED: u8 = 1 << 6;
const REPLACES: u8 = 1 << 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefix {
    pub first_half: [u8; 8],
    pub is_on_this_network: bool,
    pub gives_addresses: bool,
    pub seconds: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Router {
    pub seconds: u16,
    pub station: Option<Station>,
    pub prefix: Option<Prefix>,
    pub name_servers: [Option<Ipv6Addr>; MOST_NAME_SERVERS],
    pub name_server_seconds: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    AskRouters {
        station: Option<Station>,
    },
    Router(Router),
    Ask {
        about: Ipv6Addr,
        station: Option<Station>,
    },
    Answer {
        about: Ipv6Addr,
        station: Option<Station>,
        was_asked: bool,
    },
}

impl Message {
    #[must_use]
    pub fn decode(packet: &Packet<'_>) -> Option<Self> {
        let Route {
            from: IpAddr::V6(from),
            protocol: Protocol::IcmpV6,
            hops: MOST_HOPS,
            ..
        } = packet.route
        else {
            return None;
        };
        let message = Self::decode_contents(from, packet.contents)?;
        packet.has_right_checksum().then_some(message)
    }

    pub(crate) fn decode_contents(from: Ipv6Addr, contents: &[u8]) -> Option<Self> {
        let mut reader = Reader(contents);
        let kind = reader.octet()?;
        if reader.octet()? != 0 {
            return None;
        }
        reader.two()?;
        match kind {
            ROUTER_ANSWER if from.is_unicast_link_local() => {
                reader.two()?;
                let seconds = reader.two()?;
                reader.take(8)?;
                let mut router = Router {
                    seconds,
                    ..Router::default()
                };
                for_each_option(reader, |kind, value| router.learn(kind, value))?;
                Some(Self::Router(router))
            }
            NEIGHBOR_QUESTION | NEIGHBOR_ANSWER => {
                let flags = reader.octet()?;
                reader.take(3)?;
                let about = Ipv6Addr::from(reader.array::<16>()?);
                let (wanted, was_asked) = if kind == NEIGHBOR_QUESTION {
                    (STATION_OF_SENDER, false)
                } else {
                    (STATION_OF_TARGET, flags & WAS_ASKED != 0)
                };
                let mut station = None;
                for_each_option(reader, |kind, value| {
                    if kind == wanted {
                        station = station_in(value);
                    }
                })?;
                match kind {
                    _ if !can_send_v6(about) => None,
                    NEIGHBOR_QUESTION if from.is_unspecified() && station.is_some() => None,
                    NEIGHBOR_QUESTION => Some(Self::Ask { about, station }),
                    _ if from.is_unspecified() => None,
                    _ => Some(Self::Answer {
                        about,
                        station,
                        was_asked,
                    }),
                }
            }
            _ => None,
        }
    }

    #[must_use]
    pub fn encode(&self, from: Ipv6Addr, to: Ipv6Addr, room: &mut [u8]) -> Option<usize> {
        let route = Route {
            from: from.into(),
            to: to.into(),
            protocol: Protocol::IcmpV6,
            hops: MOST_HOPS,
        };
        write(route, room, |writer| match *self {
            Self::AskRouters { station } => {
                writer.put(&[ROUTER_QUESTION, 0, 0, 0, 0, 0, 0, 0])?;
                put_station(writer, STATION_OF_SENDER, station)
            }
            Self::Router(_) => None,
            Self::Ask { about, station } => {
                writer.put(&[NEIGHBOR_QUESTION, 0, 0, 0, 0, 0, 0, 0])?;
                writer.put(&about.octets())?;
                put_station(writer, STATION_OF_SENDER, station)
            }
            Self::Answer {
                about,
                station,
                was_asked,
            } => {
                let flags = if was_asked {
                    WAS_ASKED | REPLACES
                } else {
                    REPLACES
                };
                writer.put(&[NEIGHBOR_ANSWER, 0, 0, 0, flags, 0, 0, 0])?;
                writer.put(&about.octets())?;
                put_station(writer, STATION_OF_TARGET, station)
            }
        })
    }
}

impl Router {
    pub(crate) fn learn(&mut self, kind: u8, value: &[u8]) {
        match kind {
            STATION_OF_SENDER => self.station = station_in(value),
            PREFIX if self.prefix.is_none() => self.prefix = Prefix::decode(value),
            NAME_SERVERS => self.learn_name_servers(value),
            _ => {}
        }
    }

    fn learn_name_servers(&mut self, value: &[u8]) {
        let mut reader = Reader(value);
        let (Some(_), Some(seconds)) = (reader.two(), reader.four()) else {
            return;
        };
        self.name_server_seconds = seconds;
        self.name_servers = [(); MOST_NAME_SERVERS].map(|()| {
            reader
                .array::<16>()
                .map(Ipv6Addr::from)
                .filter(|address| can_send_v6(*address))
        });
    }
}

impl Prefix {
    fn decode(value: &[u8]) -> Option<Self> {
        if value.len() != PREFIX_OPTION_BYTES {
            return None;
        }
        let mut reader = Reader(value);
        let bits = reader.octet()?;
        let flags = reader.octet()?;
        let seconds = reader.four()?;
        reader.take(8)?;
        let first_half: [u8; 8] = reader.array()?;
        let [high, low, ..] = first_half;
        let is_for_everyone = (0x2000..0x4000).contains(&u16::from_be_bytes([high, low]));
        let is_for_this_site = high & 0xFE == 0xFC;
        (bits == PREFIX_BITS && (is_for_everyone || is_for_this_site)).then_some(Self {
            first_half,
            is_on_this_network: flags & ON_THIS_NETWORK != 0,
            gives_addresses: flags & FOR_OWN_ADDRESS != 0,
            seconds,
        })
    }
}

#[must_use]
pub fn group_of(address: Ipv6Addr) -> Ipv6Addr {
    let mut group = Ipv6Addr::new(0xFF02, 0, 0, 0, 0, 1, 0xFF00, 0).octets();
    group[13..].copy_from_slice(&address.octets()[13..]);
    group.into()
}

#[must_use]
pub const fn station_of_group(group: Ipv6Addr) -> Station {
    let [.., first, second, third, fourth] = group.octets();
    Station([0x33, 0x33, first, second, third, fourth])
}

pub(crate) fn for_each_option(
    mut reader: Reader<'_>,
    mut act: impl FnMut(u8, &[u8]),
) -> Option<()> {
    while !reader.0.is_empty() {
        let kind = reader.octet()?;
        let units = usize::from(reader.octet()?);
        let value = reader.take((units * OPTION_UNIT).checked_sub(2)?)?;
        act(kind, value);
    }
    Some(())
}

fn station_in(value: &[u8]) -> Option<Station> {
    value
        .try_into()
        .ok()
        .map(Station)
        .filter(|station| station.is_one())
}

fn put_station(writer: &mut Writer<'_>, kind: u8, station: Option<Station>) -> Option<()> {
    if let Some(station) = station {
        writer.put(&[kind, 1])?;
        writer.put(&station.0)?;
    }
    Some(())
}
