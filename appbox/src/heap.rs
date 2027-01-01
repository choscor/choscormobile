use choscormobile_user::kernel::map_pages;
use choscormobile_user::layout::PAGE_SIZE;
use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr;

const START: usize = 0x10_0000_0000;
const SMALLEST: usize = 16;
const CLASSES: usize = 88;
const PAGES_PER_CALL: u64 = 64;

pub struct Heap(UnsafeCell<State>);

struct State {
    next: usize,
    mapped: usize,
    free: [*mut u8; CLASSES],
}

unsafe impl Sync for Heap {}

impl Heap {
    pub const fn new() -> Self {
        Self(UnsafeCell::new(State {
            next: START,
            mapped: START,
            free: [ptr::null_mut(); CLASSES],
        }))
    }
}

const fn class_of(size: usize) -> (usize, usize) {
    if size <= SMALLEST * 4 {
        let steps = size.div_ceil(SMALLEST);
        let steps = if steps == 0 { 1 } else { steps };
        return (steps - 1, steps * SMALLEST);
    }
    let doubling = (size - 1).ilog2();
    let step = 1 << (doubling - 2);
    let quarter = (size - (1 << doubling)).div_ceil(step);
    let class = (doubling as usize - 6) * 4 + 3 + quarter;
    (class, (1 << doubling) + quarter * step)
}

impl State {
    fn grow(&mut self, size: usize) -> *mut u8 {
        let start = self.next;
        let Some(end) = start.checked_add(size) else {
            return ptr::null_mut();
        };
        while self.mapped < end {
            let wanted = (end - self.mapped).div_ceil(PAGE_SIZE) as u64;
            let (_, pages) = map_pages(self.mapped, wanted.min(PAGES_PER_CALL));
            if pages == 0 {
                return ptr::null_mut();
            }
            self.mapped += usize::try_from(pages).unwrap_or(0) * PAGE_SIZE;
        }
        self.next = end;
        ptr::with_exposed_provenance_mut(start)
    }
}

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() > SMALLEST {
            return ptr::null_mut();
        }
        let state = unsafe { &mut *self.0.get() };
        let (class, size) = class_of(layout.size());
        let Some(free) = state.free.get_mut(class) else {
            return ptr::null_mut();
        };
        if free.is_null() {
            return state.grow(size);
        }
        let block = *free;
        *free = unsafe { block.cast::<*mut u8>().read_unaligned() };
        block
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        let state = unsafe { &mut *self.0.get() };
        let (class, _) = class_of(layout.size());
        unsafe { block.cast::<*mut u8>().write_unaligned(state.free[class]) };
        state.free[class] = block;
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if class_of(layout.size()).0 == class_of(size).0 {
            return block;
        }
        unsafe {
            let wanted = Layout::from_size_align_unchecked(size, layout.align());
            let moved = self.alloc(wanted);
            if !moved.is_null() {
                ptr::copy_nonoverlapping(block, moved, layout.size().min(size));
                self.dealloc(block, layout);
            }
            moved
        }
    }
}
