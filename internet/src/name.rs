use crate::reader::Reader;

pub const LONGEST_NAME: usize = 255;

const LONGEST_LABEL: usize = 63;
const POINTER: u8 = 0b1100_0000;
const END: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Name {
    octets: [u8; LONGEST_NAME],
    pub(crate) used: u8,
}

impl Name {
    pub(crate) const EMPTY: Self = Self {
        octets: [0; LONGEST_NAME],
        used: 0,
    };

    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let text = text.strip_suffix('.').unwrap_or(text);
        let mut name = Self::EMPTY;
        for label in text.split('.') {
            let label = label.as_bytes();
            let is_hyphen = |octet: Option<&u8>| octet == Some(&b'-');
            if label.is_empty()
                || is_hyphen(label.first())
                || is_hyphen(label.last())
                || !label.iter().all(|octet| is_allowed(*octet))
            {
                return None;
            }
            name.push_label(label)?;
        }
        let is_number = |octets: &[u8]| octets.iter().all(u8::is_ascii_digit);
        let last = text.rsplit('.').next().unwrap_or_default();
        name.push(END)?;
        (!is_number(last.as_bytes())).then_some(name)
    }

    #[must_use]
    pub fn octets(&self) -> &[u8] {
        &self.octets[..usize::from(self.used)]
    }

    pub(crate) fn read(message: &[u8], start: usize) -> Option<(Self, usize)> {
        let mut name = Self::EMPTY;
        let end = for_each_label(message, start, |label| name.push_label(label))?;
        name.push(END)?;
        Some((name, end))
    }

    pub(crate) fn push_label(&mut self, label: &[u8]) -> Option<()> {
        if label.len() > LONGEST_LABEL {
            return None;
        }
        self.push(u8::try_from(label.len()).ok()?)?;
        let start = usize::from(self.used);
        let end = start + label.len();
        let place = self.octets.get_mut(start..end)?;
        place.copy_from_slice(label);
        place.make_ascii_lowercase();
        self.used = u8::try_from(end).ok()?;
        Some(())
    }

    fn push(&mut self, octet: u8) -> Option<()> {
        *self.octets.get_mut(usize::from(self.used))? = octet;
        self.used = self.used.checked_add(1)?;
        Some(())
    }
}

pub(crate) fn for_each_label(
    message: &[u8],
    start: usize,
    mut act: impl FnMut(&[u8]) -> Option<()>,
) -> Option<usize> {
    let mut reader = Reader(message.get(start..)?);
    let mut earliest = start;
    let mut end = None;
    loop {
        let length = reader.octet()?;
        if length & POINTER == POINTER {
            let target = usize::from(u16::from_be_bytes([length & !POINTER, reader.octet()?]));
            end = end.or(Some(message.len() - reader.0.len()));
            if target >= earliest {
                return None;
            }
            earliest = target;
            reader = Reader(message.get(target..)?);
        } else if length == END {
            return Some(end.unwrap_or(message.len() - reader.0.len()));
        } else {
            act(reader.take(usize::from(length))?)?;
        }
    }
}

const fn is_allowed(octet: u8) -> bool {
    octet.is_ascii_alphanumeric() || octet == b'-' || octet == b'_'
}
