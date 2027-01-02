use crate::memory;
use crate::processor;
use choscormobile_lock::{Lock, Turn};
use core::cell::UnsafeCell;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::AtomicU32;

pub const MOST_CORES: usize = 8;

static LOCK: Lock<AtomicU32, MOST_CORES> = Lock::open();

pub struct Locked<Contents> {
    contents: UnsafeCell<Contents>,
}

unsafe impl<Contents: Send> Sync for Locked<Contents> {}

pub struct Guard<'lock, Contents> {
    lock: &'lock Locked<Contents>,
    turn: Turn,
    pub waited: Option<u64>,
}

impl<Contents> Locked<Contents> {
    pub const fn new(contents: Contents) -> Self {
        Self {
            contents: UnsafeCell::new(contents),
        }
    }

    pub fn lock(&self, core: usize) -> Guard<'_, Contents> {
        let mut since = None;
        let turn = LOCK.enter(core, || {
            since = Some(processor::clock_ticks());
            processor::leave_user_tables(memory::empty_user_root());
        });
        Guard {
            lock: self,
            turn,
            waited: since.map(|since| processor::clock_ticks() - since),
        }
    }
}

pub fn wait_until_parked(core: usize) {
    LOCK.wait_until_parked(core);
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
        LOCK.leave(&self.turn);
    }
}
