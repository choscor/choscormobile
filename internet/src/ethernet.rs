use crate::reader::Reader;

pub const HEADER_BYTES: usize = 14;
pub const LONGEST_FRAME: usize = 1514;

const ARP: u16 = 0x0806;
const V4: u16 = 0x0800;
const V6: u16 = 0x86DD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Station(pub [u8; 6]);

impl Station {
    pub const EVERYONE: Self = Self([0xFF; 6]);

    #[must_use]
    pub const fn is_one(self) -> bool {
        let [first, second, third, fourth, fifth, sixth] = self.0;
        first & 1 == 0 && first | second | third | fourth | fifth | sixth != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Arp,
    V4,
    V6,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    pub to: Station,
    pub from: Station,
    pub kind: Kind,
    pub contents: &'a [u8],
}

impl<'a> Frame<'a> {
    #[must_use]
    pub fn decode(bytes: &'a [u8]) -> Option<Self> {
        let mut reader = Reader(bytes);
        let to = Station(reader.array()?);
        let from = Station(reader.array()?);
        let kind = match reader.two()? {
            ARP => Kind::Arp,
            V4 => Kind::V4,
            V6 => Kind::V6,
            _ => return None,
        };
        from.is_one().then_some(Self {
            to,
            from,
            kind,
            contents: reader.0,
        })
    }
}

#[must_use]
pub fn header(to: Station, from: Station, kind: Kind) -> [u8; HEADER_BYTES] {
    let kind = match kind {
        Kind::Arp => ARP,
        Kind::V4 => V4,
        Kind::V6 => V6,
    };
    let mut header = [0; HEADER_BYTES];
    header[..6].copy_from_slice(&to.0);
    header[6..12].copy_from_slice(&from.0);
    header[12..].copy_from_slice(&kind.to_be_bytes());
    header
}
