use super::{Place, Spaces, changes_only_one_word};
use crate::ownership::{Contents, changes_only_one_frame, holds_only_zeros};
use crate::words::{
    a_valid_word_is_not_empty, index_for, is_a_page_for_processes, is_page_address, is_table_word,
    is_valid_word, lets_write, pages_have_their_own_places, target_in,
};
use vstd::prelude::*;

verus! {

pub proof fn a_frame_is_at_a_page_address(start: u64, frame: u16)
    requires
        is_page_address(start),
        start <= 0xFFFF_0000_0000u64,
    ensures
        is_page_address((start + frame * 4096) as u64),
        start + frame * 4096 < 0x1_0000_0000_0000,
{
    assert(start & 0xFFFu64 == 0 && start <= 0xFFFF_0000_0000u64 ==> add(
        start,
        mul(frame as u64, 4096),
    ) & 0xFFFu64 == 0) by (bit_vector);
    assert(start + frame * 4096 < 0x1_0000_0000_0000);
}

impl<const FRAMES: usize, const OWNERS: usize> Spaces<FRAMES, OWNERS> {
    spec fn has_way<Memory: Contents>(
        &self,
        memory: &Memory,
        places: Seq<Place>,
        owner: int,
        address: int,
    ) -> bool {
        forall|level: int|
            1 <= level <= 3 ==> (#[trigger] self.table_on_the_way(memory, owner, address, level)
                matches Some(table) ==> {
                &&& table < FRAMES
                &&& self.owner_at(table as int) == Some(owner as nat)
                &&& places[table as int].level == level
                &&& level > 1 ==> {
                    &&& places[table as int].index == index_for(level - 1, address)
                    &&& self.table_on_the_way(memory, owner, address, level - 1) == Some(
                        places[table as int].parent,
                    )
                }
            })
    }

    proof fn every_way_is_ones_own<Memory: Contents>(
        &self,
        memory: &Memory,
        places: Seq<Place>,
        owner: int,
        address: int,
    )
        requires
            self.is_described_by(memory, places),
            0 <= owner < OWNERS,
        ensures
            self.has_way(memory, places, owner, address),
    {
        let first = self.table_on_the_way(memory, owner, address, 1);
        let second = self.table_on_the_way(memory, owner, address, 2);
        assert(self.roots@[owner] is Some ==> first is Some);
        if let Some(table) = first {
            assert(self.leads_right(memory, places, table as int, index_for(1, address)));
        }
        if let Some(table) = second {
            assert(self.leads_right(memory, places, table as int, index_for(2, address)));
        }
    }

    proof fn what_is_reached_is_right<Memory: Contents>(
        &self,
        memory: &Memory,
        places: Seq<Place>,
        owner: int,
        address: int,
    )
        requires
            self.is_described_by(memory, places),
            0 <= owner < OWNERS,
        ensures
            self.reach(memory, owner, address) matches Some(word) ==> {
                &&& is_valid_word(word)
                &&& is_a_page_for_processes(word)
                &&& Self::frame_in(memory, target_in(word)) matches Some(frame) ==> {
                    &&& lets_write(word)
                    &&& frame < FRAMES
                    &&& self.owner_at(frame as int) == Some(owner as nat)
                    &&& places[frame as int].level == 4
                }
            },
    {
        self.every_way_is_ones_own(memory, places, owner, address);
        if let Some(table) = self.table_on_the_way(memory, owner, address, 3) {
            assert(self.leads_right(memory, places, table as int, index_for(3, address)));
        }
    }

    pub proof fn a_table_leads_to_a_frame<Memory: Contents>(
        &self,
        memory: &Memory,
        owner: int,
        address: int,
        level: int,
    )
        requires
            self.is_valid(memory),
            0 <= owner < OWNERS,
            1 <= level <= 2,
        ensures
            self.table_on_the_way(memory, owner, address, level) matches Some(table) ==> {
                is_valid_word(memory.word(table, index_for(level, address))) ==> {
                    &&& self.table_on_the_way(memory, owner, address, level + 1) is Some
                    &&& self.table_on_the_way(memory, owner, address, level + 1)
                        == Self::frame_in(
                        memory,
                        target_in(memory.word(table, index_for(level, address))),
                    )
                }
            },
    {
        let places = choose|places: Seq<Place>| self.is_described_by(memory, places);
        self.every_way_is_ones_own(memory, places, owner, address);
        if let Some(table) = self.table_on_the_way(memory, owner, address, level) {
            assert(self.leads_right(memory, places, table as int, index_for(level, address)));
        }
    }

    pub proof fn processes_are_apart<Memory: Contents>(
        &self,
        memory: &Memory,
        owner: int,
        address: int,
    )
        requires
            self.is_valid(memory),
            0 <= owner < OWNERS,
        ensures
            self.reach(memory, owner, address) matches Some(word) ==> {
                &&& is_a_page_for_processes(word)
                &&& Self::frame_in(memory, target_in(word)) matches Some(frame) ==> {
                    &&& lets_write(word)
                    &&& frame < FRAMES
                    &&& self.owner_at(frame as int) == Some(owner as nat)
                    &&& forall|other: int, place: int, level: int|
                        0 <= other < OWNERS && 1 <= level <= 3
                            ==> #[trigger] self.table_on_the_way(memory, other, place, level)
                            != Some(frame)
                    &&& forall|other: int, place: int|
                        0 <= other < OWNERS && other != owner ==> (#[trigger] self.reach(
                            memory,
                            other,
                            place,
                        ) matches Some(theirs) ==> Self::frame_in(memory, target_in(theirs))
                            != Some(frame))
                }
            },
    {
        let places = choose|places: Seq<Place>| self.is_described_by(memory, places);
        self.what_is_reached_is_right(memory, places, owner, address);
        assert forall|other: int, place: int, level: int|
            0 <= other < OWNERS && 1 <= level <= 3 implies (
        #[trigger] self.table_on_the_way(memory, other, place, level) matches Some(table)
            ==> places[table as int].level == level) by {
            self.every_way_is_ones_own(memory, places, other, place);
        }
        assert forall|other: int, place: int| 0 <= other < OWNERS implies (
        #[trigger] self.reach(memory, other, place) matches Some(theirs) ==> (
        Self::frame_in(memory, target_in(theirs)) matches Some(frame) ==> self.owner_at(
            frame as int,
        ) == Some(other as nat))) by {
            self.what_is_reached_is_right(memory, places, other, place);
        }
    }

    pub open spec fn is_written_by_processes_or_free<Memory: Contents>(
        &self,
        memory: &Memory,
        frame: int,
    ) -> bool {
        ||| self.owner_at(frame) is None
        ||| exists|owner: int, address: int|
            0 <= owner < OWNERS && (#[trigger] self.reach(memory, owner, address) matches Some(word)
                && Self::frame_in(memory, target_in(word)) == Some(frame as nat))
    }

    pub proof fn nothing_that_processes_write_lets_them_reach_more<Memory: Contents>(
        &self,
        before: &Memory,
        after: &Memory,
    )
        requires
            self.is_valid(before),
            after.start() == before.start(),
            forall|frame: nat, index: int|
                frame < FRAMES && !self.is_written_by_processes_or_free(before, frame as int)
                    ==> #[trigger] after.word(frame, index) == before.word(frame, index),
        ensures
            self.is_valid(after),
            self.nobody_reaches_anything_else(after, self, before),
    {
        let places = choose|places: Seq<Place>| self.is_described_by(before, places);
        assert forall|frame: int, index: int|
            0 <= frame < FRAMES && 0 <= index < 512 implies #[trigger] self.leads_right(
            after,
            places,
            frame,
            index,
        ) by {
            assert(self.leads_right(before, places, frame, index));
            if self.owner_at(frame) is Some && places[frame].level <= 3 {
                self.nobody_writes_a_table(before, places, frame);
                assert(after.word(frame as nat, index) == before.word(frame as nat, index));
            }
        }
        assert(self.is_described_by(after, places));
        assert forall|owner: int, address: int|
            0 <= owner < OWNERS && 0 <= address < 0x80_0000_0000 implies #[trigger] self.reach(
            after,
            owner,
            address,
        ) == self.reach(before, owner, address) by {
            self.a_way_through_unchanged_tables_stays(before, after, places, owner, address);
        }
    }

    proof fn a_way_through_unchanged_tables_stays<Memory: Contents>(
        &self,
        before: &Memory,
        after: &Memory,
        places: Seq<Place>,
        owner: int,
        address: int,
    )
        requires
            self.is_described_by(before, places),
            0 <= owner < OWNERS,
            after.start() == before.start(),
            forall|frame: nat, index: int|
                frame < FRAMES && !self.is_written_by_processes_or_free(before, frame as int)
                    ==> #[trigger] after.word(frame, index) == before.word(frame, index),
        ensures
            self.reach(after, owner, address) == self.reach(before, owner, address),
    {
        self.every_way_is_ones_own(before, places, owner, address);
        let first = self.table_on_the_way(before, owner, address, 1);
        let second = self.table_on_the_way(before, owner, address, 2);
        let third = self.table_on_the_way(before, owner, address, 3);
        if let Some(table) = first {
            self.nobody_writes_a_table(before, places, table as int);
            assert(after.word(table, index_for(1, address)) == before.word(
                table,
                index_for(1, address),
            ));
        }
        if let Some(table) = second {
            self.nobody_writes_a_table(before, places, table as int);
            assert(after.word(table, index_for(2, address)) == before.word(
                table,
                index_for(2, address),
            ));
        }
        if let Some(table) = third {
            self.nobody_writes_a_table(before, places, table as int);
            assert(after.word(table, index_for(3, address)) == before.word(
                table,
                index_for(3, address),
            ));
        }
    }

    pub proof fn a_root_is_a_frame<Memory: Contents>(&self, memory: &Memory, owner: int)
        requires
            self.is_valid(memory),
            0 <= owner < OWNERS,
        ensures
            self.root(owner) matches Some(root) ==> root < FRAMES,
    {
        let places = choose|places: Seq<Place>| self.is_described_by(memory, places);
        self.every_way_is_ones_own(memory, places, owner, 0);
        assert(self.table_on_the_way(memory, owner, 0, 1) == self.root(owner));
    }

    pub proof fn unused_spaces_are_valid<Memory: Contents>(&self, memory: &Memory)
        requires
            self.is_unused(),
        ensures
            self.is_valid(memory),
    {
        let places = Seq::new(FRAMES as nat, |frame: int| Place { level: 1, parent: 0, index: 0 });
        assert forall|frame: int, index: int|
            0 <= frame < FRAMES && 0 <= index < 512 implies #[trigger] self.leads_right(
            memory,
            places,
            frame,
            index,
        ) by {
            assert(self.owner_at(frame) is None);
        }
        assert forall|owner: int| 0 <= owner < OWNERS implies #[trigger] self.roots@[owner] is None by {
            assert(self.root(owner) is None);
        }
        assert(self.is_described_by(memory, places));
    }

    pub proof fn a_new_quota_changes_no_space<Memory: Contents>(
        &self,
        before: &Self,
        memory: &Memory,
    )
        requires
            before.is_valid(memory),
            self.has_the_spaces_of(before),
        ensures
            self.is_valid(memory),
            self.nobody_reaches_anything_else(memory, before, memory),
    {
        let places = choose|places: Seq<Place>| before.is_described_by(memory, places);
        assert forall|frame: int, index: int|
            0 <= frame < FRAMES && 0 <= index < 512 implies #[trigger] self.leads_right(
            memory,
            places,
            frame,
            index,
        ) by {
            assert(before.leads_right(memory, places, frame, index));
        }
        assert(self.is_described_by(memory, places));
    }

    proof fn nobody_writes_a_table<Memory: Contents>(
        &self,
        memory: &Memory,
        places: Seq<Place>,
        frame: int,
    )
        requires
            self.is_described_by(memory, places),
            0 <= frame < FRAMES,
            self.owner_at(frame) is Some,
            places[frame].level <= 3,
        ensures
            !self.is_written_by_processes_or_free(memory, frame),
    {
        if self.is_written_by_processes_or_free(memory, frame) {
            let (owner, address) = choose|owner: int, address: int|
                0 <= owner < OWNERS && (#[trigger] self.reach(memory, owner, address) matches Some(
                    word,
                ) && Self::frame_in(memory, target_in(word)) == Some(frame as nat));
            self.what_is_reached_is_right(memory, places, owner, address);
        }
    }
}

pub(super) proof fn a_new_table_shows_nothing<
    Memory: Contents,
    const FRAMES: usize,
    const OWNERS: usize,
>(
    (before, old_memory): (&Spaces<FRAMES, OWNERS>, &Memory),
    cleared: &Memory,
    (after, memory): (&Spaces<FRAMES, OWNERS>, &Memory),
    (owner, address, level): (int, int, int),
    created: nat,
    written: u64,
)
    requires
        before.is_valid(old_memory),
        0 <= owner < OWNERS,
        1 <= level <= 2,
        after.frames.is_well_formed(),
        after.roots == before.roots,
        before.table_on_the_way(old_memory, owner, address, level) is Some,
        is_added(before, after, owner, created),
        holds_only_zeros(cleared, created),
        changes_only_one_frame(old_memory, cleared, created),
        ({
            let table = before.table_on_the_way(old_memory, owner, address, level).unwrap();
            &&& !is_valid_word(old_memory.word(table, index_for(level, address)))
            &&& changes_only_one_word(cleared, memory, table, index_for(level, address), written)
        }),
        is_table_word(written),
        is_valid_word(written),
        Spaces::<FRAMES, OWNERS>::frame_in(old_memory, target_in(written)) == Some(created),
    ensures
        after.is_valid(memory),
        after.nobody_reaches_anything_else(memory, before, old_memory),
        after.table_on_the_way(memory, owner, address, level + 1) == Some(created),
{
    a_valid_word_is_not_empty();
    let places = choose|places: Seq<Place>| before.is_described_by(old_memory, places);
    let table = before.table_on_the_way(old_memory, owner, address, level).unwrap();
    let index = index_for(level, address);
    let now = places.update(created as int, Place { level: level + 1, parent: table, index });
    before.every_way_is_ones_own(old_memory, places, owner, address);
    assert(table != created);
    assert forall|frame: int, at: int|
        0 <= frame < FRAMES && 0 <= at < 512 implies #[trigger] after.leads_right(
        memory,
        now,
        frame,
        at,
    ) by {
        assert(before.leads_right(old_memory, places, frame, at));
        assert(after.owner_at(frame) == after.frames.owner_at(frame));
        if frame == created {
            assert(cleared.word(created, at) == 0);
        }
        let next = Spaces::<FRAMES, OWNERS>::frame_in(memory, target_in(memory.word(frame as nat, at)));
        if let Some(next) = next {
            assert(after.owner_at(next as int) == after.frames.owner_at(next as int));
        }
    }
    assert forall|other: int| 0 <= other < OWNERS implies (
    #[trigger] after.roots@[other] matches Some(root) ==> {
        &&& root.0 < FRAMES
        &&& after.frames.owner_at(root.0 as int) == Some(other as nat)
        &&& now[root.0 as int].level == 1
    }) by {
        if let Some(root) = before.roots@[other] {
            assert(after.owner_at(root.0 as int) == before.owner_at(root.0 as int));
        }
    }
    assert(after.is_described_by(memory, now));
    assert forall|other: int, place: int|
        0 <= other < OWNERS && 0 <= place < 0x80_0000_0000 implies #[trigger] after.reach(
        memory,
        other,
        place,
    ) == before.reach(old_memory, other, place) by {
        before.every_way_is_ones_own(old_memory, places, other, place);
        let first = before.table_on_the_way(old_memory, other, place, 1);
        let second = before.table_on_the_way(old_memory, other, place, 2);
        let third = before.table_on_the_way(old_memory, other, place, 3);
        assert(first != Some(created) && second != Some(created) && third != Some(created));
        assert(cleared.word(created, index_for(2, place)) == 0);
        assert(cleared.word(created, index_for(3, place)) == 0);
    }
    let first = before.table_on_the_way(old_memory, owner, address, 1);
    assert(first != Some(created));
}

pub open spec fn is_added<const FRAMES: usize, const OWNERS: usize>(
    before: &Spaces<FRAMES, OWNERS>,
    after: &Spaces<FRAMES, OWNERS>,
    owner: int,
    added: nat,
) -> bool {
    &&& added < FRAMES
    &&& before.owner_at(added as int) is None
    &&& after.owner_at(added as int) == Some(owner as nat)
    &&& forall|other: int|
        0 <= other < FRAMES && other != added ==> #[trigger] after.owner_at(other)
            == before.owner_at(other)
}

pub(super) proof fn a_new_root_shows_nothing<
    Memory: Contents,
    const FRAMES: usize,
    const OWNERS: usize,
>(
    (before, old_memory): (&Spaces<FRAMES, OWNERS>, &Memory),
    (after, memory): (&Spaces<FRAMES, OWNERS>, &Memory),
    owner: int,
    created: nat,
)
    requires
        before.is_valid(old_memory),
        0 <= owner < OWNERS,
        owner <= 0xFFFF,
        after.frames.is_well_formed(),
        before.root(owner) is None,
        after.root(owner) == Some(created),
        forall|other: int|
            0 <= other < OWNERS && other != owner ==> #[trigger] after.roots@[other]
                == before.roots@[other],
        is_added(before, after, owner, created),
        holds_only_zeros(memory, created),
        changes_only_one_frame(old_memory, memory, created),
    ensures
        after.is_valid(memory),
        after.nobody_reaches_anything_else(memory, before, old_memory),
{
    a_valid_word_is_not_empty();
    let places = choose|places: Seq<Place>| before.is_described_by(old_memory, places);
    let now = places.update(created as int, Place { level: 1, parent: 0, index: 0 });
    assert forall|frame: int, at: int|
        0 <= frame < FRAMES && 0 <= at < 512 implies #[trigger] after.leads_right(
        memory,
        now,
        frame,
        at,
    ) by {
        assert(before.leads_right(old_memory, places, frame, at));
        assert(after.owner_at(frame) == after.frames.owner_at(frame));
        if frame == created {
            assert(memory.word(created, at) == 0);
        }
        let next = Spaces::<FRAMES, OWNERS>::frame_in(
            memory,
            target_in(memory.word(frame as nat, at)),
        );
        if let Some(next) = next {
            assert(after.owner_at(next as int) == after.frames.owner_at(next as int));
        }
    }
    assert forall|other: int| 0 <= other < OWNERS implies (
    #[trigger] after.roots@[other] matches Some(root) ==> {
        &&& root.0 < FRAMES
        &&& after.frames.owner_at(root.0 as int) == Some(other as nat)
        &&& now[root.0 as int].level == 1
    }) by {
        if let Some(root) = before.roots@[other] {
            assert(after.owner_at(root.0 as int) == before.owner_at(root.0 as int));
        }
        assert(after.owner_at(created as int) == Some(owner as nat));
    }
    assert(after.is_described_by(memory, now));
    assert forall|other: int, place: int|
        0 <= other < OWNERS && 0 <= place < 0x80_0000_0000 implies #[trigger] after.reach(
        memory,
        other,
        place,
    ) == before.reach(old_memory, other, place) by {
        before.every_way_is_ones_own(old_memory, places, other, place);
        let first = before.table_on_the_way(old_memory, other, place, 1);
        let second = before.table_on_the_way(old_memory, other, place, 2);
        let third = before.table_on_the_way(old_memory, other, place, 3);
        assert(first != Some(created) && second != Some(created) && third != Some(created));
        assert(memory.word(created, index_for(1, place)) == 0);
        if other != owner {
            assert(after.root(other) == before.root(other));
        }
    }
}

pub proof fn a_closed_space_shows_nothing<
    Memory: Contents,
    const FRAMES: usize,
    const OWNERS: usize,
>(
    before: &Spaces<FRAMES, OWNERS>,
    after: &Spaces<FRAMES, OWNERS>,
    memory: &Memory,
    owner: int,
)
    requires
        before.is_valid(memory),
        0 <= owner,
        after.is_what_closing_leaves(before, owner),
    ensures
        after.is_valid(memory),
        forall|other: int, address: int|
            0 <= other < OWNERS && 0 <= address < 0x80_0000_0000 ==> #[trigger] after.reach(
                memory,
                other,
                address,
            ) == if other == owner {
                None
            } else {
                before.reach(memory, other, address)
            },
        forall|frame: int|
            0 <= frame < FRAMES ==> #[trigger] after.owner_at(frame) != Some(owner as nat),
{
    let places = choose|places: Seq<Place>| before.is_described_by(memory, places);
    assert forall|frame: int, at: int|
        0 <= frame < FRAMES && 0 <= at < 512 implies #[trigger] after.leads_right(
        memory,
        places,
        frame,
        at,
    ) by {
        assert(before.leads_right(memory, places, frame, at));
    }
    assert(after.is_described_by(memory, places));
}

pub(super) proof fn a_new_page_shows_only_itself<
    Memory: Contents,
    const FRAMES: usize,
    const OWNERS: usize,
>(
    (before, old_memory): (&Spaces<FRAMES, OWNERS>, &Memory),
    (after, memory): (&Spaces<FRAMES, OWNERS>, &Memory),
    (owner, address): (int, int),
    gained: Option<nat>,
    written: u64,
)
    requires
        before.is_valid(old_memory),
        0 <= owner < OWNERS,
        0 <= address < 0x40_0000_0000,
        after.frames.is_well_formed(),
        after.roots == before.roots,
        before.table_on_the_way(old_memory, owner, address, 3) is Some,
        match gained {
            Some(added) => is_added(before, after, owner, added) && lets_write(written),
            None => after.frames == before.frames,
        },
        memory.start() == old_memory.start(),
        ({
            let table = before.table_on_the_way(old_memory, owner, address, 3).unwrap();
            &&& !is_valid_word(old_memory.word(table, index_for(3, address)))
            &&& memory.word(table, index_for(3, address)) == written
            &&& forall|frame: nat, index: int|
                Some(frame) != gained && !(frame == table && index == index_for(3, address))
                    ==> #[trigger] memory.word(frame, index) == old_memory.word(frame, index)
        }),
        is_valid_word(written),
        is_a_page_for_processes(written),
        Spaces::<FRAMES, OWNERS>::frame_in(old_memory, target_in(written)) == gained,
    ensures
        after.is_valid(memory),
        before.reach(old_memory, owner, address) is None,
        before.table_on_the_way(old_memory, owner, address, 3) != gained,
        after.reach(memory, owner, address) == Some(written),
        after.only_one_page_changes(memory, before, old_memory, (owner, address)),
{
    let places = choose|places: Seq<Place>| before.is_described_by(old_memory, places);
    let table = before.table_on_the_way(old_memory, owner, address, 3).unwrap();
    let index = index_for(3, address);
    let now = match gained {
        Some(added) => places.update(added as int, Place { level: 4, parent: table, index }),
        None => places,
    };
    before.every_way_is_ones_own(old_memory, places, owner, address);
    assert forall|frame: int, at: int|
        0 <= frame < FRAMES && 0 <= at < 512 implies #[trigger] after.leads_right(
        memory,
        now,
        frame,
        at,
    ) by {
        assert(before.leads_right(old_memory, places, frame, at));
        assert(after.owner_at(frame) == after.frames.owner_at(frame));
        let next = Spaces::<FRAMES, OWNERS>::frame_in(
            memory,
            target_in(memory.word(frame as nat, at)),
        );
        if let Some(next) = next {
            assert(after.owner_at(next as int) == after.frames.owner_at(next as int));
        }
    }
    assert forall|other: int| 0 <= other < OWNERS implies (
    #[trigger] after.roots@[other] matches Some(root) ==> {
        &&& root.0 < FRAMES
        &&& after.frames.owner_at(root.0 as int) == Some(other as nat)
        &&& now[root.0 as int].level == 1
    }) by {
        if let Some(root) = before.roots@[other] {
            assert(after.owner_at(root.0 as int) == before.owner_at(root.0 as int));
        }
    }
    assert(after.is_described_by(memory, now));
    assert forall|other: int, place: int|
        0 <= other < OWNERS && 0 <= place < 0x80_0000_0000 && !(other == owner && place / 4096
            == address / 4096) implies #[trigger] after.reach(memory, other, place)
        == before.reach(old_memory, other, place) by {
        before.every_way_is_ones_own(old_memory, places, other, place);
        pages_have_their_own_places(place, address);
        let first = before.table_on_the_way(old_memory, other, place, 1);
        let second = before.table_on_the_way(old_memory, other, place, 2);
        let third = before.table_on_the_way(old_memory, other, place, 3);
        if let Some(added) = gained {
            assert(first != Some(added) && second != Some(added) && third != Some(added));
        }
        assert(first != Some(table) && second != Some(table));
    }
    let first = before.table_on_the_way(old_memory, owner, address, 1);
    let second = before.table_on_the_way(old_memory, owner, address, 2);
    assert(first != Some(table) && second != Some(table));
    if let Some(added) = gained {
        assert(first != Some(added) && second != Some(added) && table != added);
    }
}

pub(super) proof fn a_page_taken_back_is_gone<
    Memory: Contents,
    const FRAMES: usize,
    const OWNERS: usize,
>(
    (before, old_memory): (&Spaces<FRAMES, OWNERS>, &Memory),
    (after, memory): (&Spaces<FRAMES, OWNERS>, &Memory),
    (owner, address): (int, int),
    given: nat,
)
    requires
        before.is_valid(old_memory),
        0 <= owner < OWNERS,
        0 <= address < 0x40_0000_0000,
        after.frames.is_well_formed(),
        after.roots == before.roots,
        before.reach(old_memory, owner, address) matches Some(word) && Spaces::<
            FRAMES,
            OWNERS,
        >::frame_in(old_memory, target_in(word)) == Some(given),
        given < FRAMES,
        after.owner_at(given as int) is None,
        forall|other: int|
            0 <= other < FRAMES && other != given ==> #[trigger] after.owner_at(other)
                == before.owner_at(other),
        changes_only_one_word(
            old_memory,
            memory,
            before.table_on_the_way(old_memory, owner, address, 3).unwrap(),
            index_for(3, address),
            0,
        ),
    ensures
        after.is_valid(memory),
        after.reach(memory, owner, address) is None,
        after.only_one_page_changes(memory, before, old_memory, (owner, address)),
{
    a_valid_word_is_not_empty();
    let places = choose|places: Seq<Place>| before.is_described_by(old_memory, places);
    let table = before.table_on_the_way(old_memory, owner, address, 3).unwrap();
    let index = index_for(3, address);
    before.every_way_is_ones_own(old_memory, places, owner, address);
    assert(before.leads_right(old_memory, places, table as int, index));
    assert(places[given as int] == Place { level: 4, parent: table, index });
    assert forall|frame: int, at: int|
        0 <= frame < FRAMES && 0 <= at < 512 implies #[trigger] after.leads_right(
        memory,
        places,
        frame,
        at,
    ) by {
        assert(before.leads_right(old_memory, places, frame, at));
        assert(after.owner_at(frame) == after.frames.owner_at(frame));
        let next = Spaces::<FRAMES, OWNERS>::frame_in(
            memory,
            target_in(memory.word(frame as nat, at)),
        );
        if let Some(next) = next {
            assert(after.owner_at(next as int) == after.frames.owner_at(next as int));
        }
    }
    assert forall|other: int| 0 <= other < OWNERS implies (
    #[trigger] after.roots@[other] matches Some(root) ==> {
        &&& root.0 < FRAMES
        &&& after.frames.owner_at(root.0 as int) == Some(other as nat)
        &&& places[root.0 as int].level == 1
    }) by {
        if let Some(root) = before.roots@[other] {
            assert(after.owner_at(root.0 as int) == before.owner_at(root.0 as int));
        }
    }
    assert(after.is_described_by(memory, places));
    assert forall|other: int, place: int|
        0 <= other < OWNERS && 0 <= place < 0x80_0000_0000 && !(other == owner && place / 4096
            == address / 4096) implies #[trigger] after.reach(memory, other, place)
        == before.reach(old_memory, other, place) by {
        before.every_way_is_ones_own(old_memory, places, other, place);
        pages_have_their_own_places(place, address);
        let first = before.table_on_the_way(old_memory, other, place, 1);
        let second = before.table_on_the_way(old_memory, other, place, 2);
        assert(first != Some(table) && second != Some(table));
    }
    let first = before.table_on_the_way(old_memory, owner, address, 1);
    let second = before.table_on_the_way(old_memory, owner, address, 2);
    assert(first != Some(table) && second != Some(table));
}

}
