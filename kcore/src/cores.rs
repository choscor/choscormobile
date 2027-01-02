use crate::capability::ProcessId;
use crate::system::Urgency;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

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
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Cores<const CORES: usize, const PROCESSES: usize> {
    pub(crate) started: [bool; CORES],
    pub(crate) slow: [bool; CORES],
    mixed: bool,
    pub(crate) running: [Option<ProcessId>; CORES],
    pub(crate) taken: [bool; PROCESSES],
    pub(crate) frozen: [bool; PROCESSES],
    pub(crate) alarms: [u64; CORES],
}

#[cfg(verus_keep_ghost)]
verus! {

impl<const CORES: usize, const PROCESSES: usize> Cores<CORES, PROCESSES> {
    pub closed spec fn has_core_started(&self, core: int) -> bool {
        self.started@[core]
    }

    pub closed spec fn runs(&self, core: int) -> Option<ProcessId> {
        self.running@[core]
    }

    pub closed spec fn is_taken(&self, process: int) -> bool {
        self.taken@[process]
    }

    pub closed spec fn is_frozen(&self, process: int) -> bool {
        self.frozen@[process]
    }

    pub open spec fn is_on_a_core(&self, process: int) -> bool {
        exists|core: int|
            0 <= core < CORES && #[trigger] self.runs(core) == Some(ProcessId(process as u8))
    }

    pub open spec fn is_valid(&self) -> bool {
        &&& PROCESSES <= 256
        &&& forall|core: int|
            0 <= core < CORES ==> (#[trigger] self.runs(core) matches Some(process)
                ==> process.0 < PROCESSES && self.has_core_started(core))
        &&& forall|one: int, other: int|
            0 <= one < CORES && 0 <= other < CORES && one != other && #[trigger] self.runs(
                one,
            ) is Some ==> self.runs(one) != #[trigger] self.runs(other)
        &&& forall|process: int|
            0 <= process < PROCESSES ==> #[trigger] self.is_taken(process) == (
            self.is_on_a_core(process) || self.is_frozen(process))
    }

    pub open spec fn keeps_cores_except(&self, before: &Self, core: int) -> bool {
        forall|other: int|
            0 <= other < CORES && other != core ==> #[trigger] self.runs(other) == before.runs(
                other,
            )
    }

    proof fn a_change_on_one_core_moves_nobody_else(&self, before: &Self, core: int)
        requires
            before.is_valid(),
            0 <= core < CORES,
            self.keeps_cores_except(before, core),
        ensures
            forall|other: int|
                0 <= other < CORES && other != core ==> #[trigger] self.runs(other) == before.runs(
                    other,
                ),
            forall|process: int|
                0 <= process < PROCESSES ==> (#[trigger] self.is_on_a_core(process) <==> {
                    let named = Some(ProcessId(process as u8));
                    self.runs(core) == named || before.is_on_a_core(process) && before.runs(core)
                        != named
                }),
    {
        assert forall|process: int| 0 <= process < PROCESSES implies (
        #[trigger] self.is_on_a_core(process) <==> {
            let named = Some(ProcessId(process as u8));
            self.runs(core) == named || before.is_on_a_core(process) && before.runs(core) != named
        }) by {
            let named = Some(ProcessId(process as u8));
            if before.is_on_a_core(process) {
                let at = choose|at: int| 0 <= at < CORES && #[trigger] before.runs(at) == named;
                assert(at != core ==> self.runs(at) == named);
            }
            if self.is_on_a_core(process) {
                let at = choose|at: int| 0 <= at < CORES && #[trigger] self.runs(at) == named;
                assert(at != core ==> before.runs(at) == named);
            }
        }
    }

    pub open spec fn keeps_every_core(&self, before: &Self) -> bool {
        forall|core: int| 0 <= core < CORES ==> #[trigger] self.runs(core) == before.runs(core)
    }

    pub open spec fn keeps_started_cores(&self, before: &Self) -> bool {
        forall|core: int|
            0 <= core < CORES ==> #[trigger] self.has_core_started(core)
                == before.has_core_started(core)
    }

    pub open spec fn freezes_only(&self, before: &Self, process: int, is_frozen: bool) -> bool {
        &&& self.is_frozen(process) == is_frozen
        &&& forall|other: int|
            0 <= other < PROCESSES && other != process ==> #[trigger] self.is_frozen(other)
                == before.is_frozen(other)
    }

    pub open spec fn keeps_frozen(&self, before: &Self) -> bool {
        forall|process: int|
            0 <= process < PROCESSES ==> #[trigger] self.is_frozen(process)
                == before.is_frozen(process)
    }
}

}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<const CORES: usize, const PROCESSES: usize> Cores<CORES, PROCESSES> {
    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(cores =>
        requires
            PROCESSES <= 256,
        ensures
            cores.is_valid(),
            forall|core: int| 0 <= core < CORES ==> #[trigger] cores.runs(core) is None,
    ))]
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

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            core < CORES,
        ensures
            final(self).is_valid(),
            final(self).has_core_started(core as int),
            final(self).keeps_every_core(old(self)),
            final(self).keeps_frozen(old(self)),
    ))]
    pub const fn start(&mut self, core: usize, is_slow: bool) {
        self.started[core] = true;
        self.slow[core] = is_slow;
        let (mut has_slow, mut has_fast, mut other) = (false, false, 0);
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                other <= CORES,
            decreases CORES - other,
        ))]
        while other < CORES {
            has_slow = has_slow || self.started[other] && self.slow[other];
            has_fast = has_fast || self.started[other] && !self.slow[other];
            other += 1;
        }
        self.mixed = has_slow && has_fast;
        #[cfg(verus_keep_ghost)]
        proof! {
            self.a_change_on_one_core_moves_nobody_else(old(self), core as int);
            assert forall|other: int| 0 <= other < PROCESSES implies #[trigger] self.is_taken(other)
                == (self.is_on_a_core(other) || self.is_frozen(other)) by {
                assert(old(self).is_taken(other) == (old(self).is_on_a_core(other)
                    || old(self).is_frozen(other)));
                assert(ProcessId(other as u8).0 == other);
            }
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            core < CORES,
            process.0 < PROCESSES,
            old(self).has_core_started(core as int),
            old(self).runs(core as int) is None,
            !old(self).is_taken(process.0 as int),
        ensures
            final(self).is_valid(),
            final(self).runs(core as int) == Some(process),
            final(self).keeps_cores_except(old(self), core as int),
            final(self).keeps_started_cores(old(self)),
            final(self).keeps_frozen(old(self)),
            !final(self).is_frozen(process.0 as int),
    ))]
    pub const fn put(&mut self, core: usize, process: ProcessId) {
        assert!(self.started[core]);
        assert!(self.running[core].is_none() && !self.taken[process.index()]);
        self.running[core] = Some(process);
        self.taken[process.index()] = true;
        #[cfg(verus_keep_ghost)]
        proof! {
            self.a_change_on_one_core_moves_nobody_else(old(self), core as int);
            assert forall|other: int| 0 <= other < PROCESSES implies #[trigger] self.is_taken(other)
                == (self.is_on_a_core(other) || self.is_frozen(other)) by {
                assert(old(self).is_taken(other) == (old(self).is_on_a_core(other)
                    || old(self).is_frozen(other)));
                assert(ProcessId(other as u8).0 == other);
            }
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(process =>
        requires
            old(self).is_valid(),
            core < CORES,
        ensures
            final(self).is_valid(),
            process == old(self).runs(core as int),
            final(self).runs(core as int) is None,
            final(self).keeps_cores_except(old(self), core as int),
            final(self).keeps_started_cores(old(self)),
            final(self).keeps_frozen(old(self)),
    ))]
    pub const fn take(&mut self, core: usize) -> Option<ProcessId> {
        let process = self.running[core];
        self.running[core] = None;
        if let Some(process) = process {
            self.taken[process.index()] = self.frozen[process.index()];
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            self.a_change_on_one_core_moves_nobody_else(old(self), core as int);
            assert forall|other: int| 0 <= other < PROCESSES implies #[trigger] self.is_taken(other)
                == (self.is_on_a_core(other) || self.is_frozen(other)) by {
                assert(old(self).is_taken(other) == (old(self).is_on_a_core(other)
                    || old(self).is_frozen(other)));
                assert(ProcessId(other as u8).0 == other);
            }
        }
        process
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            process.0 < PROCESSES,
        ensures
            final(self).is_valid(),
            final(self).is_taken(process.0 as int),
            final(self).keeps_every_core(old(self)),
            final(self).keeps_started_cores(old(self)),
            final(self).freezes_only(old(self), process.0 as int, true),
    ))]
    pub const fn freeze(&mut self, process: ProcessId) {
        self.frozen[process.index()] = true;
        self.taken[process.index()] = true;
        #[cfg(verus_keep_ghost)]
        proof! {
            if CORES > 0 {
                self.a_change_on_one_core_moves_nobody_else(old(self), 0);
                assert(self.runs(0) == old(self).runs(0));
            }
            assert forall|other: int| 0 <= other < PROCESSES implies #[trigger] self.is_taken(other)
                == (self.is_on_a_core(other) || self.is_frozen(other)) by {
                assert(old(self).is_taken(other) == (old(self).is_on_a_core(other)
                    || old(self).is_frozen(other)));
                assert(ProcessId(other as u8).0 == other);
            }
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_valid(),
            process.0 < PROCESSES,
        ensures
            final(self).is_valid(),
            final(self).is_taken(process.0 as int) == old(self).is_on_a_core(process.0 as int),
            final(self).keeps_every_core(old(self)),
            final(self).keeps_started_cores(old(self)),
            final(self).freezes_only(old(self), process.0 as int, false),
    ))]
    pub const fn thaw(&mut self, process: ProcessId) {
        self.frozen[process.index()] = false;
        #[cfg(verus_keep_ghost)]
        proof! {
            if CORES > 0 {
                self.a_change_on_one_core_moves_nobody_else(old(self), 0);
                assert(self.runs(0) == old(self).runs(0));
            }
        }
        self.taken[process.index()] = self.core_of(process).is_some();
        #[cfg(verus_keep_ghost)]
        proof! {
            if CORES > 0 {
                self.a_change_on_one_core_moves_nobody_else(old(self), 0);
                assert(self.runs(0) == old(self).runs(0));
            }
            assert forall|other: int| 0 <= other < PROCESSES implies #[trigger] self.is_taken(other)
                == (self.is_on_a_core(other) || self.is_frozen(other)) by {
                assert(old(self).is_taken(other) == (old(self).is_on_a_core(other)
                    || old(self).is_frozen(other)));
                assert(ProcessId(other as u8).0 == other);
            }
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(found =>
        ensures
            found matches Some(core) ==> core < CORES && self.runs(core as int) == Some(process),
            found is Some <==> self.is_on_a_core(process.0 as int),
    ))]
    pub const fn core_of(&self, process: ProcessId) -> Option<usize> {
        let mut core = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                core <= CORES,
                forall|before: int|
                    0 <= before < core ==> #[trigger] self.runs(before) != Some(process),
            decreases CORES - core,
        ))]
        while core < CORES {
            if matches!(self.running[core], Some(running) if running.0 == process.0) {
                return Some(core);
            }
            core += 1;
        }
        None
    }
}

impl<const CORES: usize, const PROCESSES: usize> Cores<CORES, PROCESSES> {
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
