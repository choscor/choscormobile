use choscormobile_kcore::capability::ProcessId;
use choscormobile_kcore::frames::{FrameError, FrameIndex, FrameMemory, FramePool};
use choscormobile_kcore::paging::{
    Descriptor, ENTRIES_PER_TABLE, KERNEL_START, KernelAccess, KernelPage, MapError, PAGE_SIZE,
    PhysicalPage, TableMemory, USER_END, USER_START, UserAccess, UserPage, Visibility, lookup,
    map_kernel, map_user, unmap_user,
};
use std::collections::{HashMap, HashSet, VecDeque};

const FIRST: ProcessId = ProcessId(0);
const SECOND: ProcessId = ProcessId(1);

#[derive(Default)]
struct Cleared(Vec<FrameIndex>);

impl FrameMemory for Cleared {
    fn clear(&mut self, frame: FrameIndex) {
        self.0.push(frame);
    }
}

fn pool_with_quotas(first: u16, second: u16) -> FramePool<5, 2> {
    let mut pool = FramePool::new();
    pool.set_quota(FIRST, 0, first).unwrap();
    pool.set_quota(SECOND, 0, second).unwrap();
    pool
}

#[test]
fn quotas_and_exhaustion_are_reported() {
    let mut pool = pool_with_quotas(2, 9);
    assert!(pool.allocate(FIRST, &mut Cleared::default()).is_ok());
    assert!(pool.allocate(FIRST, &mut Cleared::default()).is_ok());
    assert_eq!(
        pool.allocate(FIRST, &mut Cleared::default()),
        Err(FrameError::QuotaReached)
    );
    for _ in 0..3 {
        assert!(pool.allocate(SECOND, &mut Cleared::default()).is_ok());
    }
    assert_eq!(
        pool.allocate(SECOND, &mut Cleared::default()),
        Err(FrameError::OutOfMemory)
    );
    assert_eq!(
        pool.allocate(ProcessId(2), &mut Cleared::default()),
        Err(FrameError::UnknownOwner)
    );
    assert_eq!(pool.release_all(FIRST), 2);
    assert!(pool.allocate(SECOND, &mut Cleared::default()).is_ok());
}

#[test]
fn exactly_the_page_that_is_handed_out_is_cleared_each_time() {
    let mut pool = pool_with_quotas(1, 1);
    let mut cleared = Cleared::default();
    let first = pool.allocate(FIRST, &mut cleared).unwrap();
    assert!(pool.allocate(FIRST, &mut cleared).is_err());
    pool.release_all(FIRST);
    let again = pool.allocate(SECOND, &mut cleared).unwrap();
    assert_eq!(cleared.0, [first, again]);
    assert_eq!(first, again);
}

#[test]
fn a_greedy_owner_cannot_take_what_another_is_guaranteed() {
    let mut pool = FramePool::<5, 2>::new();
    pool.set_quota(FIRST, 1, 5).unwrap();
    pool.set_quota(SECOND, 2, 3).unwrap();
    assert_eq!(pool.set_quota(FIRST, 4, 5), Err(FrameError::OutOfMemory));
    for _ in 0..3 {
        assert!(pool.allocate(FIRST, &mut Cleared::default()).is_ok());
    }
    assert_eq!(
        pool.allocate(FIRST, &mut Cleared::default()),
        Err(FrameError::OutOfMemory)
    );
    for _ in 0..2 {
        assert!(pool.allocate(SECOND, &mut Cleared::default()).is_ok());
    }
    assert_eq!(
        pool.allocate(SECOND, &mut Cleared::default()),
        Err(FrameError::OutOfMemory)
    );
    assert!(pool.release_one(FIRST).is_some());
    assert!(
        pool.allocate(SECOND, &mut Cleared::default()).is_ok(),
        "what was shared is free again"
    );
    assert_eq!(pool.release_all(FIRST), 2);
    assert!(pool.allocate(FIRST, &mut Cleared::default()).is_ok());
}

#[test]
fn every_reachable_pool_keeps_its_owners_apart_and_its_guarantees() {
    const GUARANTEED: u16 = 2;
    let mut start = pool_with_quotas(4, 4);
    start.set_quota(SECOND, GUARANTEED, 4).unwrap();
    let mut seen = HashSet::from([format!("{start:?}")]);
    let mut waiting = VecDeque::from([start]);
    while let Some(before) = waiting.pop_front() {
        for owner in [FIRST, SECOND] {
            let mut allocated = before.clone();
            if let Ok(frame) = allocated.allocate(owner, &mut Cleared::default()) {
                assert_eq!(before.owner_of(frame), None);
                assert_eq!(allocated.owner_of(frame), Some(owner));
            }
            assert!(
                allocated.held_by(owner) > before.held_by(owner)
                    || owner != SECOND
                    || before.held_by(owner) >= GUARANTEED
            );
            let mut released_one = before.clone();
            released_one.release_one(owner);
            let mut released_all = before.clone();
            released_all.release_all(owner);
            assert_eq!(released_all.held_by(owner), 0);
            assert!((0..5).all(|index| released_all.owner_of(FrameIndex(index)) != Some(owner)));
            for index in 0..6 {
                let frame = FrameIndex(index);
                let mut released = before.clone();
                let is_owner = before.owner_of(frame) == Some(owner);
                assert_eq!(released.release(owner, frame), is_owner);
                assert_eq!(
                    released.owner_of(frame).is_some(),
                    !is_owner && before.owner_of(frame).is_some()
                );
                assert!(released.is_consistent());
                if seen.insert(format!("{released:?}")) {
                    waiting.push_back(released);
                }
            }
            for after in [allocated, released_one, released_all] {
                assert!(after.is_consistent());
                if seen.insert(format!("{after:?}")) {
                    waiting.push_back(after);
                }
            }
        }
    }
    println!("{} pools", seen.len());
    assert!(seen.len() > 100);
}

#[derive(Default)]
struct HostTables {
    entries: HashMap<(u64, usize), Descriptor>,
    tables: u64,
}

impl HostTables {
    fn zeroed_table(&mut self) -> Result<PhysicalPage, ()> {
        self.tables += 1;
        PhysicalPage::new(0x4000_0000 + self.tables * PAGE_SIZE).ok_or(())
    }
}

impl TableMemory for HostTables {
    fn read(&self, table: PhysicalPage, index: usize) -> Descriptor {
        assert!(index < ENTRIES_PER_TABLE);
        self.entries
            .get(&(table.address(), index))
            .copied()
            .unwrap_or_default()
    }

    fn write(&mut self, table: PhysicalPage, index: usize, descriptor: Descriptor) {
        assert!(index < ENTRIES_PER_TABLE);
        self.entries.insert((table.address(), index), descriptor);
    }
}

#[test]
fn mapped_pages_are_found_and_their_neighbours_are_not() {
    let mut tables = HostTables::default();
    let root = tables.zeroed_table().unwrap();
    let addresses = [
        USER_START,
        0x1F_F000,
        0x20_0000,
        0x3FFF_F000,
        0x4000_0000,
        USER_END - PAGE_SIZE,
    ];
    let target = |index: usize| PhysicalPage::new(0x8000_0000 + index as u64 * PAGE_SIZE).unwrap();
    for (index, address) in addresses.iter().enumerate() {
        let page = UserPage::new(*address).unwrap();
        let access = UserAccess::ReadWrite;
        map_user(
            &mut tables,
            root,
            page,
            target(index),
            access,
            HostTables::zeroed_table,
        )
        .unwrap();
    }
    for (index, address) in addresses.iter().enumerate() {
        let found = lookup(&tables, root, address + 0x123).unwrap();
        assert_eq!(found.target(), target(index));
        for neighbour in [address - PAGE_SIZE, address + PAGE_SIZE] {
            assert_eq!(
                lookup(&tables, root, neighbour).is_some(),
                addresses.contains(&neighbour)
            );
        }
    }
}

#[test]
fn a_page_that_is_taken_out_is_gone_and_can_be_mapped_again() {
    let mut tables = HostTables::default();
    let root = tables.zeroed_table().unwrap();
    let [first, second] =
        [USER_START, USER_START + PAGE_SIZE].map(|address| UserPage::new(address).unwrap());
    let target = PhysicalPage::new(0x8000_0000).unwrap();
    let access = UserAccess::ReadWrite;
    assert_eq!(unmap_user(&mut tables, root, first), None);
    for page in [first, second] {
        map_user(
            &mut tables,
            root,
            page,
            target,
            access,
            HostTables::zeroed_table,
        )
        .unwrap();
    }
    assert_eq!(
        unmap_user(&mut tables, root, first),
        Some(access.descriptor(target))
    );
    assert_eq!(lookup(&tables, root, first.address()), None);
    assert!(lookup(&tables, root, second.address()).is_some());
    assert_eq!(unmap_user(&mut tables, root, first), None);
    map_user(
        &mut tables,
        root,
        first,
        target,
        access,
        HostTables::zeroed_table,
    )
    .unwrap();
}

#[test]
fn a_page_is_never_silently_replaced() {
    let mut tables = HostTables::default();
    let root = tables.zeroed_table().unwrap();
    let page = UserPage::new(USER_START).unwrap();
    let mut map = |access| {
        let target = PhysicalPage::new(0x8000_0000).unwrap();
        map_user(
            &mut tables,
            root,
            page,
            target,
            access,
            HostTables::zeroed_table,
        )
    };
    assert_eq!(map(UserAccess::ReadOnly), Ok(()));
    assert_eq!(map(UserAccess::ReadWrite), Err(MapError::AlreadyMapped));
}

#[test]
fn running_out_of_tables_is_reported() {
    let mut tables = HostTables::default();
    let root = tables.zeroed_table().unwrap();
    let page = KernelPage::new(KERNEL_START).unwrap();
    let target = PhysicalPage::new(0).unwrap();
    let result = map_kernel(
        &mut tables,
        root,
        page,
        target,
        (KernelAccess::ReadWrite, Visibility::InEveryTable),
        |_| Err("none left"),
    );
    assert_eq!(result, Err(MapError::NoTable("none left")));
}

#[test]
fn no_access_kind_is_both_writable_and_executable() {
    let target = PhysicalPage::new(0x4000_0000).unwrap();
    for access in UserAccess::ALL {
        let page = access.descriptor(target);
        assert!(page.user_may_access() && !page.kernel_may_execute());
        assert!(!(page.anyone_may_write() && page.user_may_execute()));
        assert_eq!(page.target(), target);
    }
    for access in KernelAccess::ALL {
        let page = access.descriptor(target, Visibility::InEveryTable);
        assert!(!page.user_may_access());
        assert!(!(page.anyone_may_write() && page.kernel_may_execute()));
    }
}

#[test]
fn addresses_outside_the_allowed_ranges_are_refused() {
    for address in [
        0,
        USER_START - PAGE_SIZE,
        USER_START + 1,
        USER_END,
        u64::MAX,
    ] {
        assert_eq!(UserPage::new(address), None);
    }
    for address in [0, USER_END, KERNEL_START - PAGE_SIZE, KERNEL_START + 8] {
        assert_eq!(KernelPage::new(address), None);
    }
    assert_eq!(PhysicalPage::new(1), None);
    assert_eq!(PhysicalPage::new(1 << 48), None);
}
