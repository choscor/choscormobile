use crate::capability::{EndpointId, ProcessId};
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg_attr(verus_keep_ghost, verus_verify)]
pub const NEVER: u64 = u64::MAX;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Waits<const PROCESSES: usize, const ENDPOINTS: usize> {
    deadlines: [u64; PROCESSES],
    awaited: [Option<EndpointId>; PROCESSES],
    notices: [bool; ENDPOINTS],
    owes_a_turn: [bool; ENDPOINTS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub enum Turn {
    Notice,
    Caller,
    Nobody,
}

#[cfg(verus_keep_ghost)]
verus! {

impl<const PROCESSES: usize, const ENDPOINTS: usize> Waits<PROCESSES, ENDPOINTS> {
    pub closed spec fn deadline_of(&self, process: int) -> u64 {
        self.deadlines@[process]
    }

    pub closed spec fn awaited_by(&self, process: int) -> Option<EndpointId> {
        self.awaited@[process]
    }

    pub closed spec fn has_notice(&self, endpoint: int) -> bool {
        self.notices@[endpoint]
    }

    pub closed spec fn owes_callers_a_turn(&self, endpoint: int) -> bool {
        self.owes_a_turn@[endpoint]
    }

    pub open spec fn is_waiting(&self, process: int) -> bool {
        self.deadline_of(process) != NEVER || self.awaited_by(process) is Some
    }

    pub open spec fn keeps_waits_except(&self, before: &Self, process: int) -> bool {
        forall|other: int| 0 <= other < PROCESSES && other != process ==> {
            &&& #[trigger] self.deadline_of(other) == before.deadline_of(other)
            &&& self.awaited_by(other) == before.awaited_by(other)
        }
    }

    pub open spec fn keeps_notices_except(&self, before: &Self, endpoint: int) -> bool {
        forall|other: int| 0 <= other < ENDPOINTS && other != endpoint
            ==> #[trigger] self.has_notice(other) == before.has_notice(other)
    }
}

}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<const PROCESSES: usize, const ENDPOINTS: usize> Waits<PROCESSES, ENDPOINTS> {
    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(waits =>
        ensures
            forall|process: int| 0 <= process < PROCESSES ==> !#[trigger] waits.is_waiting(process),
            forall|endpoint: int| 0 <= endpoint < ENDPOINTS
                ==> !#[trigger] waits.has_notice(endpoint),
    ))]
    pub const fn nobody() -> Self {
        Self {
            deadlines: [NEVER; PROCESSES],
            awaited: [None; PROCESSES],
            notices: [false; ENDPOINTS],
            owes_a_turn: [false; ENDPOINTS],
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            process.0 < PROCESSES,
        ensures
            final(self).deadline_of(process.0 as int) == deadline,
            final(self).awaited_by(process.0 as int) == old(self).awaited_by(process.0 as int),
            final(self).keeps_waits_except(old(self), process.0 as int),
            final(self).keeps_notices_except(old(self), -1),
    ))]
    pub const fn wait_until(&mut self, process: ProcessId, deadline: u64) {
        self.deadlines[process.0 as usize] = deadline;
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            process.0 < PROCESSES,
        ensures
            final(self).awaited_by(process.0 as int) == Some(endpoint),
            final(self).deadline_of(process.0 as int) == old(self).deadline_of(process.0 as int),
            final(self).keeps_waits_except(old(self), process.0 as int),
            final(self).keeps_notices_except(old(self), -1),
    ))]
    pub const fn wait_for(&mut self, process: ProcessId, endpoint: EndpointId) {
        self.awaited[process.0 as usize] = Some(endpoint);
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            process.0 < PROCESSES,
        ensures
            !final(self).is_waiting(process.0 as int),
            final(self).keeps_waits_except(old(self), process.0 as int),
            final(self).keeps_notices_except(old(self), -1),
    ))]
    pub const fn stop_waiting(&mut self, process: ProcessId) {
        self.deadlines[process.0 as usize] = NEVER;
        self.awaited[process.0 as usize] = None;
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(woken =>
        requires
            PROCESSES <= 256,
            endpoint.0 < ENDPOINTS,
            receiver matches Some(process) ==> process.0 < PROCESSES,
        ensures
            match woken {
                Some(process) => {
                    &&& process.0 < PROCESSES
                    &&& receiver == Some(process)
                        || old(self).awaited_by(process.0 as int) == Some(endpoint)
                    &&& !final(self).is_waiting(process.0 as int)
                    &&& final(self).keeps_waits_except(old(self), process.0 as int)
                    &&& final(self).keeps_notices_except(old(self), -1)
                },
                None => {
                    &&& receiver is None
                    &&& forall|process: int| 0 <= process < PROCESSES
                        ==> #[trigger] old(self).awaited_by(process) != Some(endpoint)
                    &&& final(self).has_notice(endpoint.0 as int)
                    &&& final(self).keeps_waits_except(old(self), -1)
                    &&& final(self).keeps_notices_except(old(self), endpoint.0 as int)
                },
            },
    ))]
    pub const fn notify(
        &mut self,
        endpoint: EndpointId,
        receiver: Option<ProcessId>,
    ) -> Option<ProcessId> {
        let woken = match receiver {
            Some(process) => Some(process),
            None => self.who_waits_for(endpoint),
        };
        match woken {
            Some(process) => self.stop_waiting(process),
            None => self.notices[endpoint.0 as usize] = true,
        }
        woken
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(found =>
        requires
            PROCESSES <= 256,
        ensures
            match found {
                Some(process) => process.0 < PROCESSES
                    && self.awaited_by(process.0 as int) == Some(endpoint),
                None => forall|process: int| 0 <= process < PROCESSES
                    ==> #[trigger] self.awaited_by(process) != Some(endpoint),
            },
    ))]
    const fn who_waits_for(&self, endpoint: EndpointId) -> Option<ProcessId> {
        let mut process = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                process <= PROCESSES <= 256,
                forall|earlier: int| 0 <= earlier < process
                    ==> #[trigger] self.awaited_by(earlier) != Some(endpoint),
            decreases PROCESSES - process,
        ))]
        while process < PROCESSES {
            if matches!(self.awaited[process], Some(awaited) if awaited.0 == endpoint.0) {
                return Some(ProcessId::from_index(process));
            }
            process += 1;
        }
        None
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(was_there =>
        requires
            endpoint.0 < ENDPOINTS,
        ensures
            was_there == old(self).has_notice(endpoint.0 as int),
            !final(self).has_notice(endpoint.0 as int),
            final(self).keeps_waits_except(old(self), -1),
            final(self).keeps_notices_except(old(self), endpoint.0 as int),
    ))]
    pub const fn take_notice(&mut self, endpoint: EndpointId) -> bool {
        let was_there = self.notices[endpoint.0 as usize];
        self.notices[endpoint.0 as usize] = false;
        was_there
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(turn =>
        requires
            endpoint.0 < ENDPOINTS,
        ensures
            turn is Nobody <==> !old(self).has_notice(endpoint.0 as int),
            turn is Caller ==> has_caller && final(self).has_notice(endpoint.0 as int),
            turn is Notice ==> !final(self).has_notice(endpoint.0 as int),
            turn is Notice <==> final(self).owes_callers_a_turn(endpoint.0 as int),
            has_caller && old(self).owes_callers_a_turn(endpoint.0 as int)
                ==> !(turn is Notice),
            !old(self).owes_callers_a_turn(endpoint.0 as int) ==> !(turn is Caller),
            final(self).keeps_waits_except(old(self), -1),
            final(self).keeps_notices_except(old(self), endpoint.0 as int),
    ))]
    pub const fn whose_turn(&mut self, endpoint: EndpointId, has_caller: bool) -> Turn {
        let place = endpoint.0 as usize;
        let turn = if !self.notices[place] {
            Turn::Nobody
        } else if has_caller && self.owes_a_turn[place] {
            Turn::Caller
        } else {
            self.notices[place] = false;
            Turn::Notice
        };
        self.owes_a_turn[place] = matches!(turn, Turn::Notice);
        turn
    }

    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(late =>
        requires
            PROCESSES <= 256,
        ensures
            match late {
                Some(process) => process.0 < PROCESSES
                    && self.deadline_of(process.0 as int) <= now
                    && self.deadline_of(process.0 as int) != NEVER,
                None => forall|process: int| 0 <= process < PROCESSES ==> {
                    ||| #[trigger] self.deadline_of(process) > now
                    ||| self.deadline_of(process) == NEVER
                },
            },
    ))]
    pub const fn past_deadline(&self, now: u64) -> Option<ProcessId> {
        let mut process = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                process <= PROCESSES <= 256,
                forall|earlier: int| 0 <= earlier < process ==> {
                    ||| #[trigger] self.deadline_of(earlier) > now
                    ||| self.deadline_of(earlier) == NEVER
                },
            decreases PROCESSES - process,
        ))]
        while process < PROCESSES {
            let deadline = self.deadlines[process];
            if deadline <= now && deadline != NEVER {
                return Some(ProcessId::from_index(process));
            }
            process += 1;
        }
        None
    }

    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(earliest =>
        ensures
            forall|process: int| 0 <= process < PROCESSES
                ==> earliest <= #[trigger] self.deadline_of(process),
            earliest == NEVER || exists|process: int| 0 <= process < PROCESSES
                && #[trigger] self.deadline_of(process) == earliest,
    ))]
    pub const fn earliest_deadline(&self) -> u64 {
        let mut earliest = NEVER;
        let mut process = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                process <= PROCESSES,
                forall|earlier: int| 0 <= earlier < process
                    ==> earliest <= #[trigger] self.deadline_of(earlier),
                earliest == NEVER || exists|earlier: int| 0 <= earlier < process
                    && #[trigger] self.deadline_of(earlier) == earliest,
            decreases PROCESSES - process,
        ))]
        while process < PROCESSES {
            if self.deadlines[process] < earliest {
                earliest = self.deadlines[process];
                #[cfg(verus_keep_ghost)]
                proof! { assert(self.deadline_of(process as int) == earliest); }
            }
            process += 1;
        }
        earliest
    }

    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(answer =>
        requires
            process.0 < PROCESSES,
        ensures
            answer == self.is_waiting(process.0 as int),
    ))]
    pub const fn has_wait(&self, process: ProcessId) -> bool {
        self.deadlines[process.0 as usize] != NEVER || self.awaited[process.0 as usize].is_some()
    }
}
