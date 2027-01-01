use core::ops::BitOr;

use crate::color::Color;
use crate::view::Weight;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Comfort(u8);

impl Comfort {
    pub const NONE: Self = Self(0);
    pub const LESS_MOTION: Self = Self(1);
    pub const SOLID: Self = Self(1 << 1);
    pub const BOLD: Self = Self(1 << 2);
    pub const CONTRAST: Self = Self(1 << 3);

    #[must_use]
    pub const fn includes(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub(crate) const fn weight(self, weight: Weight) -> Weight {
        if self.includes(Self::BOLD) {
            Weight::Semibold
        } else {
            weight
        }
    }

    pub(crate) const fn color(self, color: Color) -> Color {
        if !self.includes(Self::CONTRAST) {
            return color;
        }
        match color {
            Color::Secondary => Color::Text,
            Color::Tertiary | Color::Placeholder | Color::Separator => Color::Secondary,
            color => color,
        }
    }
}

impl BitOr for Comfort {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}
