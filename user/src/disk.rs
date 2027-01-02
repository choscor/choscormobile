use crate::kernel::{NoAnswer, Slot, ask_within};
use crate::layout::DISK_DATA;
pub use choscormobile_disk::layout::{BLOCK_BYTES, SLOTS};
use choscormobile_disk::request::{DESCRIBE, FLUSH, READ, WRITE};
use choscormobile_kcore::system::Message;

const PATIENCE_IN_SECONDS: u64 = 12;

pub struct Disk(pub Slot);

impl Disk {
    pub fn blocks(&self) -> u64 {
        ask_within(PATIENCE_IN_SECONDS, self.0, Message([DESCRIBE, 0, 0, 0]))
            .map_or(0, |answer| answer.0[1])
    }

    pub fn read(&self, first_block: u64, count: u16) -> Result<bool, NoAnswer> {
        self.ask(READ, first_block, count)
    }

    pub fn write(&self, first_block: u64, count: u16) -> Result<bool, NoAnswer> {
        self.ask(WRITE, first_block, count)
    }

    pub fn flush(&self) -> Result<bool, NoAnswer> {
        self.ask(FLUSH, 0, 0)
    }

    fn ask(&self, operation: u64, first_block: u64, count: u16) -> Result<bool, NoAnswer> {
        let request = Message([operation, first_block, u64::from(count), 0]);
        ask_within(PATIENCE_IN_SECONDS, self.0, request).map(|answer| answer.0[0] == 1)
    }

    pub fn load_word(&self, page: u16, word: usize) -> u64 {
        unsafe { Self::word(page, word).read_volatile() }
    }

    pub fn store_word(&mut self, page: u16, word: usize, value: u64) {
        unsafe { Self::word(page, word).write_volatile(value) };
    }

    fn word(page: u16, word: usize) -> *mut u64 {
        assert!(page < SLOTS && word < BLOCK_BYTES / size_of::<u64>());
        (DISK_DATA as *mut u64)
            .wrapping_add(usize::from(page) * BLOCK_BYTES / size_of::<u64>() + word)
    }
}
