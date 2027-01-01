#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Text,
    Secondary,
    Tertiary,
    Accent,
    Danger,
    Warning,
    Success,
    Surface,
    Background,
    Separator,
    Placeholder,
    White,
    Black,
    Clear,
    Exact(Rgba),
    Pair(Rgba, Rgba),
    FadedAccent(u8),
    FadedBlack(u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

impl Rgba {
    pub const CLEAR: Self = Self {
        red: 0,
        green: 0,
        blue: 0,
        alpha: 0,
    };

    #[must_use]
    pub const fn faded(self, alpha: u8) -> Self {
        let mixed = (self.alpha as u32 * alpha as u32 + 127) / 255;
        Self {
            alpha: mixed.to_le_bytes()[0],
            ..self
        }
    }

    #[must_use]
    pub const fn from_hex(value: u32) -> Self {
        let [alpha, red, green, blue] = value.to_be_bytes();
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }
}

impl Color {
    #[must_use]
    pub const fn faded(self, alpha: u8) -> Self {
        match self {
            Self::Accent => Self::FadedAccent(alpha),
            color => Self::Pair(
                color.resolve(Theme::Light).faded(alpha),
                color.resolve(Theme::Dark).faded(alpha),
            ),
        }
    }

    #[must_use]
    pub const fn resolve(self, theme: Theme) -> Rgba {
        let (light, dark) = match self {
            Self::Text => (0xFF10_1418, 0xFFF2_F4F5),
            Self::Secondary => (0xFF5A_646C, 0xFFA5_AFB6),
            Self::Tertiary | Self::Placeholder => (0xFF8A_949C, 0xFF6F_7A82),
            Self::Accent => (0xFF0B_6E4F, 0xFF3D_D6A3),
            Self::Danger => (0xFFC6_2F2F, 0xFFFF_7B72),
            Self::Warning => (0xFF9A_5B00, 0xFFFF_B84D),
            Self::Success => (0xFF1E_7D34, 0xFF5F_D47A),
            Self::Surface => (0xFFEE_F1F2, 0xFF1D_2327),
            Self::Background => (0xFFFF_FFFF, 0xFF0C_0F11),
            Self::Separator => (0xFFD5_DADD, 0xFF32_3A3F),
            Self::White => (0xFFFF_FFFF, 0xFFFF_FFFF),
            Self::Black => (0xFF00_0000, 0xFF00_0000),
            Self::Clear => (0, 0),
            Self::Exact(rgba) => return rgba,
            Self::Pair(light, dark) => {
                return match theme {
                    Theme::Light => light,
                    Theme::Dark => dark,
                };
            }
            Self::FadedBlack(alpha) => return Self::Black.resolve(theme).faded(alpha),
            Self::FadedAccent(alpha) => return Self::Accent.resolve(theme).faded(alpha),
        };
        Rgba::from_hex(match theme {
            Theme::Light => light,
            Theme::Dark => dark,
        })
    }
}
