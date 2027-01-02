use crate::capability::ProcessId;
use crate::frames::{FrameError, FrameIndex, FrameMemory, FramePool};
#[cfg(verus_keep_ghost)]
use crate::ownership::{Contents, changes_only_one_frame, holds_only_zeros, named};
use crate::paging::{Descriptor, PAGE_SIZE, PhysicalPage, UserAccess, UserPage, index_at};
#[cfg(verus_keep_ghost)]
use crate::words::{
    a_valid_word_is_not_empty, index_for, is_a_page_for_processes, is_page_address, is_table_word,
    is_user_address, is_valid_word, lets_write, target_in,
};
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
mod apart;
#[cfg(verus_keep_ghost)]
use apart::*;

#[cfg(not(verus_keep_ghost))]
pub trait SpaceMemory: FrameMemory {
    fn first_page(&self) -> PhysicalPage;
    fn read_entry(&self, table: FrameIndex, index: usize) -> Descriptor;
    fn write_entry(&mut self, table: FrameIndex, index: usize, descriptor: Descriptor);
    fn fill(&mut self, frame: FrameIndex, contents: &[u8]);
}

#[cfg(verus_keep_ghost)]
verus! {

pub trait SpaceMemory: FrameMemory {
    fn first_page(&self) -> (first: PhysicalPage)
        ensures
            first.place() == self.start(),
            is_page_address(self.start()),
            self.start() <= 0xFFFF_0000_0000u64,
    ;

    fn read_entry(&self, table: FrameIndex, index: usize) -> (found: Descriptor)
        requires
            index < 512,
        ensures
            found.0 == self.word(table.0 as nat, index as int),
    ;

    fn write_entry(&mut self, table: FrameIndex, index: usize, descriptor: Descriptor)
        requires
            index < 512,
        ensures
            changes_only_one_word(
                old(self),
                final(self),
                table.0 as nat,
                index as int,
                descriptor.0,
            ),
    ;

    fn fill(&mut self, frame: FrameIndex, contents: &[u8])
        ensures
            changes_only_one_frame(old(self), final(self), frame.0 as nat),
    ;
}

pub open spec fn changes_only_one_word<Memory: Contents>(
    before: &Memory,
    after: &Memory,
    table: nat,
    place: int,
    written: u64,
) -> bool {
    &&& after.start() == before.start()
    &&& after.word(table, place) == written
    &&& forall|frame: nat, index: int|
        !(frame == table && index == place) ==> #[trigger] after.word(frame, index)
            == before.word(frame, index)
}

}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub enum SpaceError {
    BadAddress,
    NotOpen,
    AlreadyOpen,
    AlreadyMapped,
    NotYours,
    NoFrame(FrameError),
}

#[derive(Clone, Debug)]
#[cfg_attr(verus_keep_ghost, verus_verify)]
pub struct Spaces<const FRAMES: usize, const OWNERS: usize> {
    frames: FramePool<FRAMES, OWNERS>,
    roots: [Option<FrameIndex>; OWNERS],
}

#[cfg(verus_keep_ghost)]
verus! {

pub struct Place {
    pub level: int,
    pub parent: nat,
    pub index: int,
}

impl<const FRAMES: usize, const OWNERS: usize> Spaces<FRAMES, OWNERS> {
    pub open spec fn frame_in<Memory: Contents>(memory: &Memory, address: u64) -> Option<nat> {
        let distance = address - memory.start();
        if 0 <= distance < FRAMES * 4096 {
            Some((distance / 4096) as nat)
        } else {
            None
        }
    }

    pub closed spec fn owner_at(&self, frame: int) -> Option<nat> {
        self.frames.owner_at(frame)
    }

    pub closed spec fn held(&self, owner: int) -> nat {
        self.frames.held(owner)
    }

    pub closed spec fn root(&self, owner: int) -> Option<nat> {
        named(self.roots@[owner])
    }

    pub open spec fn after<Memory: Contents>(
        memory: &Memory,
        table: Option<nat>,
        index: int,
    ) -> Option<nat> {
        match table {
            Some(table) if is_valid_word(memory.word(table, index)) => Self::frame_in(
                memory,
                target_in(memory.word(table, index)),
            ),
            _ => None,
        }
    }

    pub open spec fn table_on_the_way<Memory: Contents>(
        &self,
        memory: &Memory,
        owner: int,
        address: int,
        level: int,
    ) -> Option<nat> {
        let second = Self::after(memory, self.root(owner), index_for(1, address));
        if level == 1 {
            self.root(owner)
        } else if level == 2 {
            second
        } else {
            Self::after(memory, second, index_for(2, address))
        }
    }

    pub open spec fn reach<Memory: Contents>(
        &self,
        memory: &Memory,
        owner: int,
        address: int,
    ) -> Option<u64> {
        match self.table_on_the_way(memory, owner, address, 3) {
            Some(table) if is_valid_word(memory.word(table, index_for(3, address))) => Some(
                memory.word(table, index_for(3, address)),
            ),
            _ => None,
        }
    }

    pub(crate) closed spec fn belongs(&self, places: Seq<Place>, frame: nat, owner: nat, place: Place) -> bool {
        &&& frame < FRAMES
        &&& self.frames.owner_at(frame as int) == Some(owner)
        &&& places[frame as int] == place
    }

    pub(crate) closed spec fn leads_right<Memory: Contents>(
        &self,
        memory: &Memory,
        places: Seq<Place>,
        frame: int,
        index: int,
    ) -> bool {
        let word = memory.word(frame as nat, index);
        let next = Self::frame_in(memory, target_in(word));
        let level = places[frame].level;
        let place = Place { level: level + 1, parent: frame as nat, index };
        self.frames.owner_at(frame) matches Some(owner) ==> level <= 3 ==> is_valid_word(word)
            ==> if level < 3 {
            &&& is_table_word(word)
            &&& next matches Some(next) && self.belongs(places, next, owner, place)
        } else {
            &&& is_a_page_for_processes(word)
            &&& next matches Some(next) ==> lets_write(word) && self.belongs(
                places,
                next,
                owner,
                place,
            )
        }
    }

    pub(crate) closed spec fn is_described_by<Memory: Contents>(
        &self,
        memory: &Memory,
        places: Seq<Place>,
    ) -> bool {
        &&& places.len() == FRAMES
        &&& forall|owner: int|
            0 <= owner < OWNERS ==> (#[trigger] self.roots@[owner] matches Some(root) ==> {
                &&& root.0 < FRAMES
                &&& self.frames.owner_at(root.0 as int) == Some(owner as nat)
                &&& places[root.0 as int].level == 1
            })
        &&& forall|frame: int, index: int|
            0 <= frame < FRAMES && 0 <= index < 512 ==> #[trigger] self.leads_right(
                memory,
                places,
                frame,
                index,
            )
    }

    pub closed spec fn is_valid<Memory: Contents>(&self, memory: &Memory) -> bool {
        &&& 0 < FRAMES <= 65535
        &&& self.frames.is_well_formed()
        &&& exists|places: Seq<Place>| self.is_described_by(memory, places)
    }

    pub closed spec fn is_unused(&self) -> bool {
        &&& 0 < FRAMES <= 65535
        &&& self.frames.is_well_formed()
        &&& forall|owner: int| 0 <= owner < OWNERS ==> #[trigger] self.root(owner) is None
        &&& forall|frame: int| 0 <= frame < FRAMES ==> #[trigger] self.owner_at(frame) is None
    }

    pub closed spec fn has_frames_in_order(&self) -> bool {
        self.frames.is_well_formed()
    }

    pub closed spec fn has_the_spaces_of(&self, before: &Self) -> bool {
        &&& self.frames.is_well_formed()
        &&& self.frames.records == before.frames.records
        &&& self.roots == before.roots
    }

    pub closed spec fn is_what_closing_leaves(&self, before: &Self, owner: int) -> bool {
        &&& self.frames.is_well_formed()
        &&& owner < OWNERS ==> self.roots@[owner] is None
        &&& forall|other: int|
            0 <= other < OWNERS && other != owner ==> #[trigger] self.roots@[other]
                == before.roots@[other]
        &&& forall|frame: int|
            0 <= frame < FRAMES ==> #[trigger] self.frames.owner_at(frame)
                == if before.frames.owner_at(frame) == Some(owner as nat) {
                None
            } else {
                before.frames.owner_at(frame)
            }
    }

    pub open spec fn nobody_reaches_anything_else<Memory: Contents>(
        &self,
        memory: &Memory,
        before: &Self,
        memory_before: &Memory,
    ) -> bool {
        forall|owner: int, address: int|
            0 <= owner < OWNERS && 0 <= address < 0x80_0000_0000 ==> #[trigger] self.reach(
                memory,
                owner,
                address,
            ) == before.reach(memory_before, owner, address)
    }

    pub open spec fn only_one_page_changes<Memory: Contents>(
        &self,
        memory: &Memory,
        before: &Self,
        memory_before: &Memory,
        changed: (int, int),
    ) -> bool {
        forall|owner: int, address: int|
            0 <= owner < OWNERS && 0 <= address < 0x80_0000_0000 && !(owner == changed.0 && address
                / 4096 == changed.1 / 4096) ==> #[trigger] self.reach(memory, owner, address)
                == before.reach(memory_before, owner, address)
    }

    pub open spec fn nobody_else_loses_a_frame(&self, before: &Self, owner: int) -> bool {
        forall|frame: int|
            0 <= frame < FRAMES ==> {
                ||| #[trigger] self.owner_at(frame) == before.owner_at(frame)
                ||| before.owner_at(frame) is None && self.owner_at(frame) == Some(owner as nat)
            }
    }
}

}

#[cfg_attr(verus_keep_ghost, verus_verify)]
impl<const FRAMES: usize, const OWNERS: usize> Spaces<FRAMES, OWNERS> {
    #[must_use]
    #[cfg_attr(verus_keep_ghost, verus_spec(spaces =>
        requires
            0 < FRAMES <= 65535,
        ensures
            spaces.is_unused(),
    ))]
    pub const fn new() -> Self {
        Self {
            frames: FramePool::new(),
            roots: [None; OWNERS],
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(frame =>
        requires
            FRAMES <= 65535,
        ensures
            named(frame) == Self::frame_in(memory, page.place()),
    ))]
    fn frame_at<Memory: SpaceMemory>(memory: &Memory, page: PhysicalPage) -> Option<FrameIndex> {
        let distance = page.address().checked_sub(memory.first_page().address())?;
        let frame = distance / PAGE_SIZE;
        if frame >= FRAMES as u64 {
            return None;
        }
        Some(FrameIndex::from_index(frame as usize))
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(page =>
        requires
            frame.0 < FRAMES,
        ensures
            is_page_address(page.place()),
            Self::frame_in(memory, page.place()) == Some(frame.0 as nat),
    ))]
    fn page_of<Memory: SpaceMemory>(memory: &Memory, frame: FrameIndex) -> PhysicalPage {
        let start = memory.first_page().address();
        #[cfg(verus_keep_ghost)]
        proof! { a_frame_is_at_a_page_address(start, frame.0); }
        PhysicalPage::new(start + frame.index() as u64 * PAGE_SIZE)
            .expect("the first frame is at the start of a page")
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(outcome =>
        requires
            old(self).is_valid(old(memory)),
            owner.0 < OWNERS,
            1 <= level <= 2,
            address < 0x40_0000_0000,
            table.0 < FRAMES,
            old(self).table_on_the_way(old(memory), owner.0 as int, address as int, level as int)
                == Some(table.0 as nat),
        ensures
            final(self).is_valid(final(memory)),
            final(memory).start() == old(memory).start(),
            final(self).nobody_reaches_anything_else(final(memory), old(self), old(memory)),
            final(self).nobody_else_loses_a_frame(old(self), owner.0 as int),
            outcome matches Ok(next) ==> next.0 < FRAMES && final(self).table_on_the_way(
                final(memory), owner.0 as int, address as int, level + 1) == Some(next.0 as nat),
    ))]
    fn next_table<Memory: SpaceMemory>(
        &mut self,
        owner: ProcessId,
        (level, table): (u32, FrameIndex),
        address: u64,
        memory: &mut Memory,
    ) -> Result<FrameIndex, SpaceError> {
        let index = index_at(level, address);
        let found = memory.read_entry(table, index);
        if found.is_valid() {
            #[cfg(verus_keep_ghost)]
            proof! { self.a_table_leads_to_a_frame(memory, owner.0 as int, address as int, level as int); }
            return Ok(Self::frame_at(memory, found.target()).expect("tables lie in frames"));
        }
        match self.frames.allocate(owner, memory) {
            Err(error) => Err(SpaceError::NoFrame(error)),
            Ok(created) => {
                #[cfg(verus_keep_ghost)]
                proof_decl! { let ghost cleared = *memory; }
                let link = Descriptor::to_table(Self::page_of(memory, created));
                memory.write_entry(table, index, link);
                #[cfg(verus_keep_ghost)]
                proof! {
                    a_new_table_shows_nothing(
                        (old(self), old(memory)),
                        &cleared,
                        (self, memory),
                        (owner.0 as int, address as int, level as int),
                        created.0 as nat,
                        link.0,
                    );
                }
                Ok(created)
            }
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(outcome =>
        requires
            old(self).has_frames_in_order(),
        ensures
            final(self).has_the_spaces_of(old(self)),
    ))]
    pub const fn set_quota(
        &mut self,
        owner: ProcessId,
        guaranteed: u16,
        quota: u16,
    ) -> Result<(), FrameError> {
        self.frames.set_quota(owner, guaranteed, quota)
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(root =>
        requires
            self.is_valid(memory),
        ensures
            owner.0 < OWNERS ==> match self.root(owner.0 as int) {
                Some(frame) => root matches Some(page) && Self::frame_in(memory, page.place())
                    == Some(frame),
                None => root is None,
            },
    ))]
    pub fn root_page<Memory: SpaceMemory>(
        &self,
        owner: ProcessId,
        memory: &Memory,
    ) -> Option<PhysicalPage> {
        if owner.index() >= OWNERS {
            return None;
        }
        #[cfg(verus_keep_ghost)]
        proof! { self.a_root_is_a_frame(memory, owner.0 as int); }
        let root = self.roots[owner.index()]?;
        Some(Self::page_of(memory, root))
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(outcome =>
        requires
            old(self).is_valid(old(memory)),
        ensures
            final(self).is_valid(final(memory)),
            final(memory).start() == old(memory).start(),
            final(self).nobody_reaches_anything_else(final(memory), old(self), old(memory)),
            final(self).nobody_else_loses_a_frame(old(self), owner.0 as int),
            outcome is Ok ==> owner.0 < OWNERS && final(self).root(owner.0 as int) is Some,
    ))]
    pub fn open<Memory: SpaceMemory>(
        &mut self,
        owner: ProcessId,
        memory: &mut Memory,
    ) -> Result<(), SpaceError> {
        if owner.index() < OWNERS && self.roots[owner.index()].is_some() {
            return Err(SpaceError::AlreadyOpen);
        }
        match self.frames.allocate(owner, memory) {
            Err(error) => Err(SpaceError::NoFrame(error)),
            Ok(root) => {
                self.roots[owner.index()] = Some(root);
                #[cfg(verus_keep_ghost)]
                proof! {
                    a_new_root_shows_nothing(
                        (old(self), old(memory)),
                        (self, memory),
                        owner.0 as int,
                        root.0 as nat,
                    );
                }
                Ok(())
            }
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).has_frames_in_order(),
        ensures
            final(self).is_what_closing_leaves(old(self), owner.0 as int),
    ))]
    pub const fn close(&mut self, owner: ProcessId) {
        if owner.index() < OWNERS {
            self.roots[owner.index()] = None;
        }
        self.frames.release_all(owner);
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(outcome =>
        requires
            old(self).is_valid(old(memory)),
            address < 0x40_0000_0000,
        ensures
            final(self).is_valid(final(memory)),
            final(memory).start() == old(memory).start(),
            final(self).nobody_reaches_anything_else(final(memory), old(self), old(memory)),
            final(self).nobody_else_loses_a_frame(old(self), owner.0 as int),
            outcome matches Ok(table) ==> owner.0 < OWNERS && table.0 < FRAMES
                && final(self).table_on_the_way(final(memory), owner.0 as int, address as int, 3)
                == Some(table.0 as nat),
    ))]
    fn last_table<Memory: SpaceMemory>(
        &mut self,
        owner: ProcessId,
        address: u64,
        memory: &mut Memory,
    ) -> Result<FrameIndex, SpaceError> {
        if owner.index() >= OWNERS {
            return Err(SpaceError::NotOpen);
        }
        let Some(root) = self.roots[owner.index()] else {
            return Err(SpaceError::NotOpen);
        };
        #[cfg(verus_keep_ghost)]
        proof! { self.a_table_leads_to_a_frame(memory, owner.0 as int, address as int, 1); }
        let second = self.next_table(owner, (1, root), address, memory)?;
        self.next_table(owner, (2, second), address, memory)
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(found =>
        requires
            self.is_valid(memory),
        ensures
            found matches Some((table, word)) ==> {
                &&& owner.0 < OWNERS
                &&& table.0 < FRAMES
                &&& self.table_on_the_way(memory, owner.0 as int, address as int, 3)
                    == Some(table.0 as nat)
                &&& self.reach(memory, owner.0 as int, address as int) == Some(word.0)
            },
            found is None && owner.0 < OWNERS
                ==> self.reach(memory, owner.0 as int, address as int) is None,
    ))]
    fn find<Memory: SpaceMemory>(
        &self,
        owner: ProcessId,
        address: u64,
        memory: &Memory,
    ) -> Option<(FrameIndex, Descriptor)> {
        if owner.index() >= OWNERS {
            return None;
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            self.a_table_leads_to_a_frame(memory, owner.0 as int, address as int, 1);
            self.a_table_leads_to_a_frame(memory, owner.0 as int, address as int, 2);
        }
        let first = self.roots[owner.index()]?;
        let link = memory.read_entry(first, index_at(1, address));
        if !link.is_valid() {
            return None;
        }
        let second = Self::frame_at(memory, link.target())?;
        let link = memory.read_entry(second, index_at(2, address));
        if !link.is_valid() {
            return None;
        }
        let third = Self::frame_at(memory, link.target())?;
        let found = memory.read_entry(third, index_at(3, address));
        if !found.is_valid() {
            return None;
        }
        Some((third, found))
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(outcome =>
        requires
            old(self).is_valid(old(memory)),
            is_page_address(target.place()),
        ensures
            final(self).is_valid(final(memory)),
            final(memory).start() == old(memory).start(),
            final(self).nobody_else_loses_a_frame(old(self), owner.0 as int),
            outcome is Err ==> final(self).nobody_reaches_anything_else(
                final(memory), old(self), old(memory)),
            outcome is Ok ==> {
                &&& owner.0 < OWNERS
                &&& is_user_address(address)
                &&& old(self).reach(old(memory), owner.0 as int, address as int) is None
                &&& Self::frame_in(old(memory), target.place()) is None
                &&& final(self).reach(final(memory), owner.0 as int, address as int) matches Some(word)
                    && target_in(word) == target.place() && access.is_given_by(word)
                &&& final(self).only_one_page_changes(
                    final(memory), old(self), old(memory), (owner.0 as int, address as int))
            },
    ))]
    pub fn share<Memory: SpaceMemory>(
        &mut self,
        owner: ProcessId,
        address: u64,
        (target, access): (PhysicalPage, UserAccess),
        memory: &mut Memory,
    ) -> Result<(), SpaceError> {
        if UserPage::new(address).is_none() {
            return Err(SpaceError::BadAddress);
        }
        if Self::frame_at(memory, target).is_some() {
            return Err(SpaceError::NotYours);
        }
        let table = self.last_table(owner, address, memory)?;
        let index = index_at(3, address);
        if memory.read_entry(table, index).is_valid() {
            return Err(SpaceError::AlreadyMapped);
        }
        let link = access.descriptor(target);
        #[cfg(verus_keep_ghost)]
        proof_decl! { let ghost (spaces, earlier) = (*self, *memory); }
        memory.write_entry(table, index, link);
        #[cfg(verus_keep_ghost)]
        proof! {
            a_new_page_shows_only_itself(
                (&spaces, &earlier),
                (self, memory),
                (owner.0 as int, address as int),
                None,
                link.0,
            );
        }
        Ok(())
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(outcome =>
        requires
            old(self).is_valid(old(memory)),
        ensures
            final(self).is_valid(final(memory)),
            final(memory).start() == old(memory).start(),
            final(self).nobody_else_loses_a_frame(old(self), owner.0 as int),
            outcome is Err ==> final(self).nobody_reaches_anything_else(
                final(memory), old(self), old(memory)),
            outcome is Ok ==> {
                &&& owner.0 < OWNERS
                &&& is_user_address(address)
                &&& old(self).reach(old(memory), owner.0 as int, address as int) is None
                &&& final(self).reach(final(memory), owner.0 as int, address as int) matches Some(word)
                    && Self::frame_in(final(memory), target_in(word)) matches Some(frame)
                    && old(self).owner_at(frame as int) is None
                    && final(self).owner_at(frame as int) == Some(owner.0 as nat)
                    && (contents@.len() == 0 ==> holds_only_zeros(final(memory), frame))
                &&& final(self).only_one_page_changes(
                    final(memory), old(self), old(memory), (owner.0 as int, address as int))
            },
    ))]
    pub fn add<Memory: SpaceMemory>(
        &mut self,
        owner: ProcessId,
        address: u64,
        contents: &[u8],
        memory: &mut Memory,
    ) -> Result<(), SpaceError> {
        if UserPage::new(address).is_none() {
            return Err(SpaceError::BadAddress);
        }
        let table = self.last_table(owner, address, memory)?;
        let index = index_at(3, address);
        if memory.read_entry(table, index).is_valid() {
            return Err(SpaceError::AlreadyMapped);
        }
        #[cfg(verus_keep_ghost)]
        proof_decl! { let ghost (spaces, earlier) = (*self, *memory); }
        match self.frames.allocate(owner, memory) {
            Err(error) => Err(SpaceError::NoFrame(error)),
            Ok(frame) => {
                if !contents.is_empty() {
                    memory.fill(frame, contents);
                }
                let link = UserAccess::ReadWrite.descriptor(Self::page_of(memory, frame));
                memory.write_entry(table, index, link);
                #[cfg(verus_keep_ghost)]
                proof! {
                    a_new_page_shows_only_itself(
                        (&spaces, &earlier),
                        (self, memory),
                        (owner.0 as int, address as int),
                        Some(frame.0 as nat),
                        link.0,
                    );
                }
                Ok(())
            }
        }
    }

    #[cfg_attr(verus_keep_ghost, verus_spec(outcome =>
        requires
            old(self).is_valid(old(memory)),
        ensures
            final(self).is_valid(final(memory)),
            outcome is Err ==> *final(self) == *old(self) && *final(memory) == *old(memory),
            outcome is Ok ==> {
                &&& owner.0 < OWNERS
                &&& final(self).reach(final(memory), owner.0 as int, address as int) is None
                &&& final(self).only_one_page_changes(
                    final(memory), old(self), old(memory), (owner.0 as int, address as int))
                &&& old(self).reach(old(memory), owner.0 as int, address as int) matches Some(word)
                    && Self::frame_in(old(memory), target_in(word)) matches Some(given)
                    && final(self).owner_at(given as int) is None
                    && forall|frame: int| 0 <= frame < FRAMES && frame != given
                        ==> #[trigger] final(self).owner_at(frame) == old(self).owner_at(frame)
            },
    ))]
    pub fn take_back<Memory: SpaceMemory>(
        &mut self,
        owner: ProcessId,
        address: u64,
        memory: &mut Memory,
    ) -> Result<(), SpaceError> {
        if UserPage::new(address).is_none() {
            return Err(SpaceError::BadAddress);
        }
        let Some((table, found)) = self.find(owner, address, memory) else {
            return Err(SpaceError::BadAddress);
        };
        let Some(frame) = Self::frame_at(memory, found.target()) else {
            return Err(SpaceError::NotYours);
        };
        if !self.frames.release(owner, frame) {
            return Err(SpaceError::NotYours);
        }
        memory.write_entry(table, index_at(3, address), Descriptor(0));
        #[cfg(verus_keep_ghost)]
        proof! {
            a_page_taken_back_is_gone(
                (old(self), old(memory)),
                (self, memory),
                (owner.0 as int, address as int),
                frame.0 as nat,
            );
        }
        Ok(())
    }
}

impl<const FRAMES: usize, const OWNERS: usize> Spaces<FRAMES, OWNERS> {
    pub const fn frames(&self) -> &FramePool<FRAMES, OWNERS> {
        &self.frames
    }

    pub fn is_open(&self, owner: ProcessId) -> bool {
        self.roots.get(owner.index()).is_some_and(Option::is_some)
    }
}

impl<const FRAMES: usize, const OWNERS: usize> Default for Spaces<FRAMES, OWNERS> {
    fn default() -> Self {
        Self::new()
    }
}
