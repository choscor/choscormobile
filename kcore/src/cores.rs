use crate::capability::ProcessId;
use crate::system::Urgency;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Cores<const CORES: usize, const PROCESSES: usize> {
    pub(crate) started: [bool; CORES],
    pub(crate) running: [Option<ProcessId>; CORES],
    pub(crate) taken: [bool; PROCESSES],
    pub(crate) alarms: [u64; CORES],
}

impl<const CORES: usize, const PROCESSES: usize> Cores<CORES, PROCESSES> {
    #[must_use]
    pub const fn none_started() -> Self {
        Self {
            started: [false; CORES],
            running: [None; CORES],
            taken: [false; PROCESSES],
            alarms: [u64::MAX; CORES],
        }
    }

    pub const fn start(&mut self, core: usize) {
        self.started[core] = true;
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
            self.taken[process.index()] = false;
        }
        process
    }

    pub fn core_of(&self, process: ProcessId) -> Option<usize> {
        self.running
            .iter()
            .position(|running| *running == Some(process))
    }

    pub fn others_started(&self, core: usize) -> bool {
        (0..CORES).any(|other| other != core && self.started[other])
    }

    pub fn core_for(&self, waiting: ProcessId, urgencies: &[Urgency; PROCESSES]) -> Option<usize> {
        let urgency_on = |core: usize| {
            self.running[core].map_or(0, |process| 1 + u16::from(urgencies[process.index()].0))
        };
        let least = (0..CORES)
            .filter(|core| self.started[*core])
            .min_by_key(|core| urgency_on(*core))?;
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
            times == usize::from(self.taken[index])
        }) && (0..CORES).all(|core| {
            let is_known = |process: ProcessId| process.index() < PROCESSES;
            self.running[core].is_none_or(|process| self.started[core] && is_known(process))
        })
    }
}
