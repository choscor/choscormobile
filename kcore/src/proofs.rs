use crate::budgets::{Budgets, LEAST_URGENT, Limits};
use crate::capability::ProcessId;
use crate::cores::{Cores, Pace};
use crate::frames::{FrameIndex, FramePool};
use crate::guessing::{Identity, Protection, protection_for};
use crate::paging::{
    BLOCK_SIZE, Descriptor, ENTRIES_PER_TABLE, KERNEL_START, KernelAccess, KernelBlock, KernelPage,
    MapError, PhysicalPage, TableMemory, USER_END, UserAccess, UserPage, Visibility, index_at,
    lookup, map_kernel, map_kernel_block, map_user, unmap_user,
};
use crate::system::Urgency;

const FRAMES: usize = 4;
const OWNERS: usize = 2;
type SmallPool = FramePool<FRAMES, OWNERS>;

fn any_consistent_pool() -> SmallPool {
    let pool: SmallPool = kani::any();
    kani::assume(pool.is_consistent());
    pool
}

#[kani::proof]
#[kani::unwind(7)]
fn allocated_frame_was_free_and_no_other_frame_changes_owner() {
    let before = any_consistent_pool();
    let owner: ProcessId = kani::any();
    let mut after = before.clone();
    let allocated = after.take(owner);
    assert!(after.is_consistent());
    for index in 0..FRAMES {
        let frame = FrameIndex::from_index(index);
        if allocated == Ok(frame) {
            assert!(before.owner_of(frame).is_none());
            assert!(after.owner_of(frame) == Some(owner));
        } else {
            assert!(after.owner_of(frame) == before.owner_of(frame));
        }
    }
    kani::cover!(allocated.is_ok());
    kani::cover!(allocated.is_err());
}

#[kani::proof]
#[kani::unwind(7)]
fn release_all_frees_exactly_the_frames_of_one_owner() {
    let before = any_consistent_pool();
    let owner: ProcessId = kani::any();
    let mut after = before.clone();
    after.release_all(owner);
    assert!(after.is_consistent());
    for index in 0..FRAMES {
        let frame = FrameIndex::from_index(index);
        if before.owner_of(frame) == Some(owner) {
            assert!(after.owner_of(frame).is_none());
            kani::cover!();
        } else {
            assert!(after.owner_of(frame) == before.owner_of(frame));
        }
    }
}

#[kani::proof]
#[kani::unwind(7)]
fn releasing_one_frame_takes_it_only_from_its_owner() {
    let before = any_consistent_pool();
    let owner: ProcessId = kani::any();
    let frame: FrameIndex = kani::any();
    let mut after = before.clone();
    let was_released = after.release(owner, frame);
    let holding = before.holdings.get(owner.index());
    let was_not_first = holding.is_some_and(|holding| holding.first != Some(frame));
    kani::cover!(was_released & was_not_first);
    kani::cover!(!was_released);
    assert!(after.is_consistent());
    assert!(was_released == (before.owner_of(frame) == Some(owner)));
    for index in 0..FRAMES {
        let other = FrameIndex::from_index(index);
        if was_released && other == frame {
            assert!(after.owner_of(other).is_none());
        } else {
            assert!(after.owner_of(other) == before.owner_of(other));
        }
    }
}

const TABLES: usize = 3;

struct WrittenEntry {
    table: PhysicalPage,
    index: usize,
    descriptor: Descriptor,
}

struct EmptyTablesWithFewWrites {
    addresses: [PhysicalPage; TABLES],
    written: [Option<WrittenEntry>; TABLES],
}

impl TableMemory for EmptyTablesWithFewWrites {
    fn read(&self, table: PhysicalPage, index: usize) -> Descriptor {
        assert!(index < ENTRIES_PER_TABLE);
        assert!(self.addresses.contains(&table));
        for entry in self.written.iter().flatten() {
            if entry.table == table && entry.index == index {
                return entry.descriptor;
            }
        }
        Descriptor(0)
    }

    fn write(&mut self, table: PhysicalPage, index: usize, descriptor: Descriptor) {
        assert!(!self.read(table, index).is_valid());
        for entry in &mut self.written {
            if entry.is_none() {
                *entry = Some(WrittenEntry {
                    table,
                    index,
                    descriptor,
                });
                return;
            }
        }
        panic!();
    }
}

fn any_physical_page() -> PhysicalPage {
    let page = PhysicalPage::new(kani::any());
    kani::assume(page.is_some());
    page.unwrap()
}

fn any_user_page() -> UserPage {
    let page = UserPage::new(kani::any());
    kani::assume(page.is_some());
    page.unwrap()
}

fn any_user_access() -> UserAccess {
    let index: usize = kani::any();
    kani::assume(index < UserAccess::ALL.len());
    UserAccess::ALL[index]
}

#[kani::proof]
#[kani::unwind(5)]
fn mapping_one_page_makes_only_that_page_reachable() {
    let addresses = [
        any_physical_page(),
        any_physical_page(),
        any_physical_page(),
    ];
    kani::assume(addresses[0] != addresses[1]);
    kani::assume(addresses[0] != addresses[2]);
    kani::assume(addresses[1] != addresses[2]);
    let mut memory = EmptyTablesWithFewWrites {
        addresses,
        written: [const { None }; TABLES],
    };
    let page = any_user_page();
    let target = any_physical_page();
    let mut used = 0;
    let mapped = map_user(
        &mut memory,
        addresses[0],
        page,
        target,
        any_user_access(),
        |memory| {
            used += 1;
            Ok::<_, ()>(memory.addresses[used])
        },
    );
    assert!(mapped.is_ok());
    let probe: u64 = kani::any();
    kani::assume(probe < USER_END);
    let found = lookup(&memory, addresses[0], probe);
    let same_page = probe / 4096 == page.address() / 4096;
    assert!(found.is_some() == same_page);
    assert!(found.is_none_or(|found| found.target() == target));
    kani::cover!(same_page);
}

fn any_kernel_access() -> KernelAccess {
    let index: usize = kani::any();
    kani::assume(index < KernelAccess::ALL.len());
    KernelAccess::ALL[index]
}

fn memory_with_one_block(
    addresses: [PhysicalPage; TABLES],
    block: KernelBlock,
    access: (KernelAccess, Visibility),
) -> EmptyTablesWithFewWrites {
    kani::assume(addresses[0] != addresses[1]);
    kani::assume(addresses[0] != addresses[2]);
    kani::assume(addresses[1] != addresses[2]);
    let mut memory = EmptyTablesWithFewWrites {
        addresses,
        written: [const { None }; TABLES],
    };
    let mapped = map_kernel_block(&mut memory, addresses[0], block, access, |memory| {
        Ok::<_, ()>(memory.addresses[1])
    });
    assert!(mapped.is_ok());
    memory
}

#[kani::proof]
#[kani::unwind(5)]
fn mapping_a_block_makes_only_that_block_reachable() {
    let addresses = [
        any_physical_page(),
        any_physical_page(),
        any_physical_page(),
    ];
    let target = any_physical_page();
    let block = KernelBlock::new(kani::any(), target);
    kani::assume(block.is_some());
    let block = block.unwrap();
    let (access, visibility) = (any_kernel_access(), kani::any());
    let memory = memory_with_one_block(addresses, block, (access, visibility));
    let probe: u64 = kani::any();
    kani::assume(probe >= KERNEL_START);
    let found = lookup(&memory, addresses[0], probe);
    let inside = probe / BLOCK_SIZE == block.address() / BLOCK_SIZE;
    assert!(found.is_some() == inside);
    if let Some(found) = found {
        let offset = (probe - block.address()) / 4096 * 4096;
        let page = PhysicalPage::new(target.address() + offset).unwrap();
        assert!(found == access.descriptor(page, visibility));
    }
    kani::cover!(inside);
    kani::cover!(!inside);
}

#[kani::proof]
#[kani::unwind(5)]
fn no_page_can_be_mapped_over_a_block() {
    let addresses = [
        any_physical_page(),
        any_physical_page(),
        any_physical_page(),
    ];
    let block = KernelBlock::new(kani::any(), any_physical_page());
    kani::assume(block.is_some());
    let block = block.unwrap();
    let mut memory = memory_with_one_block(addresses, block, (any_kernel_access(), kani::any()));
    let page = KernelPage::new(kani::any());
    kani::assume(page.is_some());
    let page = page.unwrap();
    kani::assume(page.address() / BLOCK_SIZE == block.address() / BLOCK_SIZE);
    let mapped = map_kernel(
        &mut memory,
        addresses[0],
        page,
        any_physical_page(),
        (any_kernel_access(), kani::any()),
        |memory| Ok::<_, ()>(memory.addresses[2]),
    );
    assert!(mapped == Err(MapError::AlreadyMapped));
}

#[kani::proof]
#[kani::unwind(5)]
fn no_user_page_is_writable_and_executable_or_runs_as_kernel() {
    let found = any_user_access().descriptor(any_physical_page());
    assert!(!(found.anyone_may_write() && found.user_may_execute()));
    assert!(!found.kernel_may_execute());
}

#[kani::proof]
#[kani::unwind(5)]
fn no_kernel_page_is_user_accessible_or_writable_and_executable() {
    let visibility = kani::any();
    let found = any_kernel_access().descriptor(any_physical_page(), visibility);
    assert!(!found.user_may_access());
    assert!(found.is_kept_for_every_table() == (visibility == Visibility::InEveryTable));
    assert!(!(found.anyone_may_write() && found.kernel_may_execute()));
}

#[kani::proof]
fn user_pages_never_overlap_the_kernel() {
    let page = any_user_page();
    assert!(page.address() < USER_END && page.address() < KERNEL_START);
    assert!(page.address() != 0);
}

const TABLE_PLACES: u8 = 8;
const READ_ENTRIES: usize = 2 * TABLES;
const MOST_ENTRIES: usize = READ_ENTRIES + TABLES;

#[derive(Clone, Copy)]
struct Entry {
    place: u32,
    contents: u8,
}

struct AnyTables {
    entries: [Entry; MOST_ENTRIES],
    count: usize,
    unused: [u8; TABLES - 1],
}

fn any_table_number() -> u8 {
    let number: u8 = kani::any();
    kani::assume(number < TABLE_PLACES);
    number
}

fn table_at(number: u8) -> PhysicalPage {
    PhysicalPage::new(u64::from(number) << 12).unwrap()
}

fn place_of(table: PhysicalPage, index: usize) -> u32 {
    (table.address() >> 12) as u32 & 7 | (index as u32) << 3
}

impl AnyTables {
    fn new() -> Self {
        let mut tables = Self {
            entries: [Entry {
                place: u32::MAX,
                contents: 0,
            }; MOST_ENTRIES],
            count: READ_ENTRIES,
            unused: [any_table_number(), any_table_number()],
        };
        for entry in &mut tables.entries[..READ_ENTRIES] {
            entry.place = kani::any();
            entry.contents = kani::any();
            kani::assume(entry.contents < 32);
            let table = (entry.place & 7) as u8;
            kani::assume(!tables.unused.contains(&table));
        }
        tables
    }
}

impl TableMemory for AnyTables {
    fn read(&self, table: PhysicalPage, index: usize) -> Descriptor {
        let place = place_of(table, index);
        let mut found = None;
        for position in 0..MOST_ENTRIES {
            let entry = self.entries[position];
            if entry.place == place && (found.is_none() || position >= READ_ENTRIES) {
                found = Some(entry.contents);
            }
        }
        let is_unused = self.unused.contains(&((place & 7) as u8));
        kani::assume(found.is_some() || is_unused);
        let contents = found.unwrap_or(0);
        Descriptor(u64::from(contents >> 2) << 12 | u64::from(contents & 3))
    }

    fn write(&mut self, table: PhysicalPage, index: usize, descriptor: Descriptor) {
        assert!(!descriptor.is_valid() || !self.read(table, index).is_valid());
        let number = (descriptor.target().address() >> 12) as u8;
        assert!(number < TABLE_PLACES);
        self.entries[self.count] = Entry {
            place: place_of(table, index),
            contents: number << 2 | (descriptor.0 & 3) as u8,
        };
        self.count += 1;
    }
}

fn tables_on_the_way(
    memory: &AnyTables,
    root: PhysicalPage,
    address: u64,
) -> [Option<PhysicalPage>; TABLES] {
    let mut way = [Some(root), None, None];
    for level in 1..TABLES {
        let Some(table) = way[level - 1] else { break };
        let entry = memory.read(table, index_at(level as u32, address));
        let is_last = level == TABLES - 1 && entry.0 & 3 == 1;
        if entry.is_valid() && !is_last {
            way[level] = Some(entry.target());
        }
    }
    way
}

fn assume_each_table_has_one_place(
    memory: &AnyTables,
    (one, one_way): (u64, [Option<PhysicalPage>; TABLES]),
    (other, other_way): (u64, [Option<PhysicalPage>; TABLES]),
) {
    for one_depth in 0..TABLES {
        let Some(table) = one_way[one_depth] else {
            break;
        };
        kani::assume(!memory.unused.contains(&((table.address() >> 12) as u8)));
        for other_depth in 0..TABLES {
            if other_way[other_depth] == Some(table) {
                let covered = 12 + 9 * (TABLES - one_depth);
                kani::assume(one_depth == other_depth);
                kani::assume(one >> covered == other >> covered);
            }
        }
    }
}

#[kani::proof]
#[kani::unwind(11)]
#[kani::solver(cadical)]
fn mapping_a_page_into_any_tables_changes_no_other_page() {
    let mut memory = AnyTables::new();
    kani::assume(memory.unused[0] != memory.unused[1]);
    let root = table_at(any_table_number());
    let page = any_user_page();
    let probe: u64 = kani::any();
    kani::assume(probe < USER_END);
    let page_way = tables_on_the_way(&memory, root, page.address());
    let probe_way = tables_on_the_way(&memory, root, probe);
    for (one, other) in [
        ((page.address(), page_way), (probe, probe_way)),
        ((probe, probe_way), (page.address(), page_way)),
        ((page.address(), page_way), (page.address(), page_way)),
        ((probe, probe_way), (probe, probe_way)),
    ] {
        assume_each_table_has_one_place(&memory, one, other);
    }
    let target = table_at(any_table_number());
    let access = any_user_access();
    let before = lookup(&memory, root, probe);
    let available: usize = kani::any();
    let mut used = 0;
    let mapped = map_user(&mut memory, root, page, target, access, |memory| {
        if used == available {
            return Err(());
        }
        used += 1;
        Ok(table_at(memory.unused[used - 1]))
    });
    let after = lookup(&memory, root, probe);
    let same_page = probe / 4096 == page.address() / 4096;
    if mapped.is_ok() && same_page {
        assert!(before.is_none());
        assert!(after.is_some_and(|after| after.target() == target));
    } else {
        assert!(after == before);
    }
    kani::cover!(mapped.is_ok() && same_page);
    kani::cover!(mapped.is_ok() && !same_page && before.is_some());
    kani::cover!(mapped == Err(MapError::AlreadyMapped));
    kani::cover!(mapped == Err(MapError::NoTable(())) && used == 1);
}

#[kani::proof]
#[kani::unwind(11)]
#[kani::solver(cadical)]
fn taking_a_page_out_of_any_tables_changes_no_other_page() {
    let mut memory = AnyTables::new();
    let root = table_at(any_table_number());
    let page = any_user_page();
    let probe: u64 = kani::any();
    kani::assume(probe < USER_END);
    let page_way = tables_on_the_way(&memory, root, page.address());
    let probe_way = tables_on_the_way(&memory, root, probe);
    for (one, other) in [
        ((page.address(), page_way), (probe, probe_way)),
        ((probe, probe_way), (page.address(), page_way)),
        ((page.address(), page_way), (page.address(), page_way)),
        ((probe, probe_way), (probe, probe_way)),
    ] {
        assume_each_table_has_one_place(&memory, one, other);
    }
    let before = lookup(&memory, root, probe);
    let removed = unmap_user(&mut memory, root, page);
    let after = lookup(&memory, root, probe);
    let is_same_page = probe / 4096 == page.address() / 4096;
    kani::cover!(removed.is_some() & is_same_page);
    kani::cover!(removed.is_some() & !is_same_page & before.is_some());
    if is_same_page && removed.is_some() {
        assert!(before == removed && after.is_none());
    } else {
        assert!(after == before);
    }
}

#[kani::proof]
#[kani::solver(cadical)]
#[kani::unwind(5)]
fn no_process_keeps_its_urgency_after_it_used_up_its_time() {
    const PROCESSES: usize = 3;
    let usual: [Urgency; PROCESSES] = kani::any();
    let limits: Limits = kani::any();
    let before: Budgets<PROCESSES> = kani::any();
    let is_honest = |budgets: &Budgets<PROCESSES>| {
        let all_spent = budgets.used_together >= limits.together;
        (0..PROCESSES).all(|process| {
            let now = budgets.urgencies[process];
            let is_spent = all_spent || budgets.used[process] >= limits.alone;
            now == LEAST_URGENT || now == usual[process] && !is_spent
        })
    };
    kani::assume(limits.alone > 0 && limits.together > 0);
    kani::assume(is_honest(&before));
    let (process, ran_for, now) = (kani::any(), kani::any(), kani::any());
    let mut after = before.clone();
    after.charge(process, ran_for, now, limits, &usual);
    assert!(is_honest(&after));
    if now >= before.period_ends {
        assert!(after.urgencies == usual);
    } else {
        assert!(after.period_ends == before.period_ends);
        assert!(after.used_together >= before.used_together);
        for other in 0..PROCESSES {
            let was_urgent = before.urgencies[other] != LEAST_URGENT;
            assert!(was_urgent || after.urgencies[other] == LEAST_URGENT);
        }
    }
    kani::cover!(now < before.period_ends && after.urgencies != before.urgencies);
    kani::cover!(now >= before.period_ends);
}

#[kani::proof]
#[kani::unwind(5)]
fn some_core_always_wakes_up_by_the_earliest_deadline() {
    let mut cores = Cores::<3, 1>::none_started();
    cores.started = kani::any();
    cores.slow = kani::any();
    cores.alarms = kani::any();
    let core: usize = kani::any();
    kani::assume(core < 3 && cores.started[core]);
    let own: u64 = kani::any();
    let deadline: u64 = kani::any();
    let alarm = cores.plan_alarm(core, own, deadline);
    assert!(cores.wakes_by(deadline));
    assert!(alarm <= own);
    kani::cover!(alarm > deadline);
    kani::cover!(alarm == deadline && alarm < own);
}

fn any_consistent_cores() -> Cores<3, 3> {
    let mut cores = Cores::none_started();
    cores.started = kani::any();
    cores.slow = kani::any();
    cores.running = kani::any();
    cores.taken = kani::any();
    cores.frozen = kani::any();
    kani::assume(cores.is_consistent());
    cores
}

#[kani::proof]
#[kani::unwind(5)]
fn a_process_handed_to_another_core_is_never_handed_on() {
    let cores = any_consistent_cores();
    let own: usize = kani::any();
    kani::assume(own < 3 && cores.started[own]);
    let pace: Pace = kani::any();
    let chosen = cores.core_to_run(own, pace, kani::any());
    let has_moved = chosen != own;
    assert!(cores.started[chosen]);
    assert!(!has_moved || cores.running[chosen].is_none());
    assert!(!has_moved || cores.core_to_run(chosen, pace, kani::any()) == chosen);
    kani::cover!(has_moved & cores.slow[chosen]);
    kani::cover!(has_moved & !cores.slow[chosen]);
}

#[kani::proof]
#[kani::unwind(5)]
fn a_process_never_runs_on_two_cores() {
    let mut cores = any_consistent_cores();
    let core: usize = kani::any();
    let process: ProcessId = kani::any();
    kani::assume(core < 3 && process.index() < 3);
    let may_be_put =
        cores.started[core] && cores.running[core].is_none() && !cores.taken[process.index()];
    if kani::any() {
        cores.start(core, kani::any());
    } else if kani::any() {
        cores.take(core);
        assert!(cores.running[core].is_none());
    } else if kani::any() {
        cores.freeze(process);
        assert!(cores.taken[process.index()]);
    } else if kani::any() {
        let was_running = cores.core_of(process);
        cores.thaw(process);
        assert!(cores.taken[process.index()] == was_running.is_some());
        kani::cover!();
    } else if may_be_put {
        assert!(!cores.frozen[process.index()]);
        cores.put(core, process);
        assert!(cores.core_of(process) == Some(core));
        kani::cover!();
    }
    assert!(cores.is_consistent());
    let other: usize = kani::any();
    kani::assume(other < 3 && other != core);
    assert!(cores.running[core].is_none() || cores.running[core] != cores.running[other]);
}

#[kani::proof]
#[kani::unwind(5)]
fn work_goes_to_a_started_core_with_something_less_urgent() {
    let cores = any_consistent_cores();
    let urgencies: [Urgency; 3] = kani::any();
    let waiting: ProcessId = kani::any();
    kani::assume(waiting.index() < 3);
    let chosen = cores.core_for(waiting, kani::any(), &urgencies);
    let is_every_core_busy = chosen.is_none() & cores.started[1];
    kani::cover!(chosen.is_some());
    kani::cover!(is_every_core_busy);
    let has_room = |core: usize| {
        let is_less_urgent =
            |process: ProcessId| urgencies[process.index()].0 < urgencies[waiting.index()].0;
        cores.started[core] && cores.running[core].is_none_or(is_less_urgent)
    };
    match chosen {
        Some(core) => assert!(has_room(core)),
        None => assert!(!has_room(0) && !has_room(1) && !has_room(2)),
    }
}

#[kani::proof]
fn no_processor_runs_without_a_reason_to_trust_it() {
    let processor: Identity = kani::any();
    let separate_tables: bool = kani::any();
    let keeps_kernel_memory_hidden = separate_tables || processor.features >> 60 != 0;
    let forgets_history = processor.memory_features >> 60 != 0;
    let model = processor.main & 0xFF00_FFF0;
    let is_simple = model == 0x4100_D030 || model == 0x4100_D050;
    match protection_for(processor, separate_tables) {
        Some(Protection::NotNeeded) => {
            assert!(is_simple || (keeps_kernel_memory_hidden && forgets_history));
        }
        Some(Protection::ReplaceHistory { rounds }) => {
            assert!(keeps_kernel_memory_hidden && rounds >= 24);
        }
        Some(Protection::ClearHistory) => assert!(keeps_kernel_memory_hidden),
        None => assert!(!is_simple),
    }
}
