use core::fmt::{self, Display, Formatter};

pub const TEXT_SIZES: [u16; 5] = [85, 100, 115, 130, 150];
pub const SCREEN_TIMES: [u16; 5] = [15, 30, 60, 120, 300];

const SAVED: u64 = 1 << 63;
const FIELD_BITS: u32 = 8;
const FLAGS: [&str; 4] = [
    "boldText",
    "moreContrast",
    "reduceMotion",
    "reduceTransparency",
];
const EVENING: u16 = 18 * 60;
const MORNING: u16 = 6 * 60;
const DAY: u16 = 24 * 60;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Colors {
    #[default]
    Light,
    Dark,
    Automatic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Preferences {
    pub speaks_vietnamese: bool,
    pub colors: Colors,
    text_size: u8,
    screen_time: u8,
    flags: u8,
}

impl Colors {
    const ALL: [(Self, &str); 3] = [
        (Self::Light, "light"),
        (Self::Dark, "dark"),
        (Self::Automatic, "automatic"),
    ];

    #[must_use]
    pub const fn are_dark(self, minute_of_day: u16) -> bool {
        match self {
            Self::Light => false,
            Self::Dark => true,
            Self::Automatic => minute_of_day < MORNING || minute_of_day >= EVENING,
        }
    }

    #[must_use]
    pub const fn minutes_to_change(self, minute_of_day: u16) -> Option<u16> {
        match self {
            Self::Light | Self::Dark => None,
            Self::Automatic if minute_of_day < MORNING => Some(MORNING - minute_of_day),
            Self::Automatic if minute_of_day < EVENING => Some(EVENING - minute_of_day),
            Self::Automatic => Some((DAY + MORNING).saturating_sub(minute_of_day)),
        }
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Self::NEW
    }
}

impl Preferences {
    pub const NEW: Self = Self {
        speaks_vietnamese: false,
        colors: Colors::Light,
        text_size: 1,
        screen_time: 1,
        flags: 0,
    };

    #[must_use]
    pub fn to_word(self) -> u64 {
        let fields = [
            u8::from(self.speaks_vietnamese),
            self.colors as u8,
            self.text_size,
            self.screen_time,
            self.flags,
        ];
        let pack = |word, field| word << FIELD_BITS | u64::from(field);
        fields.into_iter().rev().fold(0, pack) | SAVED
    }

    #[must_use]
    pub fn from_word(word: u64) -> Option<Self> {
        let fields = word.to_le_bytes();
        let (colors, _) = *Colors::ALL.get(usize::from(fields[1]))?;
        let found = Self {
            speaks_vietnamese: fields[0] == 1,
            colors,
            text_size: fields[2],
            screen_time: fields[3],
            flags: fields[4],
        };
        let is_allowed = usize::from(found.text_size) < TEXT_SIZES.len()
            && usize::from(found.screen_time) < SCREEN_TIMES.len()
            && found.flags < 1 << FLAGS.len();
        (is_allowed && found.to_word() == word).then_some(found)
    }

    #[must_use]
    pub fn text_percent(&self) -> u16 {
        TEXT_SIZES[usize::from(self.text_size)]
    }

    #[must_use]
    pub fn screen_time(&self) -> u32 {
        u32::from(SCREEN_TIMES[usize::from(self.screen_time)]) * 1000
    }

    #[must_use]
    pub const fn has_bold_text(&self) -> bool {
        self.flags & 1 != 0
    }

    #[must_use]
    pub const fn has_more_contrast(&self) -> bool {
        self.flags & 1 << 1 != 0
    }

    #[must_use]
    pub const fn reduces_motion(&self) -> bool {
        self.flags & 1 << 2 != 0
    }

    #[must_use]
    pub const fn reduces_transparency(&self) -> bool {
        self.flags & 1 << 3 != 0
    }

    #[must_use]
    pub fn with(mut self, name: &str, value: &str) -> Option<Self> {
        let place = |all: [u16; 5]| {
            let wanted: u16 = value.parse().ok()?;
            let found = all.iter().position(|known| *known == wanted)?;
            u8::try_from(found).ok()
        };
        match name {
            "language" => {
                self.speaks_vietnamese = match value {
                    "en" => false,
                    "vi" => true,
                    _ => return None,
                }
            }
            "colors" => {
                (self.colors, _) = Colors::ALL.into_iter().find(|(_, name)| *name == value)?;
            }
            "textSize" => self.text_size = place(TEXT_SIZES)?,
            "screenOffAfter" => self.screen_time = place(SCREEN_TIMES)?,
            _ => {
                let flag = 1 << FLAGS.iter().position(|flag| *flag == name)?;
                match value {
                    "true" => self.flags |= flag,
                    "false" => self.flags &= !flag,
                    _ => return None,
                }
            }
        }
        Some(self)
    }
}

impl Display for Preferences {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let language = if self.speaks_vietnamese { "vi" } else { "en" };
        let (_, colors) = Colors::ALL[self.colors as usize];
        write!(formatter, "language={language} colors={colors}")?;
        write!(formatter, " textSize={}", self.text_percent())?;
        write!(formatter, " screenOffAfter={}", self.screen_time() / 1000)?;
        for (place, name) in FLAGS.iter().enumerate() {
            write!(formatter, " {name}={}", self.flags & 1 << place != 0)?;
        }
        Ok(())
    }
}
