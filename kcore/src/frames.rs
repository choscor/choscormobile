use crate::capability::ProcessId;
#[cfg(verus_keep_ghost)]
pub use crate::ownership::FrameMemory;
#[cfg(verus_keep_ghost)]
use crate::ownership::{
    a_first_frame_is_really_held, a_held_frame_is_claimed, a_new_pool_is_well_formed,
    a_promise_change_keeps_the_pool_well_formed, a_promised_frame_is_free,
    allocating_an_unused_frame_keeps_the_pool_well_formed, allocating_keeps_the_pool_well_formed,
    an_empty_list_means_no_frames, an_unknown_owner_holds_nothing,
    bringing_to_front_keeps_the_pool_well_formed, changes_only_one_frame, holds_only_zeros,
    releasing_keeps_the_pool_well_formed, the_neighbours_of_a_frame_are_known,
};
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct FrameIndex(pub u16);

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl FrameIndex {
    #[cfg_attr(verus_keep_ghost, verus_spec(named =>
        requires
            index <= 65535,
        ensures
            named.0 == index,
    ))]
    #[expect(clippy::cast_possible_truncation)]
    pub const fn from_index(index: usize) -> Self {
        assert!(index <= u16::MAX as usize);
        Self(index as u16)
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(index => ensures index == self.0))]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[cfg(not(verus_keep_ghost))]
pub trait FrameMemory {
    fn clear(&mut self, frame: FrameIndex);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub enum FrameError {
    UnknownOwner,
    QuotaReached,
    OutOfMemory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct FrameRecord {
    pub owner: Option<ProcessId>,
    pub next: Option<FrameIndex>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Holding {
    pub first: Option<FrameIndex>,
    pub count: u16,
    pub guaranteed: u16,
    pub quota: u16,
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl Holding {
    #[cfg_attr(verus_keep_ghost, verus_spec(missing => ensures missing == self.still_promised()))]
    const fn missing(&self) -> u16 {
        self.guaranteed.saturating_sub(self.count)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct FramePool<const FRAMES: usize, const OWNERS: usize> {
    pub records: [FrameRecord; FRAMES],
    pub previous: [FrameIndex; FRAMES],
    pub first_free: Option<FrameIndex>,
    pub first_unused: u16,
    pub claimed: u16,
    pub holdings: [Holding; OWNERS],
}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<const FRAMES: usize, const OWNERS: usize> FramePool<FRAMES, OWNERS> {
    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(pool =>
        requires
            0 < FRAMES <= 65535,
        ensures
            pool.is_well_formed(),
            forall|frame: int| 0 <= frame < FRAMES ==> #[trigger] pool.owner_at(frame) is None,
    ))]
    pub const fn new() -> Self {
        assert!(FRAMES > 0 && FRAMES <= u16::MAX as usize);
        let pool = Self {
            records: [FrameRecord {
                owner: None,
                next: None,
            }; FRAMES],
            previous: [FrameIndex(0); FRAMES],
            first_free: None,
            first_unused: 0,
            claimed: 0,
            holdings: [Holding {
                first: None,
                count: 0,
                guaranteed: 0,
                quota: 0,
            }; OWNERS],
        };
        #[cfg(verus_keep_ghost)]
        proof! { a_new_pool_is_well_formed(pool); }
        pool
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(outcome =>
        requires
            old(self).is_well_formed(),
        ensures
            final(self).is_well_formed(),
            final(self).records == old(self).records,
            owner.0 >= OWNERS <==> outcome == Err::<(), _>(FrameError::UnknownOwner),
            outcome is Err ==> *final(self) == *old(self),
            outcome is Ok ==> {
                &&& final(self).holdings@[owner.0 as int].guaranteed == guaranteed
                &&& final(self).holdings@[owner.0 as int].quota == quota
            },
            owner.0 < OWNERS && guaranteed <= old(self).spare() ==> outcome is Ok,
            forall|other: int| 0 <= other < OWNERS ==> {
                &&& #[trigger] final(self).held(other) == old(self).held(other)
                &&& other != owner.0
                    ==> final(self).holdings@[other] == old(self).holdings@[other]
            },
    ))]
    pub const fn set_quota(
        &mut self,
        owner: ProcessId,
        guaranteed: u16,
        quota: u16,
    ) -> Result<(), FrameError> {
        if owner.index() >= OWNERS {
            return Err(FrameError::UnknownOwner);
        }
        let before = self.holdings[owner.index()];
        let after = Holding {
            first: before.first,
            count: before.count,
            guaranteed,
            quota,
        };
        #[cfg(verus_keep_ghost)]
        proof! { a_promised_frame_is_free(*self, owner.0 as int); }
        if after.missing() > before.missing() {
            let more = after.missing() - before.missing();
            if more as usize > FRAMES - self.claimed as usize {
                return Err(FrameError::OutOfMemory);
            }
            self.claimed += more;
        } else {
            self.claimed -= before.missing() - after.missing();
        }
        self.holdings[owner.index()] = after;
        #[cfg(verus_keep_ghost)]
        proof! {
            a_promise_change_keeps_the_pool_well_formed(*old(self), *self, owner.0 as int);
        }
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(outcome =>
        requires
            old(self).is_well_formed(),
        ensures
            final(self).is_well_formed(),
            outcome is Err ==> *final(self) == *old(self) && *final(memory) == *old(memory),
            outcome matches Ok(frame) ==> {
                &&& holds_only_zeros(final(memory), frame.0 as nat)
                &&& changes_only_one_frame(old(memory), final(memory), frame.0 as nat)
                &&& frame.0 < FRAMES
                &&& owner.0 < OWNERS
                &&& old(self).owner_at(frame.0 as int) is None
                &&& final(self).owner_at(frame.0 as int) == Some(owner.0 as nat)
                &&& old(self).held(owner.0 as int) < old(self).holdings@[owner.0 as int].quota
                &&& final(self).held(owner.0 as int) == old(self).held(owner.0 as int) + 1
                &&& final(self).nobody_else_changes(old(self), owner.0 as int)
                &&& forall|other: int| 0 <= other < FRAMES && other != frame.0
                    ==> #[trigger] final(self).owner_at(other) == old(self).owner_at(other)
            },
            owner.0 < OWNERS && old(self).held(owner.0 as int)
                < old(self).holdings@[owner.0 as int].quota && (old(self).held(owner.0 as int)
                < old(self).holdings@[owner.0 as int].guaranteed || old(self).spare() > 0)
                ==> outcome is Ok,
            outcome == Err::<FrameIndex, _>(FrameError::OutOfMemory) ==> old(self).spare() == 0,
    ))]
    pub fn allocate<Memory: FrameMemory>(
        &mut self,
        owner: ProcessId,
        memory: &mut Memory,
    ) -> Result<FrameIndex, FrameError> {
        let frame = self.take(owner)?;
        memory.clear(frame);
        Ok(frame)
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(outcome =>
        requires
            old(self).is_well_formed(),
        ensures
            final(self).is_well_formed(),
            outcome is Err ==> *final(self) == *old(self),
            outcome matches Ok(frame) ==> {
                &&& frame.0 < FRAMES
                &&& owner.0 < OWNERS
                &&& old(self).owner_at(frame.0 as int) is None
                &&& final(self).owner_at(frame.0 as int) == Some(owner.0 as nat)
                &&& old(self).held(owner.0 as int) < old(self).holdings@[owner.0 as int].quota
                &&& final(self).held(owner.0 as int) == old(self).held(owner.0 as int) + 1
                &&& final(self).nobody_else_changes(old(self), owner.0 as int)
                &&& forall|other: int| 0 <= other < FRAMES && other != frame.0
                    ==> #[trigger] final(self).owner_at(other) == old(self).owner_at(other)
            },
            owner.0 < OWNERS && old(self).held(owner.0 as int)
                < old(self).holdings@[owner.0 as int].quota && (old(self).held(owner.0 as int)
                < old(self).holdings@[owner.0 as int].guaranteed || old(self).spare() > 0)
                ==> outcome is Ok,
            outcome == Err::<FrameIndex, _>(FrameError::OutOfMemory) ==> old(self).spare() == 0,
    ))]
    pub(crate) const fn take(&mut self, owner: ProcessId) -> Result<FrameIndex, FrameError> {
        if owner.index() >= OWNERS {
            return Err(FrameError::UnknownOwner);
        }
        #[cfg(verus_keep_ghost)]
        proof! { a_first_frame_is_really_held(*self, owner.0 as int); }
        let holding = self.holdings[owner.index()];
        if holding.count >= holding.quota {
            return Err(FrameError::QuotaReached);
        }
        #[cfg(verus_keep_ghost)]
        proof! { a_promised_frame_is_free(*self, owner.0 as int); }
        let is_guaranteed = holding.count < holding.guaranteed;
        if !is_guaranteed && self.claimed as usize >= FRAMES {
            return Err(FrameError::OutOfMemory);
        }
        let frame = if let Some(frame) = self.first_free {
            self.first_free = self.records[frame.index()].next;
            frame
        } else if (self.first_unused as usize) < FRAMES {
            let frame = FrameIndex(self.first_unused);
            self.first_unused += 1;
            frame
        } else {
            return Err(FrameError::OutOfMemory);
        };
        if !is_guaranteed {
            self.claimed += 1;
        }
        if let Some(first) = holding.first {
            self.previous[first.index()] = frame;
        }
        self.records[frame.index()] = FrameRecord {
            owner: Some(owner),
            next: holding.first,
        };
        self.holdings[owner.index()] = Holding {
            first: Some(frame),
            count: holding.count + 1,
            guaranteed: holding.guaranteed,
            quota: holding.quota,
        };
        #[cfg(verus_keep_ghost)]
        proof! {
            if old(self).first_free is Some {
                allocating_keeps_the_pool_well_formed(*old(self), *self, owner.0 as int);
            } else {
                allocating_an_unused_frame_keeps_the_pool_well_formed(
                    *old(self),
                    *self,
                    owner.0 as int,
                );
            }
        }
        Ok(frame)
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(released =>
        requires
            old(self).is_well_formed(),
        ensures
            final(self).is_well_formed(),
            released is None ==> {
                &&& *final(self) == *old(self)
                &&& owner.0 < OWNERS ==> old(self).held(owner.0 as int) == 0
                &&& forall|frame: int| 0 <= frame < FRAMES
                    ==> #[trigger] old(self).owner_at(frame) != Some(owner.0 as nat)
            },
            released matches Some(frame) ==> {
                &&& released == old(self).holdings@[owner.0 as int].first
                &&& frame.0 < FRAMES
                &&& owner.0 < OWNERS
                &&& old(self).owner_at(frame.0 as int) == Some(owner.0 as nat)
                &&& final(self).owner_at(frame.0 as int) is None
                &&& final(self).held(owner.0 as int) == old(self).held(owner.0 as int) - 1
                &&& final(self).nobody_else_changes(old(self), owner.0 as int)
                &&& forall|other: int| 0 <= other < FRAMES && other != frame.0
                    ==> #[trigger] final(self).owner_at(other) == old(self).owner_at(other)
            },
    ))]
    pub const fn release_one(&mut self, owner: ProcessId) -> Option<FrameIndex> {
        if owner.index() >= OWNERS {
            #[cfg(verus_keep_ghost)]
            proof! { an_unknown_owner_holds_nothing(*self, owner.0 as int); }
            return None;
        }
        #[cfg(verus_keep_ghost)]
        proof! { a_first_frame_is_really_held(*self, owner.0 as int); }
        let holding = self.holdings[owner.index()];
        let Some(frame) = holding.first else {
            #[cfg(verus_keep_ghost)]
            proof! { an_empty_list_means_no_frames(*self, owner.0 as int); }
            return None;
        };
        #[cfg(verus_keep_ghost)]
        proof! { a_held_frame_is_claimed(*self, owner.0 as int); }
        if holding.count > holding.guaranteed {
            self.claimed -= 1;
        }
        self.holdings[owner.index()] = Holding {
            first: self.records[frame.index()].next,
            count: holding.count - 1,
            guaranteed: holding.guaranteed,
            quota: holding.quota,
        };
        self.records[frame.index()] = FrameRecord {
            owner: None,
            next: self.first_free,
        };
        self.first_free = Some(frame);
        #[cfg(verus_keep_ghost)]
        proof! {
            releasing_keeps_the_pool_well_formed(*old(self), *self, owner.0 as int);
        }
        Some(frame)
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).is_well_formed(),
            owner.0 < OWNERS,
            frame.0 < FRAMES,
            old(self).owner_at(frame.0 as int) == Some(owner.0 as nat),
        ensures
            final(self).is_well_formed(),
            final(self).holdings@[owner.0 as int].first == Some(frame),
            final(self).nobody_else_changes(old(self), owner.0 as int),
            final(self).held(owner.0 as int) == old(self).held(owner.0 as int),
            forall|other: int| 0 <= other < FRAMES
                ==> #[trigger] final(self).owner_at(other) == old(self).owner_at(other),
    ))]
    const fn bring_to_front(&mut self, owner: ProcessId, frame: FrameIndex) {
        #[cfg(verus_keep_ghost)]
        proof! { the_neighbours_of_a_frame_are_known(*self, owner.0 as int, frame); }
        let Some(first) = self.holdings[owner.index()].first else {
            return;
        };
        if first.0 == frame.0 {
            return;
        }
        let earlier = self.previous[frame.index()];
        let later = self.records[frame.index()].next;
        self.records[earlier.index()].next = later;
        if let Some(later) = later {
            self.previous[later.index()] = earlier;
        }
        self.records[frame.index()].next = Some(first);
        self.previous[first.index()] = frame;
        self.holdings[owner.index()].first = Some(frame);
        #[cfg(verus_keep_ghost)]
        proof! {
            bringing_to_front_keeps_the_pool_well_formed(*old(self), *self, owner.0 as int, frame);
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(was_released =>
        requires
            old(self).is_well_formed(),
        ensures
            final(self).is_well_formed(),
            was_released <==> frame.0 < FRAMES
                && old(self).owner_at(frame.0 as int) == Some(owner.0 as nat),
            !was_released ==> *final(self) == *old(self),
            was_released ==> {
                &&& owner.0 < OWNERS
                &&& final(self).owner_at(frame.0 as int) is None
                &&& final(self).held(owner.0 as int) == old(self).held(owner.0 as int) - 1
                &&& final(self).nobody_else_changes(old(self), owner.0 as int)
                &&& forall|other: int| 0 <= other < FRAMES && other != frame.0
                    ==> #[trigger] final(self).owner_at(other) == old(self).owner_at(other)
            },
    ))]
    pub const fn release(&mut self, owner: ProcessId, frame: FrameIndex) -> bool {
        if frame.index() >= FRAMES {
            return false;
        }
        let is_held = match self.records[frame.index()].owner {
            Some(holder) => holder.0 == owner.0,
            None => false,
        };
        if !is_held {
            return false;
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            if owner.0 >= OWNERS {
                an_unknown_owner_holds_nothing(*self, owner.0 as int);
                assert(self.owner_at(frame.0 as int) != Some(owner.0 as nat));
            }
        }
        self.bring_to_front(owner, frame);
        let released = self.release_one(owner);
        #[cfg(verus_keep_ghost)]
        proof! { assert(self.owner_at(frame.0 as int) is None); }
        released.is_some()
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(released =>
        requires
            old(self).is_well_formed(),
        ensures
            final(self).is_well_formed(),
            final(self).nobody_else_changes(old(self), owner.0 as int),
            owner.0 < OWNERS ==> {
                &&& released == old(self).held(owner.0 as int)
                &&& final(self).held(owner.0 as int) == 0
            },
            forall|frame: int| 0 <= frame < FRAMES ==> #[trigger] final(self).owner_at(frame)
                == if old(self).owner_at(frame) == Some(owner.0 as nat) {
                    None
                } else {
                    old(self).owner_at(frame)
                },
    ))]
    pub const fn release_all(&mut self, owner: ProcessId) -> u16 {
        let mut released = 0;
        #[cfg_attr(verus_keep_ghost, verus_spec(
            invariant
                self.is_well_formed(),
                self.nobody_else_changes(old(self), owner.0 as int),
                owner.0 < OWNERS ==> released + self.held(owner.0 as int)
                    == old(self).held(owner.0 as int),
                owner.0 >= OWNERS ==> released == 0,
                forall|frame: int| 0 <= frame < FRAMES ==> {
                    ||| #[trigger] self.owner_at(frame) == old(self).owner_at(frame)
                    ||| old(self).owner_at(frame) == Some(owner.0 as nat)
                        && self.owner_at(frame) is None
                },
            ensures
                owner.0 < OWNERS ==> self.held(owner.0 as int) == 0,
                forall|frame: int| 0 <= frame < FRAMES
                    ==> #[trigger] self.owner_at(frame) != Some(owner.0 as nat),
            decreases if owner.0 < OWNERS { self.held(owner.0 as int) } else { 0 },
        ))]
        while self.release_one(owner).is_some() {
            released += 1;
        }
        released
    }
}

impl<const FRAMES: usize, const OWNERS: usize> FramePool<FRAMES, OWNERS> {
    pub fn owner_of(&self, frame: FrameIndex) -> Option<ProcessId> {
        self.records.get(frame.index())?.owner
    }

    pub fn held_by(&self, owner: ProcessId) -> u16 {
        self.holdings
            .get(owner.index())
            .map_or(0, |holding| holding.count)
    }

    pub fn is_consistent(&self) -> bool {
        let Some(free) = self.list_length(self.first_free, None) else {
            return false;
        };
        let unused = self.records.iter().skip(usize::from(self.first_unused));
        let free = free + unused.clone().count();
        let mut listed = free;
        let Some(mut promised) = FRAMES.checked_sub(usize::from(self.claimed)) else {
            return false;
        };
        if !unused
            .clone()
            .all(|record| record.owner.is_none() && record.next.is_none())
            || usize::from(self.first_unused) > FRAMES
        {
            return false;
        }
        for (index, holding) in self.holdings.iter().enumerate() {
            let owner = ProcessId::from_index(index);
            promised += usize::from(holding.missing());
            match self.list_length(holding.first, Some(owner)) {
                Some(length) if length == usize::from(holding.count) => listed += length,
                _ => return false,
            }
        }
        listed == FRAMES && promised == free && self.can_go_back_from_every_frame()
    }

    fn can_go_back_from_every_frame(&self) -> bool {
        self.records.iter().enumerate().all(|(index, record)| {
            let Some(owner) = record.owner else {
                return true;
            };
            let frame = Some(FrameIndex::from_index(index));
            let earlier = self.records.get(self.previous[index].index());
            self.holdings[owner.index()].first == frame
                || earlier
                    .is_some_and(|earlier| earlier.owner == record.owner && earlier.next == frame)
        })
    }

    fn list_length(
        &self,
        first: Option<FrameIndex>,
        expected_owner: Option<ProcessId>,
    ) -> Option<usize> {
        let mut next = first;
        for length in 0..=FRAMES {
            let Some(frame) = next else {
                return Some(length);
            };
            let record = self.records.get(frame.index())?;
            if record.owner != expected_owner || frame.0 >= self.first_unused {
                return None;
            }
            next = record.next;
        }
        None
    }
}

impl<const FRAMES: usize, const OWNERS: usize> Default for FramePool<FRAMES, OWNERS> {
    fn default() -> Self {
        Self::new()
    }
}
