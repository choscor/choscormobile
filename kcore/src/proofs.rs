use crate::capability::ProcessId;
use crate::frames::{FrameIndex, FramePool};
use crate::paging::{
    BLOCK_SIZE, Descriptor, ENTRIES_PER_TABLE, KERNEL_START, KernelAccess, KernelBlock, KernelPage,
    MapError, PhysicalPage, TableMemory, USER_END, UserAccess, UserPage, lookup, map_kernel,
    map_kernel_block, map_user,
};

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
    let allocated = after.allocate(owner);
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
    access: KernelAccess,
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
    let access = any_kernel_access();
    let memory = memory_with_one_block(addresses, block, access);
    let probe: u64 = kani::any();
    kani::assume(probe >= KERNEL_START);
    let found = lookup(&memory, addresses[0], probe);
    let inside = probe / BLOCK_SIZE == block.address() / BLOCK_SIZE;
    assert!(found.is_some() == inside);
    if let Some(found) = found {
        let offset = (probe - block.address()) / 4096 * 4096;
        let page = PhysicalPage::new(target.address() + offset).unwrap();
        assert!(found == access.descriptor(page));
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
    let mut memory = memory_with_one_block(addresses, block, any_kernel_access());
    let page = KernelPage::new(kani::any());
    kani::assume(page.is_some());
    let page = page.unwrap();
    kani::assume(page.address() / BLOCK_SIZE == block.address() / BLOCK_SIZE);
    let mapped = map_kernel(
        &mut memory,
        addresses[0],
        page,
        any_physical_page(),
        any_kernel_access(),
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
    let found = any_kernel_access().descriptor(any_physical_page());
    assert!(!found.user_may_access());
    assert!(!(found.anyone_may_write() && found.kernel_may_execute()));
}

#[kani::proof]
fn user_pages_never_overlap_the_kernel() {
    let page = any_user_page();
    assert!(page.address() < USER_END && page.address() < KERNEL_START);
    assert!(page.address() != 0);
}
