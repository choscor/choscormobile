use crate::board::FLASH;
use choscormobile_kcore::paging::PhysicalPage;
use choscormobile_slots::Slot;
use choscormobile_slots::layout::marks_of;
use core::sync::atomic::{AtomicU64, Ordering};

static RUNNING: AtomicU64 = AtomicU64::new(0);

pub fn remember_running(slot: u64) {
    RUNNING.store(slot, Ordering::Relaxed);
}

pub fn marks_of_running() -> PhysicalPage {
    let running = Slot::from_number(RUNNING.load(Ordering::Relaxed))
        .expect("the loader says which copy it started");
    PhysicalPage::new(FLASH + marks_of(running) as u64).expect("marks start on a page of their own")
}
