use crate::reader::Reader;

const PARTS: u8 = 0x00;
const PORTS: u8 = 0x04;
const WIDE_PORTS: u8 = 0x05;
const PARTS_WITH_WIDE_REFERENCE: u8 = 0x08;
pub const OCTETS_WITH_PARTS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reference {
    Narrow(u8),
    Wide(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub reference: Reference,
    pub parts: u8,
    pub number: u8,
}

impl Place {
    const fn checked(reference: Reference, parts: u8, number: u8) -> Option<Self> {
        if number == 0 || number > parts {
            return None;
        }
        Some(Self {
            reference,
            parts,
            number,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Header {
    pub place: Option<Place>,
    pub is_for_a_program: bool,
}

impl Header {
    pub fn decode(elements: &[u8]) -> Self {
        Self::every_element(elements).unwrap_or_default()
    }

    fn every_element(elements: &[u8]) -> Option<Self> {
        let mut reader = Reader(elements);
        let mut header = Self::default();
        while !reader.0.is_empty() {
            let [kind, length] = reader.array()?;
            match (kind, reader.octets(length.into())?) {
                (PARTS, &[reference, parts, number]) => {
                    let reference = Reference::Narrow(reference);
                    header.place = Place::checked(reference, parts, number).or(header.place);
                }
                (PARTS_WITH_WIDE_REFERENCE, &[high, low, parts, number]) => {
                    let reference = Reference::Wide(u16::from_be_bytes([high, low]));
                    header.place = Place::checked(reference, parts, number).or(header.place);
                }
                (PORTS | WIDE_PORTS, _) => header.is_for_a_program = true,
                _ => {}
            }
        }
        Some(header)
    }
}

pub const fn with_parts(reference: u8, parts: u8, number: u8) -> [u8; OCTETS_WITH_PARTS] {
    [5, PARTS, 3, reference, parts, number]
}
