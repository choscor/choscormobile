use crate::capability::ProcessId;
use crate::system::Urgency;

pub const LEAST_URGENT: Urgency = Urgency(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Limits {
    pub period: u64,
    pub alone: u64,
    pub together: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Budgets<const PROCESSES: usize> {
    pub urgencies: [Urgency; PROCESSES],
    pub used: [u64; PROCESSES],
    pub used_together: u64,
    pub period_ends: u64,
}

impl<const PROCESSES: usize> Budgets<PROCESSES> {
    #[must_use]
    pub const fn new(usual: [Urgency; PROCESSES]) -> Self {
        Self {
            urgencies: usual,
            used: [0; PROCESSES],
            used_together: 0,
            period_ends: 0,
        }
    }

    pub fn charge(
        &mut self,
        process: ProcessId,
        ran_for: u64,
        now: u64,
        limits: Limits,
        usual: &[Urgency; PROCESSES],
    ) {
        if now >= self.period_ends {
            *self = Self {
                period_ends: now.saturating_add(limits.period),
                ..Self::new(*usual)
            };
            return;
        }
        let Some(urgency) = self.urgencies.get_mut(process.index()) else {
            return;
        };
        if *urgency == LEAST_URGENT {
            return;
        }
        let used = &mut self.used[process.index()];
        *used = used.saturating_add(ran_for);
        if *used >= limits.alone {
            *urgency = LEAST_URGENT;
        }
        self.used_together = self.used_together.saturating_add(ran_for);
        if self.used_together >= limits.together {
            self.urgencies = [LEAST_URGENT; PROCESSES];
        }
    }
}
