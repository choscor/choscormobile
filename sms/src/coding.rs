#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Coding {
    Septets,
    Wide,
    Data,
}

impl Coding {
    pub const fn to_octet(self) -> u8 {
        match self {
            Self::Septets => 0x00,
            Self::Data => 0x04,
            Self::Wide => 0x08,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scheme {
    pub coding: Coding,
    pub only_an_indicator: bool,
}

impl Scheme {
    pub const fn from_octet(octet: u8) -> Self {
        let coding = match octet >> 4 {
            0x0..=0x7 if octet & 0x20 != 0 => Coding::Data,
            0x0..=0x7 => match octet >> 2 & 0b11 {
                1 => Coding::Data,
                2 => Coding::Wide,
                _ => Coding::Septets,
            },
            0xE => Coding::Wide,
            0xF if octet & 0x04 != 0 => Coding::Data,
            _ => Coding::Septets,
        };
        Self {
            coding,
            only_an_indicator: octet >> 4 == 0xC,
        }
    }
}
