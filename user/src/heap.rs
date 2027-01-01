use crate::kernel::map_pages;
use crate::layout::PAGE_SIZE;
use choscormobile_heap::classes::{CLASSES, LARGEST_SMALL, SMALLEST, STEP_OF_LARGE, class_of};
use choscormobile_heap::runs::Runs;
use choscormobile_kcore::system::Status;
use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr;

const START: usize = 0x10_0000_0000;
const CACHE_LINE: usize = 64;
const PAGES_PER_CALL: u64 = 64;
const PIECE_FOR_SMALL: usize = 4 * PAGE_SIZE;
const MOST_FREE_RUNS: usize = 512;

pub struct Heap {
    state: UnsafeCell<State>,
    make_room: fn() -> bool,
}

struct State {
    mapped: usize,
    free_large: Runs<MOST_FREE_RUNS>,
    free_small: [*mut u8; CLASSES],
    next_small: usize,
    end_of_small: usize,
}

unsafe impl Sync for Heap {}

impl Heap {
    pub const fn new() -> Self {
        Self::making_room_with(|| false)
    }

    pub const fn making_room_with(make_room: fn() -> bool) -> Self {
        Self {
            state: UnsafeCell::new(State {
                mapped: START,
                free_large: Runs::new(),
                free_small: [ptr::null_mut(); CLASSES],
                next_small: START,
                end_of_small: START,
            }),
            make_room,
        }
    }
}

impl Default for Heap {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(PartialEq, Eq)]
enum Block {
    Small { class: usize, size: usize },
    Large { size: usize },
}

fn block_for(layout: Layout) -> Option<Block> {
    let size = if layout.align() > SMALLEST {
        layout.size().checked_next_multiple_of(CACHE_LINE)?
    } else {
        layout.size()
    };
    if size > LARGEST_SMALL {
        let size = size.checked_next_multiple_of(STEP_OF_LARGE)?;
        return Some(Block::Large { size });
    }
    let (class, size) = class_of(size);
    Some(Block::Small { class, size })
}

impl State {
    fn map_more(&mut self, size: usize, make_room: fn() -> bool) -> bool {
        let missing = size - self.free_large.free_before(self.mapped).min(size);
        let Some(end) = self.mapped.checked_add(missing) else {
            return false;
        };
        while self.mapped < end {
            let wanted = (end - self.mapped).div_ceil(PAGE_SIZE) as u64;
            let (status, pages) = map_pages(self.mapped, wanted.min(PAGES_PER_CALL));
            if pages == 0 && !(status == Status::OutOfMemory && make_room()) {
                return false;
            }
            let bytes = usize::try_from(pages).unwrap_or(0) * PAGE_SIZE;
            if bytes > 0 {
                self.free_large.give(self.mapped, bytes);
                self.mapped += bytes;
            }
        }
        true
    }

    fn take_large(&mut self, size: usize, make_room: fn() -> bool) -> Option<usize> {
        if let Some(start) = self.free_large.take(size) {
            return Some(start);
        }
        if self.map_more(size, make_room) {
            self.free_large.take(size)
        } else {
            None
        }
    }

    fn cut_small(&mut self, size: usize, make_room: fn() -> bool) -> Option<usize> {
        let alignment = if size.is_multiple_of(CACHE_LINE) {
            CACHE_LINE
        } else {
            SMALLEST
        };
        let mut start = self.next_small.next_multiple_of(alignment);
        if start + size > self.end_of_small {
            start = self.take_large(PIECE_FOR_SMALL, make_room)?;
            self.end_of_small = start + PIECE_FOR_SMALL;
        }
        self.next_small = start + size;
        Some(start)
    }
}

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() > CACHE_LINE {
            return ptr::null_mut();
        }
        let state = unsafe { &mut *self.state.get() };
        let start = match block_for(layout) {
            None => None,
            Some(Block::Large { size }) => state.take_large(size, self.make_room),
            Some(Block::Small { class, size }) => {
                let free = state.free_small[class];
                if !free.is_null() {
                    state.free_small[class] = unsafe { free.cast::<*mut u8>().read_unaligned() };
                    return free;
                }
                state.cut_small(size, self.make_room)
            }
        };
        start.map_or(ptr::null_mut(), ptr::with_exposed_provenance_mut)
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        let state = unsafe { &mut *self.state.get() };
        match block_for(layout) {
            None => {}
            Some(Block::Large { size }) => state.free_large.give(block.expose_provenance(), size),
            Some(Block::Small { class, .. }) => {
                unsafe {
                    block
                        .cast::<*mut u8>()
                        .write_unaligned(state.free_small[class]);
                };
                state.free_small[class] = block;
            }
        }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let wanted = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        if block_for(layout) == block_for(wanted) {
            return block;
        }
        unsafe {
            let moved = self.alloc(wanted);
            if !moved.is_null() {
                ptr::copy_nonoverlapping(block, moved, layout.size().min(size));
                self.dealloc(block, layout);
            }
            moved
        }
    }
}
