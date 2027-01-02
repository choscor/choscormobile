use crate::counter::OneWayBits;

pub const MOST_TRIES: u32 = 3;
const TRIES: usize = 0;
const WORKS: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Marks {
    pub tries: u32,
    pub works: bool,
}

impl Marks {
    #[must_use]
    pub fn read(bits: &impl OneWayBits) -> Self {
        Self {
            tries: bits.read(TRIES).count_zeros(),
            works: bits.read(WORKS) == 0,
        }
    }

    #[must_use]
    pub const fn may_work(self) -> bool {
        self.works || self.tries < MOST_TRIES
    }
}

pub fn count_try(bits: &mut impl OneWayBits) {
    let unused = bits.read(TRIES);
    if unused != 0 {
        bits.clear(TRIES, unused & (unused - 1));
    }
}

#[must_use]
pub fn mark_as_working(bits: &mut impl OneWayBits) -> bool {
    if !Marks::read(bits).works {
        bits.clear(WORKS, 0);
    }
    Marks::read(bits).works
}
