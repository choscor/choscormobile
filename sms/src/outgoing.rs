use crate::alphabet::{ESCAPE, Septets};
use crate::body::{Body, MOST_SEPTETS};
use crate::coding::Coding;

pub const MOST_PARTS: u8 = 10;
const SEPTETS_PER_PART: usize = 153;
const WIDE_UNITS: usize = 70;
const WIDE_UNITS_PER_PART: usize = 67;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Empty,
    TooLong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outgoing<'a> {
    text: &'a str,
    coding: Coding,
    parts: u8,
}

impl<'a> Outgoing<'a> {
    pub fn new(text: &'a str) -> Result<Self, Refused> {
        if text.is_empty() {
            return Err(Refused::Empty);
        }
        let fits_septets = text
            .chars()
            .all(|character| Septets::of(character).is_some());
        let (coding, whole, part) = if fits_septets {
            (Coding::Septets, MOST_SEPTETS, SEPTETS_PER_PART)
        } else {
            (Coding::Wide, WIDE_UNITS, WIDE_UNITS_PER_PART)
        };
        let parts = match spread(text, coding, whole).last() {
            Some((0, _)) => 1,
            _ => spread(text, coding, part)
                .last()
                .map_or(0, |(part, _)| part + 1),
        };
        let parts = u8::try_from(parts).map_err(|_| Refused::TooLong)?;
        if parts > MOST_PARTS {
            return Err(Refused::TooLong);
        }
        Ok(Self {
            text,
            coding,
            parts,
        })
    }

    pub const fn coding(&self) -> Coding {
        self.coding
    }

    pub const fn parts(&self) -> u8 {
        self.parts
    }

    pub fn bodies(&self, reference: u8) -> impl Iterator<Item = Body> + use<'a> {
        let Self {
            text,
            coding,
            parts,
        } = *self;
        (0..parts).map(move |index| {
            let (mut body, room) = match (parts, coding) {
                (1, _) => (Body::empty(coding), usize::MAX),
                (_, Coding::Septets) => (
                    Body::part(coding, reference, parts, index + 1),
                    SEPTETS_PER_PART,
                ),
                _ => (
                    Body::part(coding, reference, parts, index + 1),
                    WIDE_UNITS_PER_PART,
                ),
            };
            for (part, character) in spread(text, coding, room) {
                if part == usize::from(index) {
                    push(&mut body, character);
                }
            }
            body
        })
    }
}

fn spread(text: &str, coding: Coding, room: usize) -> impl Iterator<Item = (usize, char)> {
    text.chars().scan((0, 0), move |(part, used), character| {
        let size = size_of(character, coding);
        if *used + size > room {
            (*part, *used) = (*part + 1, 0);
        }
        *used += size;
        Some((*part, character))
    })
}

fn size_of(character: char, coding: Coding) -> usize {
    match coding {
        Coding::Septets => Septets::of(character).map_or(0, Septets::count),
        _ => character.len_utf16(),
    }
}

fn push(body: &mut Body, character: char) -> Option<()> {
    if body.coding() == Coding::Septets {
        return match Septets::of(character)? {
            Septets::One(septet) => body.push_septet(septet),
            Septets::Escaped(septet) => {
                body.push_septet(ESCAPE)?;
                body.push_septet(septet)
            }
        };
    }
    for unit in character.encode_utf16(&mut [0; 2]) {
        body.push_wide(*unit)?;
    }
    Some(())
}
