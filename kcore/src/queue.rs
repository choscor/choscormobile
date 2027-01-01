use crate::capability::ProcessId;
#[cfg(verus_keep_ghost)]
use crate::model::{a_prefix_has_its_length, filled_fits};
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct WaitQueue<const CAPACITY: usize> {
    pub waiting: [Option<ProcessId>; CAPACITY],
}

impl<const CAPACITY: usize> WaitQueue<CAPACITY> {
    pub fn is_empty(&self) -> bool {
        self.waiting.first().is_none_or(Option::is_none)
    }

    pub fn iter(&self) -> impl Iterator<Item = ProcessId> + '_ {
        self.waiting.iter().filter_map(|entry| *entry)
    }

    pub fn count_of(&self, process: ProcessId) -> usize {
        self.iter().filter(|waiting| *waiting == process).count()
    }

    pub fn has_no_gaps(&self) -> bool {
        self.waiting
            .windows(2)
            .all(|pair| pair[0].is_some() || pair[1].is_none())
    }
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<const CAPACITY: usize> WaitQueue<CAPACITY> {
    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(queue =>
        ensures
            queue.is_packed(),
            queue@.len() == 0,
    ))]
    pub const fn empty() -> Self {
        let queue = Self {
            waiting: [None; CAPACITY],
        };
        #[cfg(verus_keep_ghost)]
        proof! { a_prefix_has_its_length(queue.waiting@, 0); }
        queue
    }

    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(pushed =>
        requires
            old(self).is_packed(),
        ensures
            final(self).is_packed(),
            pushed <==> old(self)@.len() < CAPACITY,
            pushed ==> final(self)@ =~= old(self)@.push(process.0 as nat),
            !pushed ==> final(self)@ == old(self)@,
    ))]
    pub const fn push_last(&mut self, process: ProcessId) -> bool {
        #[cfg(verus_keep_ghost)]
        proof! { filled_fits(self.waiting@); }
        let mut slot = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                slot <= CAPACITY,
                *self == *old(self),
                self.is_packed(),
                slot <= self@.len() <= CAPACITY,
            decreases CAPACITY - slot,
        ))]
        while slot < CAPACITY {
            if self.waiting[slot].is_none() {
                self.waiting[slot] = Some(process);
                #[cfg(verus_keep_ghost)]
                proof! { a_prefix_has_its_length(self.waiting@, slot + 1); }
                return true;
            }
            slot += 1;
        }
        false
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(first =>
        requires
            old(self).is_packed(),
        ensures
            final(self).is_packed(),
            old(self)@.len() == 0 <==> first is None,
            first is None ==> *final(self) == *old(self),
            first is Some ==> first.unwrap().0 == old(self)@[0]
                && final(self)@ =~= old(self)@.skip(1),
    ))]
    pub const fn pop_first(&mut self) -> Option<ProcessId> {
        #[cfg(verus_keep_ghost)]
        proof! { filled_fits(self.waiting@); }
        if CAPACITY == 0 {
            return None;
        }
        let first = self.waiting[0];
        if first.is_some() {
            self.remove_at(0);
        }
        first
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_packed(),
            old(self)@.no_duplicates(),
        ensures
            final(self).is_packed(),
            !old(self)@.contains(process.0 as nat) ==> final(self)@ == old(self)@,
            old(self)@.contains(process.0 as nat) ==> final(self)@
                =~= old(self)@.remove(old(self)@.index_of(process.0 as nat)),
    ))]
    pub const fn remove(&mut self, process: ProcessId) {
        #[cfg(verus_keep_ghost)]
        proof! { filled_fits(self.waiting@); }
        let mut slot = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                slot <= CAPACITY,
                *self == *old(self),
                self.is_packed(),
                self@.no_duplicates(),
                self@.len() <= CAPACITY,
                forall|earlier: int| 0 <= earlier < slot && earlier < self@.len()
                    ==> #[trigger] self@[earlier] != process.0,
            decreases CAPACITY - slot,
        ))]
        while slot < CAPACITY {
            if matches!(self.waiting[slot], Some(waiting) if waiting.0 == process.0) {
                #[cfg(verus_keep_ghost)]
                proof! { assert(self@[slot as int] == process.0 as nat); }
                self.remove_at(slot);
                return;
            }
            slot += 1;
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_packed(),
            removed < old(self)@.len() <= CAPACITY,
        ensures
            final(self).is_packed(),
            final(self)@ =~= old(self)@.remove(removed as int),
    ))]
    const fn remove_at(&mut self, removed: usize) {
        let mut slot = removed;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                removed <= slot < CAPACITY,
                removed < old(self)@.len() <= CAPACITY,
                old(self).is_packed(),
                forall|kept: int| 0 <= kept < removed
                    ==> #[trigger] self.waiting@[kept] == old(self).waiting@[kept],
                forall|moved: int| removed <= moved < slot
                    ==> #[trigger] self.waiting@[moved] == old(self).waiting@[moved + 1],
                forall|waiting: int| slot <= waiting < CAPACITY
                    ==> #[trigger] self.waiting@[waiting] == old(self).waiting@[waiting],
            decreases CAPACITY - slot,
        ))]
        while slot < CAPACITY - 1 {
            self.waiting[slot] = self.waiting[slot + 1];
            slot += 1;
        }
        self.waiting[slot] = None;
        #[cfg(verus_keep_ghost)]
        proof! { a_prefix_has_its_length(self.waiting@, old(self)@.len() - 1); }
    }
}
