pub const WAIT_FOR_TOUCH: u32 = 30_000;
const ANSWERS_UNTIL_DRAWN: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Light {
    On { left: u32 },
    Waking { answers_left: u8 },
    Off,
}

impl Light {
    pub const NEW: Self = Self::On {
        left: WAIT_FOR_TOUCH,
    };
    const WAKING: Self = Self::Waking {
        answers_left: ANSWERS_UNTIL_DRAWN,
    };

    #[must_use]
    pub const fn is_on(&self) -> bool {
        matches!(self, Self::On { .. })
    }

    #[must_use]
    pub const fn next_change(&self) -> Option<u32> {
        match *self {
            Self::On { left } => Some(left),
            Self::Waking { .. } | Self::Off => None,
        }
    }

    pub const fn touched(&mut self) {
        if self.is_on() {
            *self = Self::NEW;
        }
    }

    pub const fn darken(&mut self) {
        *self = Self::Off;
    }

    pub const fn wake(&mut self) -> bool {
        let is_dark = matches!(self, Self::Off);
        if is_dark {
            *self = Self::WAKING;
        }
        is_dark
    }

    pub const fn home_has_news(&mut self) {
        if matches!(self, Self::Waking { .. }) {
            *self = Self::WAKING;
        }
    }

    pub const fn home_answered(&mut self) -> bool {
        let Self::Waking { answers_left } = self else {
            return false;
        };
        *answers_left = answers_left.saturating_sub(1);
        if *answers_left == 0 {
            *self = Self::NEW;
        }
        true
    }

    pub const fn advance(&mut self, milliseconds: u32) -> bool {
        let Self::On { left } = self else {
            return false;
        };
        *left = left.saturating_sub(milliseconds);
        *left == 0
    }
}
