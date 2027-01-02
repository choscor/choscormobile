use crate::time::{Milliseconds, Moment};

const FIRST_TIMEOUT: Milliseconds = 1_000;
const SHORTEST_TIMEOUT: Milliseconds = 300;
const LONGEST_TIMEOUT: Milliseconds = 60_000;
const SEGMENTS_AT_START: u32 = 10;
const REPEATS_BEFORE_LOSS: u8 = 3;

#[derive(Clone, Copy, Debug)]
struct Measured {
    smooth: Milliseconds,
    varies: Milliseconds,
}

#[derive(Clone, Copy, Debug)]
struct Recovery {
    ends_at: u32,
}

#[derive(Clone, Debug)]
pub struct Pace {
    measured: Option<Measured>,
    timed: Option<(u32, Moment)>,
    doublings: u32,
    allowed: u32,
    slow_from: u32,
    repeats: u8,
    recovery: Option<Recovery>,
}

pub enum Reaction {
    Nothing,
    SendFirstAgain,
}

impl Pace {
    pub const fn new() -> Self {
        Self {
            measured: None,
            timed: None,
            doublings: 0,
            allowed: 0,
            slow_from: u32::MAX,
            repeats: 0,
            recovery: None,
        }
    }

    pub const fn start(&mut self, segment: u32) {
        self.allowed = segment * SEGMENTS_AT_START;
    }

    pub const fn allowed(&self) -> u32 {
        self.allowed
    }

    pub const fn timeouts_in_a_row(&self) -> u32 {
        self.doublings
    }

    pub fn timeout(&self) -> Milliseconds {
        let once = self.measured.map_or(FIRST_TIMEOUT, |measured| {
            (measured.smooth + 4 * measured.varies).max(SHORTEST_TIMEOUT)
        });
        once.checked_shl(self.doublings)
            .unwrap_or(LONGEST_TIMEOUT)
            .min(LONGEST_TIMEOUT)
    }

    pub fn sent(&mut self, end: u32, now: Moment) {
        self.timed.get_or_insert((end, now));
    }

    pub fn answered(&mut self, acknowledged: u32, now: Moment) {
        self.doublings = 0;
        if let Some((_, sent)) = self
            .timed
            .take_if(|(end, _)| !is_before(acknowledged, *end))
        {
            self.measure(now.since(sent));
        }
    }

    pub const fn is_heard(&mut self) {
        self.doublings = 0;
    }

    pub fn progress(&mut self, acknowledged: u32, count: u32, segment: u32) -> Reaction {
        self.repeats = 0;
        match self.recovery {
            Some(Recovery { ends_at }) if is_before(acknowledged, ends_at) => {
                self.allowed = self.allowed.saturating_sub(count).max(segment) + segment;
                return Reaction::SendFirstAgain;
            }
            Some(_) => {
                self.recovery = None;
                self.allowed = self.slow_from;
            }
            None if self.allowed < self.slow_from => self.grow(count.min(segment)),
            None => self.grow((segment * segment / self.allowed.max(1)).max(1)),
        }
        Reaction::Nothing
    }

    pub fn repeated(&mut self, in_flight: u32, sent: u32, segment: u32) -> Reaction {
        self.repeats = self.repeats.saturating_add(1);
        if self.recovery.is_some() {
            self.grow(segment);
        } else if self.repeats == REPEATS_BEFORE_LOSS {
            self.recovery = Some(Recovery { ends_at: sent });
            self.slow_from = (in_flight / 2).max(2 * segment);
            self.allowed = self.slow_from + u32::from(REPEATS_BEFORE_LOSS) * segment;
            self.timed = None;
            return Reaction::SendFirstAgain;
        }
        Reaction::Nothing
    }

    pub fn timed_out(&mut self, in_flight: u32, segment: u32) {
        if self.doublings == 0 {
            self.slow_from = (in_flight / 2).max(2 * segment);
        }
        self.allowed = segment;
        self.doublings += 1;
        self.repeats = 0;
        self.recovery = None;
        self.timed = None;
    }

    const fn grow(&mut self, count: u32) {
        self.allowed = self.allowed.saturating_add(count);
    }

    const fn measure(&mut self, took: Milliseconds) {
        self.measured = Some(match self.measured {
            None => Measured {
                smooth: took,
                varies: took / 2,
            },
            Some(Measured { smooth, varies }) => Measured {
                smooth: (7 * smooth + took) / 8,
                varies: (3 * varies + smooth.abs_diff(took)) / 4,
            },
        });
    }
}

pub const fn is_before(one: u32, other: u32) -> bool {
    one.wrapping_sub(other).cast_signed() < 0
}
