pub const LONGEST_RING: u32 = 600_000;
pub const MOST_REVIVALS: u8 = 10;
const PRICE_OF_SILENCE: u8 = MOST_REVIVALS / 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ringer {
    Quiet,
    Loud { left: u32, revivals: u8 },
}

impl Ringer {
    pub const fn start(&mut self) {
        *self = Self::Loud {
            left: LONGEST_RING,
            revivals: MOST_REVIVALS,
        };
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

    pub const fn may_revive_speaker(&mut self) -> bool {
        let Self::Loud { revivals, .. } = self else {
            return false;
        };
        let may_revive = *revivals > 0;
        *revivals = revivals.saturating_sub(1);
        may_revive
    }

    pub const fn speaker_did_not_answer(&mut self) {
        if let Self::Loud { revivals, .. } = self {
            *revivals = revivals.saturating_sub(PRICE_OF_SILENCE);
        }
    }

    #[must_use]
    pub const fn next_change(&self) -> Option<u32> {
        match *self {
            Self::Loud { left, .. } => Some(left),
            Self::Quiet => None,
        }
    }

    pub const fn advance(&mut self, milliseconds: u32) {
        if let Self::Loud { left, .. } = self {
            *left = left.saturating_sub(milliseconds);
            if *left == 0 {
                *self = Self::Quiet;
            }
        }
    }
}
