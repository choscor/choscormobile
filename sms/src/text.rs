use crate::alphabet::{ESCAPE, basic, escaped};
use crate::body::Body;
use core::char::REPLACEMENT_CHARACTER;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Septet(u8),
    Wide(u16),
}

pub struct Units<'a> {
    body: &'a Body,
    next: usize,
}

impl<'a> Units<'a> {
    pub(crate) const fn new(body: &'a Body) -> Self {
        Self { body, next: 0 }
    }
}

impl Iterator for Units<'_> {
    type Item = Unit;

    fn next(&mut self) -> Option<Unit> {
        let unit = self.body.unit(self.next)?;
        self.next += 1;
        Some(unit)
    }
}

pub struct Characters<I: Iterator<Item = Unit>> {
    units: core::iter::Peekable<I>,
    follows_return: bool,
}

pub fn characters<'a>(bodies: impl IntoIterator<Item = &'a Body>) -> impl Iterator<Item = char> {
    Characters {
        units: bodies.into_iter().flat_map(Body::units).peekable(),
        follows_return: false,
    }
}

impl<I: Iterator<Item = Unit>> Characters<I> {
    fn decoded(&mut self) -> Option<char> {
        Some(match self.units.next()? {
            Unit::Septet(ESCAPE) => {
                match self.units.next_if(|unit| matches!(unit, Unit::Septet(_))) {
                    Some(Unit::Septet(septet)) if septet != ESCAPE => escaped(septet),
                    _ => ' ',
                }
            }
            Unit::Septet(septet) => basic(septet),
            Unit::Wide(high @ 0xD800..=0xDBFF) => {
                let low = self
                    .units
                    .next_if(|unit| matches!(unit, Unit::Wide(0xDC00..=0xDFFF)));
                match low {
                    Some(Unit::Wide(low)) => char::decode_utf16([high, low])
                        .next()
                        .and_then(Result::ok)
                        .unwrap_or(REPLACEMENT_CHARACTER),
                    _ => REPLACEMENT_CHARACTER,
                }
            }
            Unit::Wide(unit) => char::from_u32(unit.into()).unwrap_or(REPLACEMENT_CHARACTER),
        })
    }
}

impl<I: Iterator<Item = Unit>> Iterator for Characters<I> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        let mut character = self.decoded()?;
        if core::mem::replace(&mut self.follows_return, character == '\r') && character == '\n' {
            character = self.decoded()?;
            self.follows_return = character == '\r';
        }
        Some(match character {
            '\r' | '\n' => '\n',
            control if control.is_control() => ' ',
            character => character,
        })
    }
}
