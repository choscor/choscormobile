use crate::ethernet::Station;
use crate::reader::Reader;
use crate::writer::Writer;
use core::net::Ipv4Addr;

pub const PACKET_BYTES: usize = 28;

const ETHERNET_AND_V4: [u8; 6] = [0, 1, 8, 0, 6, 4];
const ASKS: u16 = 1;
const ANSWERS: u16 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Ask,
    Answer { to: Station },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    pub purpose: Purpose,
    pub station: Station,
    pub address: Ipv4Addr,
    pub about: Ipv4Addr,
}

impl Packet {
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        if reader.array()? != ETHERNET_AND_V4 {
            return None;
        }
        let purpose = reader.two()?;
        let station = Station(reader.array()?);
        let address = Ipv4Addr::from(reader.array()?);
        let to = Station(reader.array()?);
        let about = Ipv4Addr::from(reader.array()?);
        let purpose = match purpose {
            ASKS => Purpose::Ask,
            ANSWERS => Purpose::Answer { to },
            _ => return None,
        };
        station.is_one().then_some(Self {
            purpose,
            station,
            address,
            about,
        })
    }

    #[must_use]
    pub fn encode(&self, room: &mut [u8]) -> Option<usize> {
        let (purpose, to) = match self.purpose {
            Purpose::Ask => (ASKS, Station([0; 6])),
            Purpose::Answer { to } => (ANSWERS, to),
        };
        let mut writer = Writer::new(room);
        writer.put(&ETHERNET_AND_V4)?;
        writer.two(purpose)?;
        writer.put(&self.station.0)?;
        writer.put(&self.address.octets())?;
        writer.put(&to.0)?;
        writer.put(&self.about.octets())?;
        Some(writer.used())
    }
}
