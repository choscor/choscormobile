pub const REST_BETWEEN_SOUNDS: u64 = 5_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Chime {
    rests_until: u64,
}

impl Chime {
    #[must_use]
    pub const fn rested() -> Self {
        Self { rests_until: 0 }
    }

    pub const fn may_sound(&mut self, now: u64) -> bool {
        let has_rested = now >= self.rests_until;
        if has_rested {
            self.rests_until = now.saturating_add(REST_BETWEEN_SOUNDS);
        }
        has_rested
    }
}
