#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Allowance {
    most: u8,
    left: u8,
    rest: u64,
    counted_until: u64,
}

impl Allowance {
    #[must_use]
    pub const fn full(most: u8, rest: u64) -> Self {
        assert!(rest > 0);
        Self {
            most,
            left: most,
            rest,
            counted_until: 0,
        }
    }

    pub fn may_go_on(&mut self, now: u64) -> bool {
        let earned = now.saturating_sub(self.counted_until) / self.rest;
        let room = self.most - self.left;
        if earned >= u64::from(room) {
            self.left = self.most;
            self.counted_until = now.max(self.counted_until);
        } else {
            self.left += u8::try_from(earned).unwrap_or(room);
            self.counted_until += earned * self.rest;
        }
        let may = self.left > 0;
        self.left = self.left.saturating_sub(1);
        may
    }
}
