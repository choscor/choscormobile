use crate::counter::OneWayBits;
use core::ptr;

const PROGRAM_WORD: u32 = 0x0040_0040;
const READ_WORDS: u32 = 0x00FF_00FF;
const IS_DONE: u32 = 0x0080_0080;

pub struct Flash {
    start: usize,
}

impl Flash {
    #[must_use]
    pub const unsafe fn at(start: usize) -> Self {
        Self { start }
    }

    pub fn make_readable(&mut self) {
        unsafe { self.word(0).write_volatile(READ_WORDS) };
    }

    const fn word(&self, number: usize) -> *mut u32 {
        ptr::with_exposed_provenance_mut(self.start + number * size_of::<u32>())
    }
}

impl OneWayBits for Flash {
    fn read(&self, word: usize) -> u32 {
        unsafe { self.word(word).read_volatile() }
    }

    fn clear(&mut self, word: usize, kept: u32) {
        let place = self.word(word);
        unsafe {
            place.write_volatile(PROGRAM_WORD);
            place.write_volatile(kept);
            while place.read_volatile() & IS_DONE != IS_DONE {}
            place.write_volatile(READ_WORDS);
        }
    }
}
