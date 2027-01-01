pub const LONGEST_RING: u32 = 600_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ringer {
    Quiet,
    Loud { left: u32 },
}

impl Ringer {
    pub const fn start(&mut self) {
        *self = Self::Loud { left: LONGEST_RING };
    }

    pub const fn mute(&mut self) -> bool {
        let was_loud = self.is_loud();
        *self = Self::Quiet;
        was_loud
    }

    #[must_use]
    pub const fn is_loud(&self) -> bool {
        matches!(self, Self::Loud { .. })
    }

    #[must_use]
    pub const fn next_change(&self) -> Option<u32> {
        match *self {
            Self::Loud { left } => Some(left),
            Self::Quiet => None,
        }
    }

    pub const fn advance(&mut self, milliseconds: u32) {
        if let Self::Loud { left } = self {
            *left = left.saturating_sub(milliseconds);
            if *left == 0 {
                *self = Self::Quiet;
            }
        }
    }
}
