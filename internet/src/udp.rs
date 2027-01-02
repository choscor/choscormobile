use crate::ip::{Packet, Protocol, Route, write};
use crate::reader::Reader;

const HEADER_BYTES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ports {
    pub from: u16,
    pub to: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Datagram<'a> {
    pub ports: Ports,
    pub contents: &'a [u8],
}

impl<'a> Datagram<'a> {
    #[must_use]
    pub fn decode(packet: &Packet<'a>) -> Option<Self> {
        let mut reader = Reader(packet.contents);
        let from = reader.two()?;
        let to = reader.two()?;
        let length = usize::from(reader.two()?);
        let has_no_checksum = reader.two()? == 0 && packet.route.to.is_ipv4();
        let is_sound = packet.route.protocol == Protocol::Udp
            && length == packet.contents.len()
            && (has_no_checksum || packet.has_right_checksum());
        is_sound.then_some(Self {
            ports: Ports { from, to },
            contents: reader.0,
        })
    }

    #[must_use]
    pub fn encode(&self, route: Route, room: &mut [u8]) -> Option<usize> {
        let length = u16::try_from(HEADER_BYTES + self.contents.len()).ok()?;
        let route = Route {
            protocol: Protocol::Udp,
            ..route
        };
        write(route, room, |writer| {
            writer.two(self.ports.from)?;
            writer.two(self.ports.to)?;
            writer.two(length)?;
            writer.two(0)?;
            writer.put(self.contents)
        })
    }
}
