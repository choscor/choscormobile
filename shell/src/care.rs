pub const FIRST_PAUSE: u32 = 1_000;
pub const LONGEST_PAUSE: u32 = 16_000;
pub const TIME_TO_TRUST: u32 = 60_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Care {
    is_broken: bool,
    pause: u32,
    rests: u32,
    went_well: u32,
}

impl Care {
    pub const HEALTHY: Self = Self {
        is_broken: false,
        pause: 0,
        rests: 0,
        went_well: 0,
    };

    #[must_use]
    pub const fn is_broken(&self) -> bool {
        self.is_broken
    }

    pub const fn broke(&mut self) {
        self.is_broken = true;
    }

    pub const fn must_revive(&mut self) -> bool {
        if !self.is_broken || self.rests > 0 {
            return false;
        }
        self.is_broken = false;
        self.pause = match self.pause {
            0 => FIRST_PAUSE,
            LONGEST_PAUSE.. => LONGEST_PAUSE,
            pause => pause * 2,
        };
        self.rests = self.pause;
        self.went_well = 0;
        true
    }

    pub const fn advance(&mut self, milliseconds: u32) {
        self.rests = self.rests.saturating_sub(milliseconds);
        if self.is_broken {
            return;
        }
        self.went_well = self.went_well.saturating_add(milliseconds);
        if self.went_well >= TIME_TO_TRUST {
            self.pause = 0;
        }
    }

    #[must_use]
    pub const fn next_change(&self) -> Option<u32> {
        if self.is_broken {
            Some(self.rests)
        } else {
            None
        }
    }
}
