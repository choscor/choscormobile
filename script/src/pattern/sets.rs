use crate::letters::Letters;
use alloc::vec::Vec;

const LAST: u32 = 0x10_FFFF;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ranges(Vec<(u32, u32)>);

#[derive(Clone, Debug, Default)]
pub struct Set {
    pub ranges: Ranges,
    pub is_not: bool,
    pub texts: Vec<Letters>,
}

impl Set {
    pub fn has(&self, letter: u32) -> bool {
        self.ranges.has(letter) != self.is_not
    }
}

impl Ranges {
    pub fn of(ranges: &[(u32, u32)]) -> Self {
        let mut all = Self(ranges.to_vec());
        all.settle();
        all
    }

    pub fn by(is_in: impl Fn(u32) -> bool) -> Self {
        let mut all = Vec::new();
        let mut start = None;
        for letter in 0..=LAST + 1 {
            let is_in = letter <= LAST && is_in(letter);
            match (start, is_in) {
                (None, true) => start = Some(letter),
                (Some(first), false) => {
                    all.push((first, letter - 1));
                    start = None;
                }
                _ => {}
            }
        }
        Self(all)
    }

    pub fn has(&self, letter: u32) -> bool {
        if let [(first, last)] = self.0[..] {
            return first <= letter && letter <= last;
        }
        let place = self.0.partition_point(|(_, last)| *last < letter);
        self.0.get(place).is_some_and(|(first, _)| *first <= letter)
    }

    pub fn add(&mut self, first: u32, last: u32) {
        self.0.push((first, last));
    }

    pub fn join(&mut self, other: &Self) {
        self.0.extend_from_slice(&other.0);
    }

    pub fn settle(&mut self) {
        self.0.sort_unstable();
        let mut kept: Vec<(u32, u32)> = Vec::with_capacity(self.0.len());
        for (first, last) in self.0.drain(..) {
            match kept.last_mut() {
                Some((_, end)) if first <= end.saturating_add(1) => *end = last.max(*end),
                _ => kept.push((first, last)),
            }
        }
        self.0 = kept;
    }

    pub fn inverted(&self) -> Self {
        let mut all = Vec::with_capacity(self.0.len() + 1);
        let mut next = 0;
        for (first, last) in &self.0 {
            if *first > next {
                all.push((next, first - 1));
            }
            next = last + 1;
        }
        if next <= LAST {
            all.push((next, LAST));
        }
        Self(all)
    }

    pub fn common(&self, other: &Self) -> Self {
        let mut all = self.inverted();
        all.join(&other.inverted());
        all.settle();
        all.inverted()
    }

    pub fn close_over_case(&mut self) {
        let mut more = Vec::new();
        for (first, last) in &self.0 {
            for letter in *first..=(*last).min(0x1_E943) {
                let others = super::letters::alike(letter, true);
                more.extend(
                    others
                        .filter(|other| *other != letter)
                        .map(|other| (other, other)),
                );
            }
        }
        self.0.append(&mut more);
        self.settle();
    }
}

const SPACES: &[(u32, u32)] = &[
    (0x09, 0x0D),
    (0x20, 0x20),
    (0xA0, 0xA0),
    (0x1680, 0x1680),
    (0x2000, 0x200A),
    (0x2028, 0x2029),
    (0x202F, 0x202F),
    (0x205F, 0x205F),
    (0x3000, 0x3000),
    (0xFEFF, 0xFEFF),
];

pub fn shorthand(letter: u32, is_loose: bool) -> Option<Ranges> {
    let ranges = match char::from_u32(letter)?.to_ascii_lowercase() {
        'd' => Ranges::of(&[(0x30, 0x39)]),
        's' => Ranges::of(SPACES),
        'w' => {
            let mut words = Ranges::of(&[(0x30, 0x39), (0x41, 0x5A), (0x5F, 0x5F), (0x61, 0x7A)]);
            if is_loose {
                words.add(0x17F, 0x17F);
                words.add(0x212A, 0x212A);
                words.settle();
            }
            words
        }
        _ => return None,
    };
    Some(if letter < 0x61 {
        ranges.inverted()
    } else {
        ranges
    })
}

const MARKS: &[(u32, u32)] = &[
    (0x300, 0x36F),
    (0x483, 0x489),
    (0x591, 0x5BD),
    (0x5BF, 0x5BF),
    (0x5C1, 0x5C2),
    (0x5C4, 0x5C5),
    (0x5C7, 0x5C7),
    (0x610, 0x61A),
    (0x64B, 0x65F),
    (0x670, 0x670),
    (0x6D6, 0x6DC),
    (0x6DF, 0x6E4),
    (0x6E7, 0x6E8),
    (0x6EA, 0x6ED),
    (0x900, 0x903),
    (0x93A, 0x93C),
    (0x93E, 0x94F),
    (0xE31, 0xE31),
    (0xE34, 0xE3A),
    (0xE47, 0xE4E),
    (0x1AB0, 0x1ACE),
    (0x1DC0, 0x1DFF),
    (0x20D0, 0x20F0),
    (0x302A, 0x302F),
    (0x3099, 0x309A),
    (0xFE00, 0xFE0F),
    (0xFE20, 0xFE2F),
    (0xE_0100, 0xE_01EF),
];

const PUNCTUATION: &[(u32, u32)] = &[
    (0x21, 0x23),
    (0x25, 0x2A),
    (0x2C, 0x2F),
    (0x3A, 0x3B),
    (0x3F, 0x40),
    (0x5B, 0x5D),
    (0x5F, 0x5F),
    (0x7B, 0x7B),
    (0x7D, 0x7D),
    (0xA1, 0xA1),
    (0xA7, 0xA7),
    (0xAB, 0xAB),
    (0xB6, 0xB7),
    (0xBB, 0xBB),
    (0xBF, 0xBF),
    (0x37E, 0x37E),
    (0x387, 0x387),
    (0x55A, 0x55F),
    (0x589, 0x58A),
    (0x5BE, 0x5BE),
    (0x5C0, 0x5C0),
    (0x5C3, 0x5C3),
    (0x5F3, 0x5F4),
    (0x60C, 0x60D),
    (0x61B, 0x61B),
    (0x61E, 0x61F),
    (0x66A, 0x66D),
    (0x6D4, 0x6D4),
    (0x964, 0x965),
    (0x2010, 0x2027),
    (0x2030, 0x2043),
    (0x2045, 0x2051),
    (0x2053, 0x205E),
    (0x207D, 0x207E),
    (0x208D, 0x208E),
    (0x2308, 0x230B),
    (0x2329, 0x232A),
    (0x2768, 0x2775),
    (0x27E6, 0x27EF),
    (0x2983, 0x2998),
    (0x29D8, 0x29DB),
    (0x29FC, 0x29FD),
    (0x2E00, 0x2E2E),
    (0x2E30, 0x2E4F),
    (0x3001, 0x3003),
    (0x3008, 0x3011),
    (0x3014, 0x301F),
    (0x3030, 0x3030),
    (0x303D, 0x303D),
    (0x30A0, 0x30A0),
    (0x30FB, 0x30FB),
    (0xFE10, 0xFE19),
    (0xFE30, 0xFE52),
    (0xFE54, 0xFE61),
    (0xFE63, 0xFE63),
    (0xFE68, 0xFE68),
    (0xFE6A, 0xFE6B),
    (0xFF01, 0xFF03),
    (0xFF05, 0xFF0A),
    (0xFF0C, 0xFF0F),
    (0xFF1A, 0xFF1B),
    (0xFF1F, 0xFF20),
    (0xFF3B, 0xFF3D),
    (0xFF3F, 0xFF3F),
    (0xFF5B, 0xFF5B),
    (0xFF5D, 0xFF5D),
    (0xFF5F, 0xFF65),
];

const SIGNS: &[(u32, u32)] = &[
    (0x24, 0x24),
    (0x2B, 0x2B),
    (0x3C, 0x3E),
    (0x5E, 0x5E),
    (0x60, 0x60),
    (0x7C, 0x7C),
    (0x7E, 0x7E),
    (0xA2, 0xA6),
    (0xA8, 0xA9),
    (0xAC, 0xAC),
    (0xAE, 0xB1),
    (0xB4, 0xB4),
    (0xB8, 0xB8),
    (0xD7, 0xD7),
    (0xF7, 0xF7),
    (0x2C2, 0x2C5),
    (0x2D2, 0x2DF),
    (0x2044, 0x2044),
    (0x2052, 0x2052),
    (0x207A, 0x207C),
    (0x208A, 0x208C),
    (0x20A0, 0x20C0),
    (0x2100, 0x2101),
    (0x2103, 0x2106),
    (0x2108, 0x2109),
    (0x2114, 0x2114),
    (0x2116, 0x2118),
    (0x211E, 0x2123),
    (0x2190, 0x2307),
    (0x230C, 0x2328),
    (0x232B, 0x2426),
    (0x249C, 0x24E9),
    (0x2500, 0x2767),
    (0x2794, 0x27C4),
    (0x27C7, 0x27E5),
    (0x27F0, 0x2982),
    (0x2999, 0x29D7),
    (0x29DC, 0x29FB),
    (0x29FE, 0x2BFF),
    (0x3004, 0x3004),
    (0x3012, 0x3013),
    (0x3020, 0x3020),
    (0xFF04, 0xFF04),
    (0xFF0B, 0xFF0B),
    (0xFF1C, 0xFF1E),
    (0xFFE0, 0xFFE6),
    (0xFFE8, 0xFFEE),
    (0xFFFC, 0xFFFD),
    (0x1_F000, 0x1_FAFF),
];

const MONEY: &[(u32, u32)] = &[
    (0x24, 0x24),
    (0xA2, 0xA5),
    (0x58F, 0x58F),
    (0x60B, 0x60B),
    (0x9F2, 0x9F3),
    (0xE3F, 0xE3F),
    (0x17DB, 0x17DB),
    (0x20A0, 0x20C0),
    (0xFF04, 0xFF04),
    (0xFFE0, 0xFFE1),
    (0xFFE5, 0xFFE6),
];

const EMOJI: &[(u32, u32)] = &[
    (0xA9, 0xA9),
    (0xAE, 0xAE),
    (0x203C, 0x203C),
    (0x2049, 0x2049),
    (0x2122, 0x2122),
    (0x2139, 0x2139),
    (0x2194, 0x2199),
    (0x21A9, 0x21AA),
    (0x231A, 0x231B),
    (0x2328, 0x2328),
    (0x23CF, 0x23CF),
    (0x23E9, 0x23F3),
    (0x23F8, 0x23FA),
    (0x24C2, 0x24C2),
    (0x25AA, 0x25AB),
    (0x25B6, 0x25B6),
    (0x25C0, 0x25C0),
    (0x25FB, 0x25FE),
    (0x2600, 0x27BF),
    (0x2934, 0x2935),
    (0x2B05, 0x2B07),
    (0x2B1B, 0x2B1C),
    (0x2B50, 0x2B50),
    (0x2B55, 0x2B55),
    (0x3030, 0x3030),
    (0x303D, 0x303D),
    (0x3297, 0x3297),
    (0x3299, 0x3299),
    (0x1_F004, 0x1_F004),
    (0x1_F0CF, 0x1_F0CF),
    (0x1_F170, 0x1_F171),
    (0x1_F17E, 0x1_F17F),
    (0x1_F18E, 0x1_F18E),
    (0x1_F191, 0x1_F19A),
    (0x1_F1E6, 0x1_F1FF),
    (0x1_F201, 0x1_F202),
    (0x1_F21A, 0x1_F21A),
    (0x1_F22F, 0x1_F22F),
    (0x1_F232, 0x1_F23A),
    (0x1_F250, 0x1_F251),
    (0x1_F300, 0x1_F64F),
    (0x1_F680, 0x1_F6FC),
    (0x1_F7E0, 0x1_F7EB),
    (0x1_F90C, 0x1_F9FF),
    (0x1_FA70, 0x1_FAF8),
];

type Script = (&'static str, &'static str, &'static [(u32, u32)]);

const SCRIPTS: &[Script] = &[
    (
        "Latin",
        "Latn",
        &[
            (0x41, 0x5A),
            (0x61, 0x7A),
            (0xAA, 0xAA),
            (0xBA, 0xBA),
            (0xC0, 0xD6),
            (0xD8, 0xF6),
            (0xF8, 0x2B8),
            (0x2E0, 0x2E4),
            (0x1D00, 0x1D25),
            (0x1E00, 0x1EFF),
            (0x212A, 0x212B),
            (0x2C60, 0x2C7F),
            (0xA722, 0xA787),
            (0xFB00, 0xFB06),
            (0xFF21, 0xFF3A),
            (0xFF41, 0xFF5A),
        ],
    ),
    (
        "Greek",
        "Grek",
        &[
            (0x370, 0x373),
            (0x375, 0x377),
            (0x37A, 0x37D),
            (0x37F, 0x37F),
            (0x384, 0x384),
            (0x386, 0x386),
            (0x388, 0x3E1),
            (0x3F0, 0x3FF),
            (0x1F00, 0x1FFE),
        ],
    ),
    (
        "Cyrillic",
        "Cyrl",
        &[
            (0x400, 0x484),
            (0x487, 0x52F),
            (0x1C80, 0x1C88),
            (0x2DE0, 0x2DFF),
            (0xA640, 0xA69F),
        ],
    ),
    (
        "Han",
        "Hani",
        &[
            (0x2E80, 0x2E99),
            (0x2E9B, 0x2EF3),
            (0x2F00, 0x2FD5),
            (0x3005, 0x3005),
            (0x3007, 0x3007),
            (0x3021, 0x3029),
            (0x3038, 0x303B),
            (0x3400, 0x4DBF),
            (0x4E00, 0x9FFF),
            (0xF900, 0xFA6D),
            (0xFA70, 0xFAD9),
            (0x2_0000, 0x3_23AF),
        ],
    ),
    (
        "Hiragana",
        "Hira",
        &[(0x3041, 0x3096), (0x309D, 0x309F), (0x1_F200, 0x1_F200)],
    ),
    (
        "Katakana",
        "Kana",
        &[
            (0x30A1, 0x30FA),
            (0x30FD, 0x30FF),
            (0x31F0, 0x31FF),
            (0xFF66, 0xFF6F),
            (0xFF71, 0xFF9D),
        ],
    ),
    (
        "Hangul",
        "Hang",
        &[
            (0x1100, 0x11FF),
            (0x3131, 0x318E),
            (0xA960, 0xA97C),
            (0xAC00, 0xD7A3),
            (0xD7B0, 0xD7FB),
            (0xFFA0, 0xFFDC),
        ],
    ),
    (
        "Arabic",
        "Arab",
        &[
            (0x600, 0x604),
            (0x606, 0x60B),
            (0x60D, 0x61A),
            (0x61C, 0x61E),
            (0x620, 0x63F),
            (0x641, 0x64A),
            (0x656, 0x66F),
            (0x671, 0x6DC),
            (0x6DE, 0x6FF),
            (0x750, 0x77F),
            (0xFB50, 0xFDFF),
            (0xFE70, 0xFEFC),
        ],
    ),
    (
        "Hebrew",
        "Hebr",
        &[(0x591, 0x5C7), (0x5D0, 0x5F4), (0xFB1D, 0xFB4F)],
    ),
    ("Thai", "Thai", &[(0xE01, 0xE3A), (0xE40, 0xE5B)]),
    (
        "Devanagari",
        "Deva",
        &[(0x900, 0x950), (0x955, 0x963), (0x966, 0x97F)],
    ),
];

enum Property {
    Ranges(&'static [(u32, u32)]),
    Of(fn(char) -> bool),
    Every,
}

fn is_letter(letter: char) -> bool {
    letter.is_alphabetic() && !is_mark(letter) && !matches!(u32::from(letter), 0x2160..=0x2188)
}

fn is_mark(letter: char) -> bool {
    let letter = u32::from(letter);
    MARKS
        .iter()
        .any(|(first, last)| *first <= letter && letter <= *last)
}

fn is_digit(letter: char) -> bool {
    const ZEROS: [u32; 12] = [
        0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xE50, 0xED0, 0xFF10,
    ];
    let letter = u32::from(letter);
    ZEROS
        .iter()
        .any(|zero| (*zero..zero + 10).contains(&letter))
}

fn category(name: &str) -> Option<Property> {
    Some(match name {
        "L" | "Letter" => Property::Of(is_letter),
        "Lu" | "Uppercase_Letter" => Property::Of(|letter| {
            letter.is_uppercase() && !matches!(u32::from(letter), 0x2160..=0x216F | 0x24B6..=0x24CF)
        }),
        "Ll" | "Lowercase_Letter" => Property::Of(|letter| {
            letter.is_lowercase()
                && !matches!(
                    u32::from(letter),
                    0xAA | 0xBA | 0x2B0..=0x2B8 | 0x2C0..=0x2C1 | 0x2E0..=0x2E4 | 0x345
                        | 0x2170..=0x217F | 0x24D0..=0x24E9
                )
        }),
        "N" | "Number" => Property::Of(char::is_numeric),
        "Nd" | "Decimal_Number" | "digit" => Property::Of(is_digit),
        "M" | "Mark" | "Combining_Mark" | "Mn" | "Nonspacing_Mark" => Property::Ranges(MARKS),
        "P" | "Punctuation" | "punct" => Property::Ranges(PUNCTUATION),
        "S" | "Symbol" => Property::Ranges(SIGNS),
        "Sc" | "Currency_Symbol" => Property::Ranges(MONEY),
        "Z" | "Separator" => Property::Of(|letter| {
            letter.is_whitespace() && !matches!(u32::from(letter), 0..=0x1F | 0x85)
        }),
        "Zs" | "Space_Separator" => Property::Of(|letter| {
            letter.is_whitespace()
                && !matches!(u32::from(letter), 0..=0x1F | 0x85 | 0x2028 | 0x2029)
        }),
        "Cc" | "Control" | "cntrl" => Property::Of(char::is_control),
        _ => return None,
    })
}

fn binary(name: &str) -> Option<Property> {
    Some(match name {
        "Any" => Property::Every,
        "ASCII" => Property::Ranges(&[(0, 0x7F)]),
        "ASCII_Hex_Digit" | "AHex" => Property::Ranges(&[(0x30, 0x39), (0x41, 0x46), (0x61, 0x66)]),
        "Alphabetic" | "Alpha" => Property::Of(char::is_alphabetic),
        "Uppercase" | "Upper" => Property::Of(char::is_uppercase),
        "Lowercase" | "Lower" => Property::Of(char::is_lowercase),
        "White_Space" | "space" => Property::Of(char::is_whitespace),
        "ID_Start" | "IDS" | "XID_Start" | "XIDS" => Property::Of(is_letter),
        "ID_Continue" | "IDC" | "XID_Continue" | "XIDC" => Property::Of(|letter| {
            is_letter(letter) || is_mark(letter) || is_digit(letter) || letter == '_'
        }),
        "Emoji" => Property::Ranges(EMOJI),
        "Extended_Pictographic" | "ExtPict" | "Emoji_Presentation" | "EPres" => {
            Property::Ranges(EMOJI)
        }
        "Emoji_Modifier" | "EMod" => Property::Ranges(&[(0x1_F3FB, 0x1_F3FF)]),
        "Emoji_Component" | "EComp" => Property::Ranges(&[
            (0x23, 0x23),
            (0x2A, 0x2A),
            (0x30, 0x39),
            (0x200D, 0x200D),
            (0x20E3, 0x20E3),
            (0xFE0F, 0xFE0F),
            (0x1_F1E6, 0x1_F1FF),
            (0x1_F3FB, 0x1_F3FF),
            (0xE_0020, 0xE_007F),
        ]),
        "Regional_Indicator" | "RI" => Property::Ranges(&[(0x1_F1E6, 0x1_F1FF)]),
        _ => return None,
    })
}

pub fn property(name: &str, is_check: bool) -> Option<Ranges> {
    let property = match name.split_once('=') {
        Some(("General_Category" | "gc", value)) => category(value)?,
        Some(("Script" | "sc" | "Script_Extensions" | "scx", value)) => {
            let found = SCRIPTS
                .iter()
                .find(|(long, short, _)| *long == value || *short == value)?;
            Property::Ranges(found.2)
        }
        Some(_) => return None,
        None => category(name).or_else(|| binary(name))?,
    };
    if is_check {
        return Some(Ranges::default());
    }
    Some(match property {
        Property::Ranges(ranges) => Ranges::of(ranges),
        Property::Every => Ranges::of(&[(0, LAST)]),
        Property::Of(is_in) => Ranges::by(|letter| char::from_u32(letter).is_some_and(is_in)),
    })
}
