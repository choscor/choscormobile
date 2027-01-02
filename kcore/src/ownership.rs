use crate::capability::ProcessId;
use crate::frames::{FrameIndex, FramePool, FrameRecord, Holding};
use vstd::prelude::*;

verus! {

pub trait Contents: Sized {
    spec fn start(&self) -> u64;

    spec fn word(&self, frame: nat, index: int) -> u64;
}

pub trait FrameMemory: Contents {
    fn clear(&mut self, frame: FrameIndex)
        ensures
            holds_only_zeros(final(self), frame.0 as nat),
            changes_only_one_frame(old(self), final(self), frame.0 as nat),
    ;
}

pub open spec fn holds_only_zeros<Memory: Contents>(memory: &Memory, frame: nat) -> bool {
    forall|index: int| 0 <= index < 512 ==> #[trigger] memory.word(frame, index) == 0
}

pub open spec fn changes_only_one_frame<Memory: Contents>(
    before: &Memory,
    after: &Memory,
    changed: nat,
) -> bool {
    &&& after.start() == before.start()
    &&& forall|frame: nat, index: int|
        frame != changed ==> #[trigger] after.word(frame, index) == before.word(frame, index)
}

pub struct Lists {
    pub free: Seq<nat>,
    pub held: Seq<Seq<nat>>,
}

pub open spec fn named(frame: Option<FrameIndex>) -> Option<nat> {
    match frame {
        Some(frame) => Some(frame.0 as nat),
        None => None,
    }
}

pub open spec fn owner_named(owner: Option<ProcessId>) -> Option<nat> {
    match owner {
        Some(owner) => Some(owner.0 as nat),
        None => None,
    }
}

pub open spec fn entry(list: Seq<nat>, position: int) -> Option<nat> {
    if 0 <= position < list.len() {
        Some(list[position])
    } else {
        None
    }
}

pub open spec fn is_list_of(
    records: Seq<FrameRecord>,
    first: Option<FrameIndex>,
    list: Seq<nat>,
    owner: Option<nat>,
) -> bool {
    &&& named(first) == entry(list, 0)
    &&& list.no_duplicates()
    &&& forall|position: int|
        0 <= position < list.len() ==> {
            &&& (#[trigger] list[position]) < records.len()
            &&& owner_named(records[list[position] as int].owner) == owner
            &&& named(records[list[position] as int].next) == entry(list, position + 1)
        }
}

impl Holding {
    pub open spec fn still_promised(&self) -> nat {
        if self.count < self.guaranteed {
            (self.guaranteed - self.count) as nat
        } else {
            0
        }
    }
}

pub open spec fn all_still_promised(holdings: Seq<Holding>) -> nat
    decreases holdings.len(),
{
    if holdings.len() == 0 {
        0
    } else {
        all_still_promised(holdings.drop_last()) + holdings.last().still_promised()
    }
}

pub open spec fn changes_only_frame(
    before: Seq<FrameRecord>,
    after: Seq<FrameRecord>,
    changed: int,
) -> bool {
    &&& before.len() == after.len()
    &&& 0 <= changed < before.len()
    &&& forall|frame: int|
        0 <= frame < before.len() && frame != changed ==> #[trigger] after[frame] == before[frame]
}

impl<const FRAMES: usize, const OWNERS: usize> FramePool<FRAMES, OWNERS> {
    pub open spec fn holds_list(&self, list: Seq<nat>, owner: int) -> bool {
        &&& is_list_of(self.records@, self.holdings@[owner].first, list, Some(owner as nat))
        &&& self.holdings@[owner].count == list.len()
    }

    pub open spec fn is_described_by(&self, lists: Lists) -> bool {
        &&& 0 < FRAMES <= 65535
        &&& lists.held.len() == OWNERS
        &&& is_list_of(self.records@, self.first_free, lists.free, None)
        &&& self.first_unused <= FRAMES
        &&& self.claimed <= FRAMES
        &&& lists.free.len() + FRAMES - self.first_unused == self.spare() + all_still_promised(
            self.holdings@,
        )
        &&& forall|position: int|
            0 <= position < lists.free.len() ==> #[trigger] lists.free[position]
                < self.first_unused
        &&& forall|frame: int|
            self.first_unused <= frame < FRAMES ==> (#[trigger] self.records@[frame]).owner is None
                && self.records@[frame].next is None
        &&& forall|owner: int|
            0 <= owner < OWNERS ==> self.holds_list(#[trigger] lists.held[owner], owner)
        &&& forall|frame: int|
            0 <= frame < FRAMES ==> match (#[trigger] self.records@[frame]).owner {
                None => self.first_unused <= frame || lists.free.contains(frame as nat),
                Some(owner) => owner.0 < OWNERS && lists.held[owner.0 as int].contains(
                    frame as nat,
                ),
            }
    }

    pub open spec fn knows_what_is_before(&self, frame: int) -> bool {
        self.records@[frame].owner matches Some(owner) ==> {
            let before = self.previous@[frame].0 as int;
            ||| self.holdings@[owner.0 as int].first == Some(FrameIndex(frame as u16))
            ||| before < FRAMES && self.records@[before].owner == Some(owner)
                && self.records@[before].next == Some(FrameIndex(frame as u16))
        }
    }

    pub open spec fn can_go_back(&self) -> bool {
        forall|frame: int| 0 <= frame < FRAMES ==> #[trigger] self.knows_what_is_before(frame)
    }

    #[verifier::opaque]
    pub open spec fn is_well_formed(&self) -> bool {
        &&& self.can_go_back()
        &&& exists|lists: Lists| self.is_described_by(lists)
    }

    pub open spec fn owner_at(&self, frame: int) -> Option<nat> {
        owner_named(self.records@[frame].owner)
    }

    pub open spec fn held(&self, owner: int) -> nat {
        self.holdings@[owner].count as nat
    }

    pub open spec fn nobody_else_changes(&self, before: &Self, owner: int) -> bool {
        &&& forall|other: int|
            0 <= other < OWNERS && other != owner ==> #[trigger] self.holdings@[other]
                == before.holdings@[other]
        &&& forall|other: int|
            0 <= other < OWNERS ==> #[trigger] self.holdings@[other].quota
                == before.holdings@[other].quota && self.holdings@[other].guaranteed
                == before.holdings@[other].guaranteed
    }

    pub open spec fn spare(&self) -> int {
        FRAMES - self.claimed
    }

    pub open spec fn promised_to(&self, owner: int) -> int {
        self.spare() + self.holdings@[owner].still_promised()
    }
}

pub proof fn one_promise_changes_the_sum(before: Seq<Holding>, after: Seq<Holding>, owner: int)
    requires
        before.len() == after.len(),
        0 <= owner < before.len(),
        forall|other: int|
            0 <= other < before.len() && other != owner ==> #[trigger] after[other]
                == before[other],
    ensures
        all_still_promised(before) + after[owner].still_promised() == all_still_promised(after)
            + before[owner].still_promised(),
        all_still_promised(before) >= before[owner].still_promised(),
    decreases before.len(),
{
    let last = before.len() - 1;
    if owner == last {
        assert(before.drop_last() =~= after.drop_last());
    } else {
        assert(after[last] == before[last]);
        one_promise_changes_the_sum(before.drop_last(), after.drop_last(), owner);
    }
}

pub proof fn no_promises_add_up_to_nothing(holdings: Seq<Holding>)
    requires
        forall|owner: int|
            0 <= owner < holdings.len() ==> (#[trigger] holdings[owner]).still_promised() == 0,
    ensures
        all_still_promised(holdings) == 0,
    decreases holdings.len(),
{
    if holdings.len() > 0 {
        assert(holdings.last() == holdings[holdings.len() - 1]);
        no_promises_add_up_to_nothing(holdings.drop_last());
    }
}

pub proof fn different_numbers_below_a_limit_are_few(list: Seq<nat>, limit: nat)
    requires
        list.no_duplicates(),
        forall|position: int| 0 <= position < list.len() ==> #[trigger] list[position] < limit,
    ensures
        list.len() <= limit,
    decreases limit,
{
    if limit == 0 {
        if list.len() > 0 {
            assert(list[0] < limit);
        }
    } else {
        let largest = (limit - 1) as nat;
        if list.contains(largest) {
            let place = list.index_of(largest);
            let rest = list.remove(place);
            assert forall|position: int| 0 <= position < rest.len() implies #[trigger] rest[position]
                < largest by {
                let original = if position < place {
                    position
                } else {
                    position + 1
                };
                assert(rest[position] == list[original]);
                assert(list[original] != list[place]);
            }
            different_numbers_below_a_limit_are_few(rest, largest);
        } else {
            assert forall|position: int| 0 <= position < list.len() implies #[trigger] list[position]
                < largest by {
                assert(list.contains(list[position]));
            }
            different_numbers_below_a_limit_are_few(list, largest);
        }
    }
}

pub proof fn an_unrelated_change_keeps_a_list(
    before: Seq<FrameRecord>,
    after: Seq<FrameRecord>,
    first: Option<FrameIndex>,
    list: Seq<nat>,
    owner: Option<nat>,
    changed: int,
)
    requires
        is_list_of(before, first, list, owner),
        changes_only_frame(before, after, changed),
        owner_named(before[changed].owner) != owner,
    ensures
        is_list_of(after, first, list, owner),
        !list.contains(changed as nat),
{
    assert forall|position: int| 0 <= position < list.len() implies {
        &&& (#[trigger] list[position]) < after.len()
        &&& owner_named(after[list[position] as int].owner) == owner
        &&& named(after[list[position] as int].next) == entry(list, position + 1)
    } by {
        assert(list[position] != changed);
        assert(after[list[position] as int] == before[list[position] as int]);
    }
}

pub proof fn moving_the_first_frame_keeps_both_lists(
    before: Seq<FrameRecord>,
    after: Seq<FrameRecord>,
    from: Seq<nat>,
    from_first: Option<FrameIndex>,
    from_owner: Option<nat>,
    to: Seq<nat>,
    to_first: Option<FrameIndex>,
    to_owner: Option<nat>,
)
    requires
        from.len() > 0,
        from_owner != to_owner,
        is_list_of(before, from_first, from, from_owner),
        is_list_of(before, to_first, to, to_owner),
        changes_only_frame(before, after, from[0] as int),
        owner_named(after[from[0] as int].owner) == to_owner,
        after[from[0] as int].next == to_first,
    ensures
        is_list_of(after, before[from[0] as int].next, from.skip(1), from_owner),
        is_list_of(after, from_first, seq![from[0]] + to, to_owner),
{
    let moved = from[0] as int;
    an_unrelated_change_keeps_a_list(before, after, to_first, to, to_owner, moved);
    let rest = from.skip(1);
    assert(entry(rest, 0) == entry(from, 1));
    assert forall|position: int| 0 <= position < rest.len() implies {
        &&& (#[trigger] rest[position]) < after.len()
        &&& owner_named(after[rest[position] as int].owner) == from_owner
        &&& named(after[rest[position] as int].next) == entry(rest, position + 1)
    } by {
        assert(rest[position] == from[position + 1]);
        assert(from[position + 1] != from[0]);
        assert(after[rest[position] as int] == before[from[position + 1] as int]);
        assert(entry(rest, position + 1) == entry(from, position + 2));
    }
    let longer = seq![from[0]] + to;
    assert forall|position: int| 0 <= position < longer.len() implies {
        &&& (#[trigger] longer[position]) < after.len()
        &&& owner_named(after[longer[position] as int].owner) == to_owner
        &&& named(after[longer[position] as int].next) == entry(longer, position + 1)
    } by {
        if position > 0 {
            assert(longer[position] == to[position - 1]);
            assert(entry(longer, position + 1) == entry(to, position));
        } else {
            assert(entry(longer, 1) == entry(to, 0));
        }
    }
    assert(longer.no_duplicates()) by {
        assert forall|i: int, j: int|
            0 <= i < longer.len() && 0 <= j < longer.len() && i != j implies longer[i]
            != longer[j] by {
            if i > 0 {
                assert(longer[i] == to[i - 1]);
            }
            if j > 0 {
                assert(longer[j] == to[j - 1]);
            }
        }
    }
}

pub proof fn a_moved_frame_is_still_listed(from: Seq<nat>, to: Seq<nat>)
    requires
        from.len() > 0,
    ensures
        forall|frame: nat|
            from.contains(frame) && frame != from[0] ==> #[trigger] from.skip(1).contains(frame),
        forall|frame: nat|
            to.contains(frame) || frame == from[0] ==> #[trigger] (seq![from[0]] + to).contains(
                frame,
            ),
{
    assert forall|frame: nat| from.contains(frame) && frame != from[0] implies #[trigger] from.skip(
        1,
    ).contains(frame) by {
        let position = from.index_of(frame);
        assert(from.skip(1)[position - 1] == frame);
    }
    assert forall|frame: nat| to.contains(frame) || frame == from[0] implies #[trigger] (seq![
        from[0],
    ] + to).contains(frame) by {
        if to.contains(frame) {
            let position = to.index_of(frame);
            assert((seq![from[0]] + to)[position + 1] == frame);
        } else {
            assert((seq![from[0]] + to)[0] == frame);
        }
    }
}

pub proof fn a_promise_change_keeps_the_pool_well_formed<const FRAMES: usize, const OWNERS: usize>(
    before: FramePool<FRAMES, OWNERS>,
    after: FramePool<FRAMES, OWNERS>,
    changed: int,
)
    requires
        before.is_well_formed(),
        after.records == before.records,
        after.previous == before.previous,
        after.first_free == before.first_free,
        after.first_unused == before.first_unused,
        0 <= changed < OWNERS,
        after.promised_to(changed) == before.promised_to(changed),
        after.claimed <= FRAMES,
        forall|owner: int|
            0 <= owner < OWNERS && owner != changed ==> #[trigger] after.holdings@[owner]
                == before.holdings@[owner],
        forall|owner: int|
            0 <= owner < OWNERS ==> (#[trigger] after.holdings@[owner]).first
                == before.holdings@[owner].first && after.holdings@[owner].count
                == before.holdings@[owner].count,
    ensures
        after.is_well_formed(),
{
    reveal(FramePool::is_well_formed);
    let lists = choose|lists: Lists| before.is_described_by(lists);
    one_promise_changes_the_sum(before.holdings@, after.holdings@, changed);
    assert forall|owner: int| 0 <= owner < OWNERS implies after.holds_list(
        #[trigger] lists.held[owner],
        owner,
    ) by {
        assert(before.holds_list(lists.held[owner], owner));
    }
    assert(after.is_described_by(lists));
    assert forall|frame: int| 0 <= frame < FRAMES implies #[trigger] after.knows_what_is_before(
        frame,
    ) by {
        assert(before.knows_what_is_before(frame));
    }
}

pub open spec fn puts_in_front<const FRAMES: usize, const OWNERS: usize>(
    before: FramePool<FRAMES, OWNERS>,
    after: FramePool<FRAMES, OWNERS>,
    moved: FrameIndex,
    owner: int,
) -> bool {
    after.previous@ == match before.holdings@[owner].first {
        Some(first) => before.previous@.update(first.0 as int, moved),
        None => before.previous@,
    }
}

pub open spec fn with_one_in_front(list: Seq<nat>, place: int) -> Seq<nat> {
    seq![list[place]] + list.remove(place)
}

pub open spec fn is_brought_to_front<const FRAMES: usize, const OWNERS: usize>(
    before: FramePool<FRAMES, OWNERS>,
    after: FramePool<FRAMES, OWNERS>,
    owner: int,
    moved: FrameIndex,
) -> bool {
    let earlier = before.previous@[moved.0 as int];
    let later = before.records@[moved.0 as int].next;
    let first = before.holdings@[owner].first;
    &&& after.first_free == before.first_free
    &&& after.first_unused == before.first_unused
    &&& after.claimed == before.claimed
    &&& after.records@ == before.records@.update(
        earlier.0 as int,
        FrameRecord { owner: before.records@[earlier.0 as int].owner, next: later },
    ).update(
        moved.0 as int,
        FrameRecord { owner: before.records@[moved.0 as int].owner, next: first },
    )
    &&& after.holdings@ == before.holdings@.update(
        owner,
        Holding { first: Some(moved), ..before.holdings@[owner] },
    )
    &&& after.previous@ == match later {
        Some(later) => before.previous@.update(later.0 as int, earlier),
        None => before.previous@,
    }.update(first.unwrap().0 as int, moved)
}

pub proof fn bringing_to_front_keeps_the_list(
    before: Seq<FrameRecord>,
    after: Seq<FrameRecord>,
    first: Option<FrameIndex>,
    list: Seq<nat>,
    owner: Option<nat>,
    place: int,
)
    requires
        is_list_of(before, first, list, owner),
        0 < place < list.len(),
        before.len() == after.len() <= 65536,
        forall|frame: int|
            0 <= frame < before.len() && frame != list[place] && frame != list[place - 1]
                ==> #[trigger] after[frame] == before[frame],
        after[list[place] as int].owner == before[list[place] as int].owner,
        after[list[place - 1] as int].owner == before[list[place - 1] as int].owner,
        after[list[place] as int].next == first,
        after[list[place - 1] as int].next == before[list[place] as int].next,
    ensures
        is_list_of(
            after,
            Some(FrameIndex(list[place] as u16)),
            with_one_in_front(list, place),
            owner,
        ),
{
    let changed = with_one_in_front(list, place);
    assert(list[place] < before.len());
    assert forall|position: int| 0 <= position < changed.len() implies {
        &&& (#[trigger] changed[position]) < after.len()
        &&& owner_named(after[changed[position] as int].owner) == owner
        &&& named(after[changed[position] as int].next) == entry(changed, position + 1)
    } by {
        if position == 0 {
            assert(changed[1] == list[0]);
        } else if position < place {
            assert(changed[position] == list[position - 1]);
            assert(changed[position + 1] == list[position]);
            assert(list[position - 1] != list[place] && list[position - 1] != list[place - 1]);
        } else if position == place {
            assert(changed[position] == list[place - 1]);
            assert(list[place] != list[place - 1]);
            assert(entry(changed, place + 1) == entry(list, place + 1));
        } else {
            assert(changed[position] == list[position]);
            assert(list[position] != list[place] && list[position] != list[place - 1]);
            assert(entry(changed, position + 1) == entry(list, position + 1));
        }
    }
    assert forall|i: int, j: int|
        0 <= i < changed.len() && 0 <= j < changed.len() && i != j implies changed[i]
        != changed[j] by {
        let original = |position: int|
            if position == 0 {
                place
            } else if position <= place {
                position - 1
            } else {
                position
            };
        assert(changed[i] == list[original(i)]);
        assert(changed[j] == list[original(j)]);
    }
}

pub proof fn a_list_without_changed_frames_stays(
    before: Seq<FrameRecord>,
    after: Seq<FrameRecord>,
    first: Option<FrameIndex>,
    list: Seq<nat>,
    owner: Option<nat>,
)
    requires
        is_list_of(before, first, list, owner),
        before.len() == after.len(),
        forall|frame: int|
            0 <= frame < before.len() && owner_named(before[frame].owner) == owner
                ==> #[trigger] after[frame] == before[frame],
    ensures
        is_list_of(after, first, list, owner),
{
    assert forall|position: int| 0 <= position < list.len() implies {
        &&& (#[trigger] list[position]) < after.len()
        &&& owner_named(after[list[position] as int].owner) == owner
        &&& named(after[list[position] as int].next) == entry(list, position + 1)
    } by {
        assert(after[list[position] as int] == before[list[position] as int]);
    }
}

pub proof fn bringing_to_front_keeps_the_way_back<const FRAMES: usize, const OWNERS: usize>(
    before: FramePool<FRAMES, OWNERS>,
    after: FramePool<FRAMES, OWNERS>,
    owner: int,
    moved: FrameIndex,
)
    requires
        before.can_go_back(),
        FRAMES <= 65535,
        0 <= owner < OWNERS,
        moved.0 < FRAMES,
        before.owner_at(moved.0 as int) == Some(owner as nat),
        before.holdings@[owner].first matches Some(first) && first != moved && first.0 < FRAMES
            && before.owner_at(first.0 as int) == Some(owner as nat),
        before.records@[moved.0 as int].next matches Some(later) ==> later != moved && later.0
            < FRAMES && before.owner_at(later.0 as int) == Some(owner as nat),
        before.previous@[moved.0 as int] != moved,
        is_brought_to_front(before, after, owner, moved),
    ensures
        after.can_go_back(),
{
    assert(before.knows_what_is_before(moved.0 as int));
    assert forall|other: int| 0 <= other < FRAMES implies #[trigger] after.knows_what_is_before(
        other,
    ) by {
        assert(before.knows_what_is_before(other));
    }
}

pub proof fn bringing_to_front_keeps_the_pool_well_formed<
    const FRAMES: usize,
    const OWNERS: usize,
>(
    before: FramePool<FRAMES, OWNERS>,
    after: FramePool<FRAMES, OWNERS>,
    owner: int,
    moved: FrameIndex,
)
    requires
        before.is_well_formed(),
        0 <= owner < OWNERS,
        moved.0 < FRAMES,
        before.owner_at(moved.0 as int) == Some(owner as nat),
        before.holdings@[owner].first != Some(moved),
        is_brought_to_front(before, after, owner, moved),
    ensures
        after.is_well_formed(),
{
    reveal(FramePool::is_well_formed);
    let lists = choose|lists: Lists| before.is_described_by(lists);
    let list = lists.held[owner];
    let frame = moved.0 as int;
    let earlier = before.previous@[frame].0 as int;
    assert(before.knows_what_is_before(frame));
    assert(before.holds_list(list, owner));
    assert(before.records@[frame].owner is Some && before.records@[earlier].owner is Some);
    assert(list.contains(frame as nat) && list.contains(earlier as nat));
    let place = list.index_of(frame as nat);
    let place_before = list.index_of(earlier as nat);
    assert(named(before.records@[list[place_before] as int].next) == entry(list, place_before + 1));
    assert(list[place_before + 1] == list[place]);
    assert(place_before + 1 == place);
    bringing_to_front_keeps_the_list(
        before.records@,
        after.records@,
        before.holdings@[owner].first,
        list,
        Some(owner as nat),
        place,
    );
    the_neighbours_of_a_frame_are_known(before, owner, moved);
    assert(named(before.records@[frame].next) == entry(list, place + 1));
    bringing_to_front_keeps_the_way_back(before, after, owner, moved);
    let changed = with_one_in_front(list, place);
    let next = Lists { free: lists.free, held: lists.held.update(owner, changed) };
    assert(after.holds_list(changed, owner));
    a_list_without_changed_frames_stays(
        before.records@,
        after.records@,
        before.first_free,
        lists.free,
        None,
    );
    assert forall|other: int| 0 <= other < OWNERS implies after.holds_list(
        #[trigger] next.held[other],
        other,
    ) by {
        if other != owner {
            assert(before.holds_list(lists.held[other], other));
            a_list_without_changed_frames_stays(
                before.records@,
                after.records@,
                before.holdings@[other].first,
                lists.held[other],
                Some(other as nat),
            );
        }
    }
    bringing_to_front_keeps_every_frame_listed(list, place);
    assert forall|frame: int| 0 <= frame < FRAMES implies match (
    #[trigger] after.records@[frame]).owner {
        None => after.first_unused <= frame || next.free.contains(frame as nat),
        Some(holder) => holder.0 < OWNERS && next.held[holder.0 as int].contains(frame as nat),
    } by {
        assert(after.records@[frame].owner == before.records@[frame].owner);
    }
    one_promise_changes_the_sum(before.holdings@, after.holdings@, owner);
    assert(after.is_described_by(next));
}

pub proof fn bringing_to_front_keeps_every_frame_listed(list: Seq<nat>, place: int)
    requires
        0 <= place < list.len(),
    ensures
        forall|frame: nat|
            list.contains(frame) ==> #[trigger] with_one_in_front(list, place).contains(frame),
        with_one_in_front(list, place).len() == list.len(),
{
    let changed = with_one_in_front(list, place);
    assert forall|frame: nat| list.contains(frame) implies #[trigger] changed.contains(frame) by {
        let position = list.index_of(frame);
        let now = if position == place {
            0
        } else if position < place {
            position + 1
        } else {
            position
        };
        assert(changed[now] == frame);
    }
}

pub open spec fn after_allocating(lists: Lists, owner: int) -> Lists {
    Lists {
        free: lists.free.skip(1),
        held: lists.held.update(owner, seq![lists.free[0]] + lists.held[owner]),
    }
}

pub open spec fn after_releasing(lists: Lists, owner: int) -> Lists {
    Lists {
        free: seq![lists.held[owner][0]] + lists.free,
        held: lists.held.update(owner, lists.held[owner].skip(1)),
    }
}

pub proof fn allocating_keeps_the_pool_well_formed<const FRAMES: usize, const OWNERS: usize>(
    before: FramePool<FRAMES, OWNERS>,
    after: FramePool<FRAMES, OWNERS>,
    owner: int,
)
    requires
        before.is_well_formed(),
        0 <= owner < OWNERS,
        before.first_free is Some,
        changes_only_frame(before.records@, after.records@, before.first_free.unwrap().0 as int),
        after.owner_at(before.first_free.unwrap().0 as int) == Some(owner as nat),
        after.records@[before.first_free.unwrap().0 as int].next
            == before.holdings@[owner].first,
        puts_in_front(before, after, before.first_free.unwrap(), owner),
        after.first_unused == before.first_unused,
        after.first_free == before.records@[before.first_free.unwrap().0 as int].next,
        after.holdings@[owner].first == before.first_free,
        after.held(owner) == before.held(owner) + 1,
        after.promised_to(owner) == before.promised_to(owner) - 1,
        after.claimed <= FRAMES,
        after.nobody_else_changes(&before, owner),
    ensures
        after.is_well_formed(),
{
    reveal(FramePool::is_well_formed);
    let lists = choose|lists: Lists| before.is_described_by(lists);
    let moved = before.first_free.unwrap().0 as int;
    let next = after_allocating(lists, owner);
    assert(lists.free[0] == moved);
    assert(is_list_of(
        before.records@,
        before.holdings@[owner].first,
        lists.held[owner],
        Some(owner as nat),
    ));
    moving_the_first_frame_keeps_both_lists(
        before.records@,
        after.records@,
        lists.free,
        before.first_free,
        None,
        lists.held[owner],
        before.holdings@[owner].first,
        Some(owner as nat),
    );
    a_moved_frame_is_still_listed(lists.free, lists.held[owner]);
    other_lists_stay(before, after, lists, owner, moved);
    assert forall|frame: int| 0 <= frame < FRAMES implies match (
    #[trigger] after.records@[frame]).owner {
        None => after.first_unused <= frame || next.free.contains(frame as nat),
        Some(holder) => holder.0 < OWNERS && next.held[holder.0 as int].contains(frame as nat),
    } by {
        if frame != moved {
            assert(after.records@[frame] == before.records@[frame]);
        }
    }
    one_promise_changes_the_sum(before.holdings@, after.holdings@, owner);
    assert(after.is_described_by(next));
    assert forall|frame: int| 0 <= frame < FRAMES implies #[trigger] after.knows_what_is_before(
        frame,
    ) by {
        assert(before.knows_what_is_before(frame));
    }
}

pub proof fn allocating_an_unused_frame_keeps_the_pool_well_formed<
    const FRAMES: usize,
    const OWNERS: usize,
>(before: FramePool<FRAMES, OWNERS>, after: FramePool<FRAMES, OWNERS>, owner: int)
    requires
        before.is_well_formed(),
        0 <= owner < OWNERS,
        before.first_free is None,
        before.first_unused < FRAMES,
        changes_only_frame(before.records@, after.records@, before.first_unused as int),
        after.owner_at(before.first_unused as int) == Some(owner as nat),
        after.records@[before.first_unused as int].next == before.holdings@[owner].first,
        puts_in_front(before, after, FrameIndex(before.first_unused), owner),
        after.first_unused == before.first_unused + 1,
        after.first_free is None,
        after.holdings@[owner].first == Some(FrameIndex(before.first_unused)),
        after.held(owner) == before.held(owner) + 1,
        after.promised_to(owner) == before.promised_to(owner) - 1,
        after.claimed <= FRAMES,
        after.nobody_else_changes(&before, owner),
    ensures
        after.is_well_formed(),
{
    reveal(FramePool::is_well_formed);
    let lists = choose|lists: Lists| before.is_described_by(lists);
    let moved = before.first_unused as int;
    let only = seq![moved as nat];
    let next = Lists {
        free: lists.free,
        held: lists.held.update(owner, only + lists.held[owner]),
    };
    assert(lists.free.len() == 0);
    assert(before.holds_list(lists.held[owner], owner));
    assert(is_list_of(before.records@, Some(FrameIndex(before.first_unused)), only, None));
    moving_the_first_frame_keeps_both_lists(
        before.records@,
        after.records@,
        only,
        Some(FrameIndex(before.first_unused)),
        None,
        lists.held[owner],
        before.holdings@[owner].first,
        Some(owner as nat),
    );
    a_moved_frame_is_still_listed(only, lists.held[owner]);
    other_lists_stay(before, after, lists, owner, moved);
    assert forall|frame: int| 0 <= frame < FRAMES implies match (
    #[trigger] after.records@[frame]).owner {
        None => after.first_unused <= frame || next.free.contains(frame as nat),
        Some(holder) => holder.0 < OWNERS && next.held[holder.0 as int].contains(frame as nat),
    } by {
        if frame != moved {
            assert(after.records@[frame] == before.records@[frame]);
        }
    }
    one_promise_changes_the_sum(before.holdings@, after.holdings@, owner);
    assert(after.is_described_by(next));
    assert forall|frame: int| 0 <= frame < FRAMES implies #[trigger] after.knows_what_is_before(
        frame,
    ) by {
        assert(before.knows_what_is_before(frame));
    }
}

pub proof fn releasing_keeps_the_pool_well_formed<const FRAMES: usize, const OWNERS: usize>(
    before: FramePool<FRAMES, OWNERS>,
    after: FramePool<FRAMES, OWNERS>,
    owner: int,
)
    requires
        before.is_well_formed(),
        0 <= owner < OWNERS,
        before.holdings@[owner].first is Some,
        changes_only_frame(
            before.records@,
            after.records@,
            before.holdings@[owner].first.unwrap().0 as int,
        ),
        after.owner_at(before.holdings@[owner].first.unwrap().0 as int) is None,
        after.records@[before.holdings@[owner].first.unwrap().0 as int].next == before.first_free,
        after.previous == before.previous,
        after.holdings@[owner].first
            == before.records@[before.holdings@[owner].first.unwrap().0 as int].next,
        after.first_unused == before.first_unused,
        after.first_free == before.holdings@[owner].first,
        after.held(owner) == before.held(owner) - 1,
        after.promised_to(owner) == before.promised_to(owner) + 1,
        after.claimed <= FRAMES,
        after.nobody_else_changes(&before, owner),
    ensures
        after.is_well_formed(),
{
    reveal(FramePool::is_well_formed);
    let lists = choose|lists: Lists| before.is_described_by(lists);
    let moved = before.holdings@[owner].first.unwrap().0 as int;
    let next = after_releasing(lists, owner);
    assert(is_list_of(
        before.records@,
        before.holdings@[owner].first,
        lists.held[owner],
        Some(owner as nat),
    ));
    assert(lists.held[owner][0] == moved);
    moving_the_first_frame_keeps_both_lists(
        before.records@,
        after.records@,
        lists.held[owner],
        before.holdings@[owner].first,
        Some(owner as nat),
        lists.free,
        before.first_free,
        None,
    );
    a_moved_frame_is_still_listed(lists.held[owner], lists.free);
    other_lists_stay(before, after, lists, owner, moved);
    assert forall|frame: int| 0 <= frame < FRAMES implies match (
    #[trigger] after.records@[frame]).owner {
        None => after.first_unused <= frame || next.free.contains(frame as nat),
        Some(holder) => holder.0 < OWNERS && next.held[holder.0 as int].contains(frame as nat),
    } by {
        if frame != moved {
            assert(after.records@[frame] == before.records@[frame]);
        }
    }
    one_promise_changes_the_sum(before.holdings@, after.holdings@, owner);
    assert(after.is_described_by(next));
    assert forall|frame: int| 0 <= frame < FRAMES implies #[trigger] after.knows_what_is_before(
        frame,
    ) by {
        assert(before.knows_what_is_before(frame));
    }
}

pub proof fn another_list_stays<const FRAMES: usize, const OWNERS: usize>(
    before: FramePool<FRAMES, OWNERS>,
    after: FramePool<FRAMES, OWNERS>,
    list: Seq<nat>,
    other: int,
    moved: int,
)
    requires
        0 <= other < OWNERS,
        before.holds_list(list, other),
        changes_only_frame(before.records@, after.records@, moved),
        before.owner_at(moved) != Some(other as nat),
        after.holdings@[other] == before.holdings@[other],
    ensures
        after.holds_list(list, other),
{
    an_unrelated_change_keeps_a_list(
        before.records@,
        after.records@,
        before.holdings@[other].first,
        list,
        Some(other as nat),
        moved,
    );
}

pub proof fn other_lists_stay<const FRAMES: usize, const OWNERS: usize>(
    before: FramePool<FRAMES, OWNERS>,
    after: FramePool<FRAMES, OWNERS>,
    lists: Lists,
    owner: int,
    moved: int,
)
    requires
        0 <= owner < OWNERS,
        lists.held.len() == OWNERS,
        forall|other: int|
            0 <= other < OWNERS ==> before.holds_list(#[trigger] lists.held[other], other),
        changes_only_frame(before.records@, after.records@, moved),
        before.owner_at(moved) is None || before.owner_at(moved) == Some(owner as nat),
        after.nobody_else_changes(&before, owner),
    ensures
        forall|other: int|
            0 <= other < OWNERS && other != owner ==> after.holds_list(
                #[trigger] lists.held[other],
                other,
            ),
{
    hide(FramePool::holds_list);
    hide(changes_only_frame);
    assert forall|other: int| 0 <= other < OWNERS && other != owner implies after.holds_list(
        #[trigger] lists.held[other],
        other,
    ) by {
        another_list_stays(before, after, lists.held[other], other, moved);
    }
}

pub proof fn a_first_frame_is_really_held<const FRAMES: usize, const OWNERS: usize>(
    pool: FramePool<FRAMES, OWNERS>,
    owner: int,
)
    requires
        pool.is_well_formed(),
        0 <= owner < OWNERS,
    ensures
        pool.holdings@[owner].first matches Some(frame) ==> {
            &&& frame.0 < FRAMES
            &&& pool.owner_at(frame.0 as int) == Some(owner as nat)
            &&& pool.held(owner) > 0
        },
        pool.first_free matches Some(frame) ==> frame.0 < FRAMES && pool.owner_at(
            frame.0 as int,
        ) is None,
        pool.first_unused < FRAMES ==> pool.owner_at(pool.first_unused as int) is None,
        pool.first_unused <= FRAMES <= 65535,
{
    reveal(FramePool::is_well_formed);
    let lists = choose|lists: Lists| pool.is_described_by(lists);
    assert(is_list_of(
        pool.records@,
        pool.holdings@[owner].first,
        lists.held[owner],
        Some(owner as nat),
    ));
    if pool.holdings@[owner].first is Some {
        assert(lists.held[owner][0] < FRAMES);
    }
    if pool.first_free is Some {
        assert(lists.free[0] < FRAMES);
    }
}

pub proof fn the_neighbours_of_a_frame_are_known<const FRAMES: usize, const OWNERS: usize>(
    pool: FramePool<FRAMES, OWNERS>,
    owner: int,
    frame: FrameIndex,
)
    requires
        pool.is_well_formed(),
        0 <= owner < OWNERS,
        frame.0 < FRAMES,
        pool.owner_at(frame.0 as int) == Some(owner as nat),
    ensures
        pool.holdings@[owner].first matches Some(first) && first.0 < FRAMES && (first != frame ==> {
            &&& pool.previous@[frame.0 as int].0 < FRAMES
            &&& pool.previous@[frame.0 as int] != frame
            &&& pool.records@[frame.0 as int].next matches Some(later) ==> later.0 < FRAMES
        }),
{
    reveal(FramePool::is_well_formed);
    let lists = choose|lists: Lists| pool.is_described_by(lists);
    let list = lists.held[owner];
    assert(pool.knows_what_is_before(frame.0 as int));
    assert(pool.holds_list(list, owner));
    assert(pool.records@[frame.0 as int].owner is Some);
    assert(list.contains(frame.0 as nat));
    let place = list.index_of(frame.0 as nat);
    assert(list[0] < FRAMES);
    assert(named(pool.records@[list[place] as int].next) == entry(list, place + 1));
    if place + 1 < list.len() {
        assert(list[place + 1] < FRAMES);
        assert(list[place + 1] != list[place]);
    }
}

pub proof fn a_promised_frame_is_free<const FRAMES: usize, const OWNERS: usize>(
    pool: FramePool<FRAMES, OWNERS>,
    owner: int,
)
    requires
        pool.is_well_formed(),
        0 <= owner < OWNERS,
    ensures
        pool.promised_to(owner) > 0 ==> pool.first_free is Some || pool.first_unused < FRAMES,
        pool.promised_to(owner) <= FRAMES <= 65535,
        pool.claimed <= FRAMES,
{
    reveal(FramePool::is_well_formed);
    let lists = choose|lists: Lists| pool.is_described_by(lists);
    one_promise_changes_the_sum(pool.holdings@, pool.holdings@, owner);
    different_numbers_below_a_limit_are_few(lists.free, pool.first_unused as nat);
}

pub proof fn a_held_frame_is_claimed<const FRAMES: usize, const OWNERS: usize>(
    pool: FramePool<FRAMES, OWNERS>,
    owner: int,
)
    requires
        pool.is_well_formed(),
        0 <= owner < OWNERS,
        pool.holdings@[owner].first is Some,
    ensures
        0 < pool.claimed <= FRAMES,
{
    reveal(FramePool::is_well_formed);
    let lists = choose|lists: Lists| pool.is_described_by(lists);
    assert(pool.holds_list(lists.held[owner], owner));
    let frame = lists.held[owner][0];
    assert(pool.records@[frame as int].owner is Some);
    assert(frame < pool.first_unused);
    let more = lists.free.push(frame);
    assert forall|position: int| 0 <= position < lists.free.len() implies #[trigger] lists.free[position]
        != frame by {
        assert(owner_named(pool.records@[lists.free[position] as int].owner) is None);
    }
    different_numbers_below_a_limit_are_few(more, pool.first_unused as nat);
}

pub proof fn an_unknown_owner_holds_nothing<const FRAMES: usize, const OWNERS: usize>(
    pool: FramePool<FRAMES, OWNERS>,
    owner: int,
)
    requires
        pool.is_well_formed(),
        OWNERS <= owner,
    ensures
        forall|frame: int|
            0 <= frame < FRAMES ==> #[trigger] pool.owner_at(frame) != Some(owner as nat),
{
    reveal(FramePool::is_well_formed);
    let lists = choose|lists: Lists| pool.is_described_by(lists);
    assert forall|frame: int| 0 <= frame < FRAMES implies #[trigger] pool.owner_at(frame) != Some(
        owner as nat,
    ) by {
        assert(pool.records@[frame].owner is Some ==> pool.records@[frame].owner.unwrap().0
            < OWNERS);
    }
}

pub proof fn an_empty_list_means_no_frames<const FRAMES: usize, const OWNERS: usize>(
    pool: FramePool<FRAMES, OWNERS>,
    owner: int,
)
    requires
        pool.is_well_formed(),
        0 <= owner < OWNERS,
        pool.holdings@[owner].first is None,
    ensures
        pool.held(owner) == 0,
        forall|frame: int|
            0 <= frame < FRAMES ==> #[trigger] pool.owner_at(frame) != Some(owner as nat),
{
    reveal(FramePool::is_well_formed);
    let lists = choose|lists: Lists| pool.is_described_by(lists);
    assert(lists.held[owner].len() == 0);
    assert forall|frame: int| 0 <= frame < FRAMES implies #[trigger] pool.owner_at(frame) != Some(
        owner as nat,
    ) by {
        assert(!lists.held[owner].contains(frame as nat));
        assert(pool.records@[frame].owner is Some ==> lists.held[pool.records@[frame].owner.unwrap().0 as int].contains(frame as nat));
    }
}

pub proof fn a_new_pool_is_well_formed<const FRAMES: usize, const OWNERS: usize>(
    pool: FramePool<FRAMES, OWNERS>,
)
    requires
        0 < FRAMES <= 65535,
        pool.first_free is None,
        pool.first_unused == 0,
        pool.claimed == 0,
        forall|frame: int|
            0 <= frame < FRAMES ==> (#[trigger] pool.records@[frame]).owner is None
                && pool.records@[frame].next is None,
        forall|owner: int|
            0 <= owner < OWNERS ==> (#[trigger] pool.holdings@[owner]).first is None
                && pool.holdings@[owner].count == 0 && pool.holdings@[owner].guaranteed == 0,
    ensures
        pool.is_well_formed(),
{
    reveal(FramePool::is_well_formed);
    let lists = Lists {
        free: Seq::empty(),
        held: Seq::new(OWNERS as nat, |owner: int| Seq::empty()),
    };
    no_promises_add_up_to_nothing(pool.holdings@);
    assert(pool.is_described_by(lists));
}

}
