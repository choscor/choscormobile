use crate::transfer::{Encoded, MOST_OCTETS};

pub struct Writer {
    octets: [u8; MOST_OCTETS],
    length: usize,
}

impl Writer {
    pub const fn new() -> Self {
        Self {
            octets: [0; MOST_OCTETS],
            length: 0,
        }
    }

    pub fn octets(&mut self, octets: &[u8]) {
        let free = self.octets.iter_mut().skip(self.length);
        self.length += free
            .zip(octets)
            .map(|(place, octet)| *place = *octet)
            .count();
    }

    pub const fn finish(self) -> Encoded {
        Encoded::new(self.octets, self.length)
    }
}
