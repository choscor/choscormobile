use crate::board::{
    DEVICE_MEMORY, DEVICE_TREE, FRAME_POOL_END, FRAME_POOL_FRAMES, FRAME_POOL_START,
    KERNEL_HAS_OWN_TABLES, MOST_DEVICE_TREE_BYTES, SHARED_MEMORY_END, SHARED_MEMORY_START,
};
use crate::lock::MOST_CORES;
#[cfg(feature = "hide")]
use crate::processor::is_visible_with;
use choscormobile_kcore::frames::{FrameIndex, FrameMemory};
use choscormobile_kcore::paging::{
    BLOCK_SIZE, Descriptor, ENTRIES_PER_TABLE, KERNEL_START, KernelAccess, KernelBlock, KernelPage,
    PAGE_BYTES, PAGE_SIZE, PhysicalPage, TableMemory, Visibility, map_kernel, map_kernel_block,
};
use choscormobile_kcore::spaces::SpaceMemory;
use core::ops::Range;
use core::ptr::addr_of;
use core::sync::atomic::{AtomicU64, Ordering};

const KERNEL_TABLES: usize = 16;
pub const TABLE_OUTSIDE: usize = 2;
const BYTES_OF_OTHER_STACK: usize = 4 * PAGE_BYTES;

#[repr(C, align(4096))]
struct TablePool([[u64; ENTRIES_PER_TABLE]; KERNEL_TABLES]);

static mut TABLE_POOL: TablePool = TablePool([[0; ENTRIES_PER_TABLE]; KERNEL_TABLES]);

unsafe extern "C" {
    static __image_start: u8;
    static __text_end: u8;
    static __rodata_end: u8;
    static __bss_start: u8;
    static __bss_end: u8;
    static __stack_start: u8;
    static __stack_top: u8;
    static __image_end: u8;
    static __other_stacks_start: u8;
    static seen_by_processes_start: u8;
    static seen_by_processes_end: u8;
}

static MOVED_BY: AtomicU64 = AtomicU64::new(0);

pub fn remember_move(moved_by: u64) {
    assert!(moved_by.is_multiple_of(BLOCK_SIZE));
    MOVED_BY.store(moved_by, Ordering::Relaxed);
}

fn moved_by() -> u64 {
    MOVED_BY.load(Ordering::Relaxed)
}

pub fn start() -> u64 {
    moved(page_at(DEVICE_TREE)).address()
}

pub fn moved(planned: PhysicalPage) -> PhysicalPage {
    page_at(planned.address().wrapping_add(moved_by()))
}

fn planned(physical: u64) -> u64 {
    physical.wrapping_sub(moved_by())
}

pub fn kernel_address(physical: u64) -> *mut u8 {
    (planned(physical) + KERNEL_START) as *mut u8
}

pub const fn planned_memory(planned: u64) -> *mut u8 {
    (planned + KERNEL_START) as *mut u8
}

pub fn kernel_memory<T>(physical: u64) -> *mut T {
    let place = kernel_address(physical).cast::<T>();
    assert!(place.is_aligned());
    place
}

pub fn kernel_register<T>(physical: u64) -> *mut T {
    let register = (physical + KERNEL_START) as *mut T;
    assert!(register.is_aligned());
    register
}

pub fn physical_address(pointer: *const u8) -> u64 {
    planned_address(pointer).wrapping_add(moved_by())
}

fn planned_address(pointer: *const u8) -> u64 {
    pointer as u64 - KERNEL_START
}

const fn page_at(address: u64) -> PhysicalPage {
    PhysicalPage::new(address).expect("the address is page-aligned")
}

pub fn image_bytes_loaded() -> u64 {
    addr_of!(__bss_start) as u64 - addr_of!(__image_start) as u64
}

pub fn image_bytes_in_memory() -> u64 {
    addr_of!(__image_end) as u64 - addr_of!(__image_start) as u64
}

fn frame_page(frame: FrameIndex) -> PhysicalPage {
    assert!(frame.index() < FRAME_POOL_FRAMES);
    moved(page_at(FRAME_POOL_START + frame.index() as u64 * PAGE_SIZE))
}

fn is_frame(page: PhysicalPage) -> bool {
    (FRAME_POOL_START..FRAME_POOL_END).contains(&planned(page.address()))
}

fn is_shared(page: PhysicalPage) -> bool {
    (SHARED_MEMORY_START..SHARED_MEMORY_END).contains(&planned(page.address()))
}

fn is_kernel_table(page: PhysicalPage) -> bool {
    let start = physical_address(addr_of!(TABLE_POOL).cast());
    (start..start + KERNEL_TABLES as u64 * PAGE_SIZE).contains(&page.address())
}

pub fn constant_page(contents: &'static [u8]) -> PhysicalPage {
    let constants = addr_of!(__text_end)..addr_of!(__rodata_end);
    let page = contents.as_ptr_range();
    assert!(constants.start <= page.start && page.end <= constants.end);
    assert_eq!(contents.len(), PAGE_BYTES);
    page_at(physical_address(page.start))
}

pub fn clear_page(page: PhysicalPage) {
    assert!(is_frame(page) || is_shared(page));
    unsafe { kernel_address(page.address()).write_bytes(0, PAGE_BYTES) };
}

fn fill_frame(page: PhysicalPage, contents: &[u8]) {
    assert!(is_frame(page));
    assert!(contents.len() <= PAGE_BYTES);
    unsafe {
        kernel_address(page.address()).copy_from_nonoverlapping(contents.as_ptr(), contents.len());
    }
}

pub fn fill_shared(page: PhysicalPage, contents: &[u8; 8]) {
    assert!(is_shared(page));
    let start = kernel_address(page.address()).cast::<[u8; 8]>();
    unsafe { start.write_volatile(*contents) };
}

pub struct PhysicalMemory;

impl PhysicalMemory {
    fn entry(table: PhysicalPage, index: usize) -> *mut u64 {
        assert!(index < ENTRIES_PER_TABLE);
        assert!(is_kernel_table(table));
        kernel_memory(table.address() + (index * size_of::<u64>()) as u64)
    }
}

impl PhysicalMemory {
    fn entry_in_frame(table: FrameIndex, index: usize) -> *mut u64 {
        assert!(index < ENTRIES_PER_TABLE && table.index() < FRAME_POOL_FRAMES);
        let entry = table.index() * PAGE_BYTES + index * size_of::<u64>();
        planned_memory(FRAME_POOL_START + entry as u64).cast()
    }
}

impl FrameMemory for PhysicalMemory {
    fn clear(&mut self, frame: FrameIndex) {
        clear_page(frame_page(frame));
    }
}

impl TableMemory for PhysicalMemory {
    fn read(&self, table: PhysicalPage, index: usize) -> Descriptor {
        Descriptor(unsafe { Self::entry(table, index).read_volatile() })
    }

    fn write(&mut self, table: PhysicalPage, index: usize, descriptor: Descriptor) {
        unsafe { Self::entry(table, index).write_volatile(descriptor.0) };
    }
}

impl SpaceMemory for PhysicalMemory {
    fn first_page(&self) -> PhysicalPage {
        frame_page(FrameIndex(0))
    }

    fn read_entry(&self, table: FrameIndex, index: usize) -> Descriptor {
        Descriptor(unsafe { Self::entry_in_frame(table, index).read_volatile() })
    }

    fn write_entry(&mut self, table: FrameIndex, index: usize, descriptor: Descriptor) {
        unsafe { Self::entry_in_frame(table, index).write_volatile(descriptor.0) };
    }

    fn fill(&mut self, frame: FrameIndex, contents: &[u8]) {
        fill_frame(frame_page(frame), contents);
    }
}

pub fn kernel_root() -> PhysicalPage {
    kernel_table(0)
}

pub fn empty_user_root() -> PhysicalPage {
    kernel_table(1)
}

pub fn is_outside_kernel(address: u64) -> bool {
    let shown = addr_of!(seen_by_processes_start) as u64..addr_of!(seen_by_processes_end) as u64;
    address < KERNEL_START || shown.contains(&address)
}

pub fn table_outside() -> PhysicalPage {
    kernel_table(TABLE_OUTSIDE)
}

fn stack_of(core: usize) -> Range<*const u8> {
    match core.checked_sub(1) {
        None => addr_of!(__stack_start)..addr_of!(__stack_top),
        Some(other) => {
            let guard = other * (PAGE_BYTES + BYTES_OF_OTHER_STACK);
            let start = addr_of!(__other_stacks_start).wrapping_add(guard + PAGE_BYTES);
            start..start.wrapping_add(BYTES_OF_OTHER_STACK)
        }
    }
}

pub fn stack_top(core: usize) -> u64 {
    stack_of(core).end as u64
}

pub fn build_kernel_tables() {
    assert!(planned_address(addr_of!(__image_end)) <= FRAME_POOL_START);
    let mut builder = KernelTableBuilder {
        root: kernel_root(),
        used: 3,
    };
    let text = addr_of!(__image_start)..addr_of!(__text_end);
    let constants = addr_of!(__text_end)..addr_of!(__rodata_end);
    let variables = addr_of!(__rodata_end)..addr_of!(__bss_end);
    assert!(stack_of(MOST_CORES - 1).end <= addr_of!(__image_end));
    for (range, access) in [
        (text, KernelAccess::Execute),
        (constants, KernelAccess::ReadOnly),
        (variables, KernelAccess::ReadWrite),
    ]
    .into_iter()
    .chain((0..MOST_CORES).map(|core| (stack_of(core), KernelAccess::ReadWrite)))
    {
        builder.map_memory(
            planned_address(range.start),
            planned_address(range.end),
            access,
        );
    }
    builder.map_memory(FRAME_POOL_START, FRAME_POOL_END, KernelAccess::ReadWrite);
    builder.map_memory(
        SHARED_MEMORY_START,
        SHARED_MEMORY_END,
        KernelAccess::ReadWrite,
    );
    builder.map_memory(
        DEVICE_TREE,
        DEVICE_TREE + MOST_DEVICE_TREE_BYTES as u64,
        KernelAccess::ReadWrite,
    );
    for (start, bytes) in DEVICE_MEMORY {
        builder.map_range(start, start + bytes, 0, KernelAccess::Device);
    }
    if KERNEL_HAS_OWN_TABLES {
        builder.root = table_outside();
        builder.map_memory(
            planned_address(addr_of!(seen_by_processes_start)),
            planned_address(addr_of!(seen_by_processes_end)),
            KernelAccess::Execute,
        );
    }
}

#[cfg(feature = "hide")]
pub fn assert_processes_cannot_see_the_kernel() {
    let is_visible = |address| is_visible_with(table_outside(), address);
    let (start, end) = (
        addr_of!(seen_by_processes_start),
        addr_of!(seen_by_processes_end),
    );
    assert!(is_visible(start) && is_visible(end.wrapping_sub(1)));
    let image = (addr_of!(__image_start) as usize..addr_of!(__image_end) as usize)
        .step_by(PAGE_BYTES)
        .map(|address| address as *const u8)
        .filter(|address| !(start..end).contains(address));
    let others = [FRAME_POOL_START, SHARED_MEMORY_START, DEVICE_TREE]
        .into_iter()
        .chain(DEVICE_MEMORY.map(|(start, _)| start))
        .map(|planned| (planned + KERNEL_START) as *const u8);
    assert!(!image.chain(others).any(is_visible));
    assert!(is_visible_with(kernel_root(), addr_of!(__image_start)));
}

fn kernel_table(index: usize) -> PhysicalPage {
    assert!(index < KERNEL_TABLES, "the kernel needs more page tables");
    page_at(physical_address(addr_of!(TABLE_POOL).cast()) + index as u64 * PAGE_SIZE)
}

const VISIBILITY: Visibility = if KERNEL_HAS_OWN_TABLES {
    Visibility::OnlyInKernelTables
} else {
    Visibility::InEveryTable
};

struct KernelTableBuilder {
    root: PhysicalPage,
    used: usize,
}

impl KernelTableBuilder {
    fn map_memory(&mut self, start: u64, end: u64, access: KernelAccess) {
        self.map_range(start, end, moved_by(), access);
    }

    fn map_range(&mut self, start: u64, end: u64, moved_by: u64, access: KernelAccess) {
        let mut address = start;
        while address < end {
            let target = page_at(address.wrapping_add(moved_by));
            let block = KernelBlock::new(address + KERNEL_START, target)
                .filter(|_| end - address >= BLOCK_SIZE);
            let new_table = |_: &mut PhysicalMemory| {
                let table = kernel_table(self.used);
                self.used += 1;
                Ok::<_, ()>(table)
            };
            let root = self.root;
            let access = (access, VISIBILITY);
            let mapped = if let Some(block) = block {
                map_kernel_block(&mut PhysicalMemory, root, block, access, new_table)
            } else {
                let page = KernelPage::new(address + KERNEL_START).expect("a kernel address");
                map_kernel(&mut PhysicalMemory, root, page, target, access, new_table)
            };
            mapped.expect("kernel ranges do not overlap");
            address += if block.is_some() {
                BLOCK_SIZE
            } else {
                PAGE_SIZE
            };
        }
    }
}
