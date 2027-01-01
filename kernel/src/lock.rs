use crate::memory;
use crate::processor;
use core::cell::UnsafeCell;
use core::hint::spin_loop;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const MOST_CORES: usize = 8;

static IS_PARKED: [AtomicBool; MOST_CORES] = [const { AtomicBool::new(false) }; MOST_CORES];

pub struct Locked<Contents> {
    next: AtomicU32,
    serving: AtomicU32,
    contents: UnsafeCell<Contents>,
}

unsafe impl<Contents: Send> Sync for Locked<Contents> {}

pub struct Guard<'lock, Contents> {
    lock: &'lock Locked<Contents>,
    ticket: u32,
    pub waited: Option<u64>,
}

impl<Contents> Locked<Contents> {
    pub const fn new(contents: Contents) -> Self {
        Self {
            next: AtomicU32::new(0),
            serving: AtomicU32::new(0),
            contents: UnsafeCell::new(contents),
        }
    }

    pub fn lock(&self, core: usize) -> Guard<'_, Contents> {
        let ticket = self.next.fetch_add(1, Ordering::Relaxed);
        let mut waited = None;
        if self.serving.load(Ordering::Acquire) != ticket {
            let since = processor::clock_ticks();
            processor::leave_user_tables(memory::empty_user_root());
            IS_PARKED[core].store(true, Ordering::Release);
            while self.serving.load(Ordering::Acquire) != ticket {
                spin_loop();
            }
            IS_PARKED[core].store(false, Ordering::Relaxed);
            waited = Some(processor::clock_ticks() - since);
        }
        Guard {
            lock: self,
            ticket,
            waited,
        }
    }
}

pub fn wait_until_parked(core: usize) {
    while !IS_PARKED[core].load(Ordering::Acquire) {
        spin_loop();
    }
}

impl<Contents> Deref for Guard<'_, Contents> {
    type Target = Contents;

    fn deref(&self) -> &Contents {
        unsafe { &*self.lock.contents.get() }
    }
}

impl<Contents> DerefMut for Guard<'_, Contents> {
    fn deref_mut(&mut self) -> &mut Contents {
        unsafe { &mut *self.lock.contents.get() }
    }
}

impl<Contents> Drop for Guard<'_, Contents> {
    fn drop(&mut self) {
        let next = self.ticket.wrapping_add(1);
        self.lock.serving.store(next, Ordering::Release);
    }
}
