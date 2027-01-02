use crate::ip::{Packet, Protocol, Route, write};
use crate::reader::Reader;
use crate::udp::Ports;

pub const SHORTEST_HEADER: usize = 20;

const WORD_BYTES: usize = 4;
const FINISH: u8 = 1;
const START: u8 = 1 << 1;
const RESET: u8 = 1 << 2;
const PUSH: u8 = 1 << 3;
const ACKNOWLEDGE: u8 = 1 << 4;
const END_OF_OPTIONS: u8 = 0;
const PADDING: u8 = 1;
const MOST_IN_SEGMENT: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Nothing,
    Start,
    Finish,
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment<'a> {
    pub ports: Ports,
    pub sequence: u32,
    pub acknowledges: Option<u32>,
    pub mark: Mark,
    pub window: u16,
    pub most_in_segment: Option<u16>,
    pub contents: &'a [u8],
}

impl<'a> Segment<'a> {
    #[must_use]
    pub fn decode(packet: &Packet<'a>) -> Option<Self> {
        let mut reader = Reader(packet.contents);
        let from = reader.two()?;
        let to = reader.two()?;
        let sequence = reader.four()?;
        let acknowledged = reader.four()?;
        let header = usize::from(reader.octet()? >> 4) * WORD_BYTES;
        let flags = reader.octet()?;
        let window = reader.two()?;
        reader.four()?;
        let options = reader.take(header.checked_sub(SHORTEST_HEADER)?)?;
        let mark = match flags & (START | FINISH | RESET) {
            0 => Mark::Nothing,
            START => Mark::Start,
            FINISH => Mark::Finish,
            RESET => Mark::Reset,
            _ => return None,
        };
        let is_sound = packet.route.protocol == Protocol::Tcp
            && from != 0
            && to != 0
            && packet.has_right_checksum();
        is_sound.then_some(Self {
            ports: Ports { from, to },
            sequence,
            acknowledges: (flags & ACKNOWLEDGE != 0).then_some(acknowledged),
            mark,
            window,
            most_in_segment: most_in_segment(options),
            contents: reader.0,
        })
    }

    #[must_use]
    pub fn encode(&self, route: Route, room: &mut [u8]) -> Option<usize> {
        let route = Route {
            protocol: Protocol::Tcp,
            ..route
        };
        let mark = match self.mark {
            Mark::Nothing => 0,
            Mark::Start => START,
            Mark::Finish => FINISH,
            Mark::Reset => RESET,
        };
        let push = if self.contents.is_empty() { 0 } else { PUSH };
        let acknowledge = self.acknowledges.map_or(0, |_| ACKNOWLEDGE);
        let words = if self.most_in_segment.is_some() { 6 } else { 5 };
        write(route, room, |writer| {
            writer.two(self.ports.from)?;
            writer.two(self.ports.to)?;
            writer.four(self.sequence)?;
            writer.four(self.acknowledges.unwrap_or(0))?;
            writer.put(&[words << 4, mark | push | acknowledge])?;
            writer.two(self.window)?;
            writer.four(0)?;
            if let Some(most) = self.most_in_segment {
                writer.put(&[MOST_IN_SEGMENT, 4])?;
                writer.two(most)?;
            }
            writer.put(self.contents)
        })
    }
}

pub(crate) fn most_in_segment(options: &[u8]) -> Option<u16> {
    let mut reader = Reader(options);
    loop {
        match reader.octet()? {
            END_OF_OPTIONS => return None,
            PADDING => {}
            kind => {
                let length = usize::from(reader.octet()?);
                let value = reader.take(length.checked_sub(2)?)?;
                if kind == MOST_IN_SEGMENT {
                    return value.try_into().ok().map(u16::from_be_bytes);
                }
            }
        }
    }
}
