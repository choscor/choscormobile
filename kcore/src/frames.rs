use crate::capability::ProcessId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct FrameIndex(pub u16);

impl FrameIndex {
    #[expect(clippy::cast_possible_truncation)]
    pub const fn from_index(index: usize) -> Self {
        assert!(index <= u16::MAX as usize);
        Self(index as u16)
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    UnknownOwner,
    QuotaReached,
    OutOfMemory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
struct FrameRecord {
    owner: Option<ProcessId>,
    next: Option<FrameIndex>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
struct Holding {
    first: Option<FrameIndex>,
    count: u16,
    quota: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct FramePool<const FRAMES: usize, const OWNERS: usize> {
    records: [FrameRecord; FRAMES],
    first_free: Option<FrameIndex>,
    holdings: [Holding; OWNERS],
}

impl<const FRAMES: usize, const OWNERS: usize> FramePool<FRAMES, OWNERS> {
    pub const fn new() -> Self {
        assert!(FRAMES > 0 && FRAMES <= u16::MAX as usize);
        let mut records = [FrameRecord {
            owner: None,
            next: None,
        }; FRAMES];
        let mut index = 0;
        while index + 1 < FRAMES {
            records[index].next = Some(FrameIndex::from_index(index + 1));
            index += 1;
        }
        Self {
            records,
            first_free: Some(FrameIndex(0)),
            holdings: [Holding {
                first: None,
                count: 0,
                quota: 0,
            }; OWNERS],
        }
    }

    pub fn set_quota(&mut self, owner: ProcessId, quota: u16) -> Result<(), FrameError> {
        self.holdings
            .get_mut(owner.index())
            .ok_or(FrameError::UnknownOwner)?
            .quota = quota;
        Ok(())
    }

    pub fn allocate(&mut self, owner: ProcessId) -> Result<FrameIndex, FrameError> {
        let holding = self
            .holdings
            .get_mut(owner.index())
            .ok_or(FrameError::UnknownOwner)?;
        if holding.count >= holding.quota {
            return Err(FrameError::QuotaReached);
        }
        let frame = self.first_free.ok_or(FrameError::OutOfMemory)?;
        let record = &mut self.records[frame.index()];
        self.first_free = record.next;
        *record = FrameRecord {
            owner: Some(owner),
            next: holding.first,
        };
        holding.first = Some(frame);
        holding.count += 1;
        Ok(frame)
    }

    pub fn release_one(&mut self, owner: ProcessId) -> Option<FrameIndex> {
        let holding = self.holdings.get_mut(owner.index())?;
        let frame = holding.first?;
        let record = &mut self.records[frame.index()];
        holding.first = record.next;
        holding.count -= 1;
        *record = FrameRecord {
            owner: None,
            next: self.first_free,
        };
        self.first_free = Some(frame);
        Some(frame)
    }

    pub fn release_all(&mut self, owner: ProcessId) -> u16 {
        let mut released = 0;
        for _ in 0..FRAMES {
            if self.release_one(owner).is_none() {
                break;
            }
            released += 1;
        }
        released
    }

    pub fn owner_of(&self, frame: FrameIndex) -> Option<ProcessId> {
        self.records.get(frame.index())?.owner
    }

    pub fn held_by(&self, owner: ProcessId) -> u16 {
        self.holdings
            .get(owner.index())
            .map_or(0, |holding| holding.count)
    }

    pub fn is_consistent(&self) -> bool {
        let mut listed = 0;
        let Some(free) = self.list_length(self.first_free, None) else {
            return false;
        };
        listed += free;
        for (index, holding) in self.holdings.iter().enumerate() {
            let owner = ProcessId::from_index(index);
            match self.list_length(holding.first, Some(owner)) {
                Some(length) if length == usize::from(holding.count) => listed += length,
                _ => return false,
            }
        }
        listed == FRAMES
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
            if record.owner != expected_owner {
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
