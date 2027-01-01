use crate::alphabet::{octets_for, read_septet, write_septet};
use crate::coding::Coding;
use crate::header::{Header, OCTETS_WITH_PARTS, with_parts};
pub use crate::header::{Place, Reference};
use crate::reader::Reader;
use crate::text::{Unit, Units};

pub const MOST_BODY_OCTETS: usize = 140;
pub const MOST_SEPTETS: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Body {
    coding: Coding,
    octets: [u8; MOST_BODY_OCTETS],
    start: u8,
    end: u8,
    header: Header,
}

impl Body {
    pub const fn empty(coding: Coding) -> Self {
        Self {
            coding,
            octets: [0; MOST_BODY_OCTETS],
            start: 0,
            end: 0,
            header: Header {
                place: None,
                is_for_a_program: false,
            },
        }
    }

    pub fn part(coding: Coding, reference: u8, parts: u8, number: u8) -> Self {
        let mut body = Self::empty(coding);
        for (place, octet) in body
            .octets
            .iter_mut()
            .zip(with_parts(reference, parts, number))
        {
            *place = octet;
        }
        body.start = first_unit_after(coding, OCTETS_WITH_PARTS);
        body.end = body.start;
        body.header.place = Some(Place {
            reference: Reference::Narrow(reference),
            parts,
            number,
        });
        body
    }

    pub(crate) fn decode(
        reader: &mut Reader<'_>,
        coding: Coding,
        has_header: bool,
    ) -> Option<Self> {
        let length = reader.octet()?;
        let used = octets_used(coding, length.into());
        if used > MOST_BODY_OCTETS {
            return None;
        }
        let mut body = Self::empty(coding);
        body.octets
            .get_mut(..used)?
            .copy_from_slice(reader.octets(used)?);
        body.end = length;
        if has_header {
            let elements = usize::from(*body.octets.get(..used)?.first()?);
            body.header = Header::decode(body.octets.get(..used)?.get(1..=elements)?);
            body.start = first_unit_after(coding, elements + 1).min(length);
        }
        Some(body)
    }

    pub const fn coding(&self) -> Coding {
        self.coding
    }

    pub const fn place(&self) -> Option<Place> {
        self.header.place
    }

    pub const fn is_for_a_program(&self) -> bool {
        self.header.is_for_a_program || matches!(self.coding, Coding::Data)
    }

    pub(crate) const fn has_header(&self) -> bool {
        self.start > 0
    }

    pub(crate) const fn length(&self) -> u8 {
        self.end
    }

    pub(crate) fn octets(&self) -> &[u8] {
        self.octets
            .get(..octets_used(self.coding, self.end.into()))
            .unwrap_or_default()
    }

    pub const fn units(&self) -> Units<'_> {
        Units::new(self)
    }

    pub(crate) fn unit(&self, index: usize) -> Option<Unit> {
        let start = usize::from(self.start);
        let end = usize::from(self.end);
        match self.coding {
            Coding::Septets => (start + index < end)
                .then(|| read_septet(&self.octets, start + index))?
                .map(Unit::Septet),
            Coding::Wide => {
                let pair = self.octets.get(start..end)?.get(index * 2..)?;
                pair.first_chunk()
                    .map(|pair| Unit::Wide(u16::from_be_bytes(*pair)))
            }
            Coding::Data => None,
        }
    }

    pub(crate) fn push_septet(&mut self, septet: u8) -> Option<()> {
        if usize::from(self.end) >= MOST_SEPTETS {
            return None;
        }
        write_septet(&mut self.octets, self.end.into(), septet)?;
        self.end += 1;
        Some(())
    }

    pub(crate) fn push_wide(&mut self, unit: u16) -> Option<()> {
        let end = usize::from(self.end);
        self.octets
            .get_mut(end..end + 2)?
            .copy_from_slice(&unit.to_be_bytes());
        self.end += 2;
        Some(())
    }
}

const fn octets_used(coding: Coding, length: usize) -> usize {
    match coding {
        Coding::Septets => octets_for(length),
        Coding::Wide | Coding::Data => length,
    }
}

const fn first_unit_after(coding: Coding, octets: usize) -> u8 {
    let units = match coding {
        Coding::Septets => (octets * 8).div_ceil(7),
        Coding::Wide | Coding::Data => octets,
    };
    if units > 0xFF {
        0xFF
    } else {
        units.to_le_bytes()[0]
    }
}
