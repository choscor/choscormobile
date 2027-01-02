use crate::chip::{Chip, WORD};
use crate::counter::OneWayBits;
use core::ptr;

const PROGRAM_WORD: u32 = 0x0040_0040;
const READ_WORDS: u32 = 0x00FF_00FF;
const IS_DONE: u32 = 0x0080_0080;
const ERASE: u32 = 0x0020_0020;
const WRITE_TOGETHER: u32 = 0x00E8_00E8;
const CONFIRM: u32 = 0x00D0_00D0;
const WORDS_TOGETHER: usize = 256;
const ONE_FOR_EACH_CHIP: u32 = 0x0001_0001;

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

    fn wait(place: *mut u32) {
        while unsafe { place.read_volatile() } & IS_DONE != IS_DONE {}
    }

    const fn word(&self, number: usize) -> *mut u32 {
        ptr::with_exposed_provenance_mut(self.start + number * WORD)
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
            Self::wait(place);
            place.write_volatile(READ_WORDS);
        }
    }
}

impl Chip for Flash {
    fn erase(&mut self, offset: usize) {
        let place = self.word(offset / WORD);
        unsafe {
            place.write_volatile(ERASE);
            place.write_volatile(CONFIRM);
            Self::wait(place);
            place.write_volatile(READ_WORDS);
        }
    }

    fn write(&mut self, offset: usize, words: &[u32]) {
        for (part, words) in (0..).zip(words.chunks(WORDS_TOGETHER)) {
            let first = offset / WORD + part * WORDS_TOGETHER;
            let place = self.word(first);
            let others = (1..words.len()).fold(0, |count, _| count + ONE_FOR_EACH_CHIP);
            unsafe {
                place.write_volatile(WRITE_TOGETHER);
                Self::wait(place);
                place.write_volatile(others);
                for (number, word) in (first..).zip(words) {
                    self.word(number).write_volatile(*word);
                }
                place.write_volatile(CONFIRM);
                Self::wait(place);
                place.write_volatile(READ_WORDS);
            }
        }
    }
}
