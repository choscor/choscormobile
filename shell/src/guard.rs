pub const FREE_TRIES: u8 = 5;
pub const SHORTEST_PASSCODE: usize = 6;
pub const LONGEST_PASSCODE: usize = 23;
const FIRST_REST: u32 = 30_000;
const LONGEST_REST: u32 = 3_600_000;
const MOST_DOUBLINGS: u8 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Unused,
    Unknown,
    Missing,
    Closed,
    Checking,
    Open,
    Renewing,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Attempt {
    Create,
    Unlock,
    Renew,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Outcome {
    Missing,
    Closed,
    Opened,
    Wrong,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Guard {
    key: Key,
    wrong: u8,
    rests: u32,
    renews: bool,
}

impl Guard {
    pub const NEW: Self = Self {
        key: Key::Unknown,
        wrong: 0,
        rests: 0,
        renews: false,
    };
    pub const WITHOUT_LOCK: Self = Self {
        key: Key::Unused,
        ..Self::NEW
    };

    #[must_use]
    pub const fn key(&self) -> Key {
        self.key
    }

    #[must_use]
    pub const fn is_open(&self) -> bool {
        matches!(self.key, Key::Open | Key::Unused)
    }

    #[must_use]
    pub const fn has_opened_store(&self) -> bool {
        matches!(self.key, Key::Open | Key::Renewing)
    }

    #[must_use]
    pub const fn will_renew(&self) -> bool {
        self.renews
    }

    #[must_use]
    pub const fn wrong_tries(&self) -> u8 {
        self.wrong
    }

    #[must_use]
    pub const fn rests(&self) -> u32 {
        self.rests
    }

    #[must_use]
    pub fn next_change(&self) -> Option<u32> {
        (self.rests > 0).then_some(self.rests)
    }

    pub const fn attempt(&mut self) -> Option<Attempt> {
        let attempt = match self.key {
            Key::Missing => Attempt::Create,
            Key::Renewing => Attempt::Renew,
            Key::Closed if self.rests == 0 => Attempt::Unlock,
            _ => return None,
        };
        self.key = Key::Checking;
        Some(attempt)
    }

    pub const fn close(&mut self) -> bool {
        let can_close = self.has_opened_store();
        if can_close {
            self.key = Key::Closed;
        }
        self.renews = false;
        can_close
    }

    pub const fn renew(&mut self) -> bool {
        let can_renew = matches!(self.key, Key::Open);
        if can_renew {
            self.key = Key::Closed;
            self.renews = true;
        }
        can_renew
    }

    pub const fn keep_passcode(&mut self) -> bool {
        let can_keep = matches!(self.key, Key::Renewing);
        if can_keep {
            self.key = Key::Open;
        }
        can_keep
    }

    pub fn learn(&mut self, outcome: Outcome) {
        self.key = match (self.key, outcome) {
            (Key::Checking, Outcome::Opened) => {
                self.wrong = 0;
                self.rests = 0;
                if core::mem::take(&mut self.renews) {
                    Key::Renewing
                } else {
                    Key::Open
                }
            }
            (Key::Checking, Outcome::Wrong) => {
                self.wrong = self.wrong.saturating_add(1);
                self.rests = rest_after(self.wrong);
                Key::Closed
            }
            (Key::Unused, _)
            | (Key::Open | Key::Renewing, Outcome::Missing)
            | (_, Outcome::Opened | Outcome::Wrong) => self.key,
            (_, Outcome::Missing) => Key::Missing,
            (_, Outcome::Closed) => Key::Closed,
            (_, Outcome::Failed) => Key::Failed,
        };
    }

    pub fn recall(&mut self, wrong: u8) {
        if matches!(self.key, Key::Closed) && wrong > self.wrong {
            self.wrong = wrong;
            self.rests = rest_after(wrong);
        }
    }

    pub const fn advance(&mut self, milliseconds: u32) -> bool {
        let rested = self.rests;
        self.rests = rested.saturating_sub(milliseconds);
        rested > 0 && self.rests == 0
    }
}

fn rest_after(wrong: u8) -> u32 {
    let Some(more) = wrong.checked_sub(FREE_TRIES) else {
        return 0;
    };
    (FIRST_REST << more.min(MOST_DOUBLINGS)).min(LONGEST_REST)
}

#[must_use]
pub const fn is_passcode(passcode: &[u8]) -> bool {
    passcode.len() >= SHORTEST_PASSCODE && passcode.len() <= LONGEST_PASSCODE
}
