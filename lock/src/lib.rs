#![no_std]

use core::hint::spin_loop;
use core::sync::atomic::{AtomicU32, Ordering};

const AWAY: u32 = 0;
const PARKED: u32 = 1;

pub trait Word {
    fn load(&self, ordering: Ordering) -> u32;
    fn store(&self, value: u32, ordering: Ordering);
    fn add_one(&self, ordering: Ordering) -> u32;
    fn pause();
}

impl Word for AtomicU32 {
    fn load(&self, ordering: Ordering) -> u32 {
        self.load(ordering)
    }

    fn store(&self, value: u32, ordering: Ordering) {
        self.store(value, ordering);
    }

    fn add_one(&self, ordering: Ordering) -> u32 {
        self.fetch_add(1, ordering)
    }

    fn pause() {
        spin_loop();
    }
}

pub struct Lock<Number, const CORES: usize> {
    next: Number,
    serving: Number,
    parked: [Number; CORES],
}

#[must_use]
pub struct Turn {
    ticket: u32,
}

impl<const CORES: usize> Lock<AtomicU32, CORES> {
    #[must_use]
    pub const fn open() -> Self {
        Self::from_words(
            AtomicU32::new(0),
            AtomicU32::new(0),
            [const { AtomicU32::new(AWAY) }; CORES],
        )
    }
}

impl<Number, const CORES: usize> Lock<Number, CORES> {
    pub const fn from_words(next: Number, serving: Number, parked: [Number; CORES]) -> Self {
        Self {
            next,
            serving,
            parked,
        }
    }
}

impl<Number: Word, const CORES: usize> Lock<Number, CORES> {
    pub fn enter(&self, core: usize, before_waiting: impl FnOnce()) -> Turn {
        let ticket = self.next.add_one(Ordering::Relaxed);
        if self.serving.load(Ordering::Acquire) != ticket {
            before_waiting();
            self.parked[core].store(PARKED, Ordering::Release);
            while self.serving.load(Ordering::Acquire) != ticket {
                Number::pause();
            }
            self.parked[core].store(AWAY, Ordering::Relaxed);
        }
        Turn { ticket }
    }

    pub fn leave(&self, turn: &Turn) {
        self.serving
            .store(turn.ticket.wrapping_add(1), Ordering::Release);
    }

    pub fn wait_until_parked(&self, core: usize) {
        while self.parked[core].load(Ordering::Acquire) != PARKED {
            Number::pause();
        }
    }
}
