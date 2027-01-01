pub const ESCAPE: u8 = 0x1B;

const BASIC: [char; 128] = [
    '@', '£', '$', '¥', 'è', 'é', 'ù', 'ì', 'ò', 'Ç', '\n', 'Ø', 'ø', '\r', 'Å', 'å', 'Δ', '_',
    'Φ', 'Γ', 'Λ', 'Ω', 'Π', 'Ψ', 'Σ', 'Θ', 'Ξ', ' ', 'Æ', 'æ', 'ß', 'É', ' ', '!', '"', '#', '¤',
    '%', '&', '\'', '(', ')', '*', '+', ',', '-', '.', '/', '0', '1', '2', '3', '4', '5', '6', '7',
    '8', '9', ':', ';', '<', '=', '>', '?', '¡', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J',
    'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', 'Ä', 'Ö', 'Ñ',
    'Ü', '§', '¿', 'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p',
    'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z', 'ä', 'ö', 'ñ', 'ü', 'à',
];
const EXTENDED: [(u8, char); 10] = [
    (0x0A, '\u{0C}'),
    (0x14, '^'),
    (0x28, '{'),
    (0x29, '}'),
    (0x2F, '\\'),
    (0x3C, '['),
    (0x3D, '~'),
    (0x3E, ']'),
    (0x40, '|'),
    (0x65, '€'),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Septets {
    One(u8),
    Escaped(u8),
}

impl Septets {
    pub fn of(character: char) -> Option<Self> {
        let basic = (0_u8..)
            .zip(BASIC)
            .find(|&(septet, known)| septet != ESCAPE && known == character);
        if let Some((septet, _)) = basic {
            return Some(Self::One(septet));
        }
        EXTENDED
            .into_iter()
            .find(|&(_, known)| known == character)
            .map(|(septet, _)| Self::Escaped(septet))
    }

    pub const fn count(self) -> usize {
        match self {
            Self::One(_) => 1,
            Self::Escaped(_) => 2,
        }
    }
}

pub fn basic(septet: u8) -> char {
    BASIC[usize::from(septet & 0x7F)]
}

pub fn escaped(septet: u8) -> char {
    EXTENDED
        .into_iter()
        .find(|&(known, _)| known == septet)
        .map_or_else(|| basic(septet), |(_, character)| character)
}

pub const fn octets_for(septets: usize) -> usize {
    (septets * 7).div_ceil(8)
}

pub fn read_septet(octets: &[u8], index: usize) -> Option<u8> {
    let (octet, shift) = (index * 7 / 8, index * 7 % 8);
    let low = u16::from(*octets.get(octet)?);
    let high = if shift > 1 {
        u16::from(*octets.get(octet + 1)?)
    } else {
        0
    };
    Some(((low | (high << 8)) >> shift).to_le_bytes()[0] & 0x7F)
}

pub fn write_septet(octets: &mut [u8], index: usize, septet: u8) -> Option<()> {
    let (octet, shift) = (index * 7 / 8, index * 7 % 8);
    let [low, high] = (u16::from(septet & 0x7F) << shift).to_le_bytes();
    if shift > 1 {
        *octets.get_mut(octet + 1)? |= high;
    }
    *octets.get_mut(octet)? |= low;
    Some(())
}
