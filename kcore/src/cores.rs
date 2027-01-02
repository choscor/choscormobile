use crate::capability::ProcessId;
use crate::system::Urgency;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Pace {
    Quiet,
    Swift,
}

const MOST_PERCENT_OF_SLOW: u64 = 60;

#[must_use]
pub fn slow_cores<const CORES: usize>(capacities: &[Option<u32>; CORES]) -> [bool; CORES] {
    let fastest = capacities.iter().flatten().max();
    let limit = u64::from(fastest.copied().unwrap_or_default()) * MOST_PERCENT_OF_SLOW;
    capacities.map(|capacity| capacity.is_some_and(|capacity| u64::from(capacity) * 100 < limit))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Cores<const CORES: usize, const PROCESSES: usize> {
    pub(crate) started: [bool; CORES],
    pub(crate) slow: [bool; CORES],
    mixed: bool,
    pub(crate) running: [Option<ProcessId>; CORES],
    pub(crate) taken: [bool; PROCESSES],
    pub(crate) frozen: [bool; PROCESSES],
    pub(crate) alarms: [u64; CORES],
}

impl<const CORES: usize, const PROCESSES: usize> Cores<CORES, PROCESSES> {
    #[must_use]
    pub const fn none_started() -> Self {
        Self {
            started: [false; CORES],
            slow: [false; CORES],
            mixed: false,
            running: [None; CORES],
            taken: [false; PROCESSES],
            frozen: [false; PROCESSES],
            alarms: [u64::MAX; CORES],
        }
    }

    pub fn start(&mut self, core: usize, is_slow: bool) {
        self.started[core] = true;
        self.slow[core] = is_slow;
        let has = |slow| (0..CORES).any(|core| self.started[core] && self.slow[core] == slow);
        self.mixed = has(true) && has(false);
    }

    pub const fn is_slow(&self, core: usize) -> bool {
        self.slow[core]
    }

    pub const fn has_started(&self, core: usize) -> bool {
        self.started[core]
    }

    pub fn started(&self) -> usize {
        self.started.iter().filter(|started| **started).count()
    }

    pub const fn taken(&self) -> &[bool; PROCESSES] {
        &self.taken
    }

    pub const fn running(&self, core: usize) -> Option<ProcessId> {
        self.running[core]
    }

    pub const fn put(&mut self, core: usize, process: ProcessId) {
        assert!(self.started[core]);
        assert!(self.running[core].is_none() && !self.taken[process.index()]);
        self.running[core] = Some(process);
        self.taken[process.index()] = true;
    }

    pub const fn take(&mut self, core: usize) -> Option<ProcessId> {
        let process = self.running[core].take();
        if let Some(process) = process {
            self.taken[process.index()] = self.frozen[process.index()];
        }
        process
    }

    pub const fn freeze(&mut self, process: ProcessId) {
        self.frozen[process.index()] = true;
        self.taken[process.index()] = true;
    }

    pub fn thaw(&mut self, process: ProcessId) {
        self.frozen[process.index()] = false;
        self.taken[process.index()] = self.core_of(process).is_some();
    }

    pub fn core_of(&self, process: ProcessId) -> Option<usize> {
        self.running
            .iter()
            .position(|running| *running == Some(process))
    }

    pub fn others_started(&self, core: usize) -> bool {
        (0..CORES).any(|other| other != core && self.started[other])
    }

    pub const fn are_mixed(&self) -> bool {
        self.mixed
    }

    const fn suits(&self, core: usize, pace: Pace) -> bool {
        self.slow[core] == matches!(pace, Pace::Quiet)
    }

    pub fn core_to_run(&self, own: usize, pace: Pace, may_slow_down: bool) -> usize {
        if self.suits(own, pace) || (pace == Pace::Quiet && !may_slow_down) {
            return own;
        }
        (0..CORES)
            .filter(|core| *core != own && self.started[*core] && self.running[*core].is_none())
            .find(|core| self.suits(*core, pace))
            .unwrap_or(own)
    }

    pub fn core_for(
        &self,
        waiting: ProcessId,
        pace: Pace,
        urgencies: &[Urgency; PROCESSES],
    ) -> Option<usize> {
        let urgency_on = |core: usize| {
            self.running[core].map_or(0, |process| 1 + u16::from(urgencies[process.index()].0))
        };
        let least = (0..CORES)
            .filter(|core| self.started[*core])
            .min_by_key(|core| (urgency_on(*core), !self.suits(*core, pace)))?;
        let wanted = 1 + u16::from(urgencies[waiting.index()].0);
        (urgency_on(least) < wanted).then_some(least)
    }

    pub fn plan_alarm(&mut self, core: usize, own: u64, earliest_deadline: u64) -> u64 {
        let is_covered = (0..CORES).any(|other| {
            other != core && self.started[other] && self.alarms[other] <= earliest_deadline
        });
        let alarm = if is_covered {
            own
        } else {
            own.min(earliest_deadline)
        };
        self.alarms[core] = alarm;
        alarm
    }

    pub fn wakes_by(&self, deadline: u64) -> bool {
        (0..CORES).any(|core| self.started[core] && self.alarms[core] <= deadline)
    }

    pub fn is_consistent(&self) -> bool {
        let runs = |process| (0..CORES).filter(move |core| self.running[*core] == Some(process));
        (0..PROCESSES).all(|index| {
            let times = runs(ProcessId::from_index(index)).count();
            times <= 1 && self.taken[index] == (times == 1 || self.frozen[index])
        }) && (0..CORES).all(|core| {
            let is_known = |process: ProcessId| process.index() < PROCESSES;
            self.running[core].is_none_or(|process| self.started[core] && is_known(process))
        })
    }
}
