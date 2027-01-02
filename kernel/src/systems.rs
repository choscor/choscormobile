use crate::board::FLASH;
use choscormobile_kcore::paging::{PAGE_SIZE, PhysicalPage};
use choscormobile_slots::Slot;
use choscormobile_slots::layout::{BYTES_OF_SLOT, marks_of, system_in};
use choscormobile_slots::running::Running;
use core::sync::atomic::{AtomicU64, Ordering};

static RUNNING: AtomicU64 = AtomicU64::new(0);

pub fn remember_running(running: u64) {
    RUNNING.store(running, Ordering::Relaxed);
}

pub fn running() -> Running {
    Running::from_word(RUNNING.load(Ordering::Relaxed))
        .expect("the loader says which copy it started")
}

pub const fn page_of_marks(slot: Slot) -> PhysicalPage {
    flash_page(marks_of(slot) as u64)
}

pub fn pages_of_system(slot: Slot) -> impl Iterator<Item = PhysicalPage> {
    let start = system_in(slot) as u64;
    (0..BYTES_OF_SLOT as u64 / PAGE_SIZE).map(move |page| flash_page(start + page * PAGE_SIZE))
}

const fn flash_page(offset: u64) -> PhysicalPage {
    PhysicalPage::new(FLASH + offset).expect("parts of the flash memory start on a page")
}
