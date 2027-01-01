use crate::kernel::{Slot, call};
use crate::layout::DISK_DATA;
pub use choscormobile_disk::layout::{BLOCK_BYTES, SLOTS};
use choscormobile_disk::request::{DESCRIBE, FLUSH, READ, WRITE};
use choscormobile_kcore::system::{Message, Status};

pub struct Disk(pub Slot);

impl Disk {
    pub fn blocks(&self) -> u64 {
        let answer = call(self.0, Message([DESCRIBE, 0, 0, 0]));
        if answer.status == Status::Completed {
            answer.message.0[1]
        } else {
            0
        }
    }

    pub fn read(&self, first_block: u64, count: u16) -> bool {
        self.ask(READ, first_block, count)
    }

    pub fn write(&self, first_block: u64, count: u16) -> bool {
        self.ask(WRITE, first_block, count)
    }

    pub fn flush(&self) -> bool {
        self.ask(FLUSH, 0, 0)
    }

    fn ask(&self, operation: u64, first_block: u64, count: u16) -> bool {
        let request = Message([operation, first_block, u64::from(count), 0]);
        let answer = call(self.0, request);
        answer.status == Status::Completed && answer.message.0[0] == 1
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
