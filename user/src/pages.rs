use crate::dice::Dice;
use crate::kernel::{give_pages_back, map_pages};
use crate::layout::{PAGE_SIZE, SCRATCH_PAGES};
use choscormobile_kcore::system::Status;

const PAGES: usize = 16;
const MOST_AT_ONCE: u64 = 5;
const WORDS_PER_PAGE: usize = PAGE_SIZE / size_of::<u64>();

pub struct KnownPages([Option<u64>; PAGES]);

impl KnownPages {
    pub const NONE: Self = Self([None; PAGES]);

    #[must_use]
    pub fn try_something(&mut self, dice: &mut Dice) -> bool {
        let first = index(dice.below(PAGES as u64));
        let end = PAGES.min(first + 1 + index(dice.below(MOST_AT_ONCE)));
        let kept = (first..end).all(|page| self.is_as_written(page));
        kept && if dice.is_one_in(2) {
            self.map(first, end, dice)
        } else {
            self.give_back(first, end)
        }
    }

    fn map(&mut self, first: usize, end: usize, dice: &mut Dice) -> bool {
        let free = self.0[first..end].iter();
        let free = free.take_while(|page| page.is_none()).count();
        let (status, mapped) = map_pages(address_of(first), (end - first) as u64);
        let mapped = index(mapped);
        if mapped > free || (status == Status::Completed) != (mapped == end - first) {
            return false;
        }
        (first..first + mapped).all(|page| {
            let was_empty = words_of(page).all(|word| unsafe { word.read_volatile() } == 0);
            let mark = dice.word();
            words_of(page).for_each(|word| unsafe { word.write_volatile(mark) });
            self.0[page] = Some(mark);
            was_empty
        })
    }

    fn give_back(&mut self, first: usize, end: usize) -> bool {
        let held = self.0[first..end].iter();
        let held = held.take_while(|page| page.is_some()).count();
        let (status, taken) = give_pages_back(address_of(first), (end - first) as u64);
        self.0[first..first + held].fill(None);
        index(taken) == held && (status == Status::Completed) == (held == end - first)
    }

    fn is_as_written(&self, page: usize) -> bool {
        self.0[page]
            .is_none_or(|mark| words_of(page).all(|word| unsafe { word.read_volatile() } == mark))
    }
}

fn index(number: u64) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
}

const fn address_of(page: usize) -> usize {
    SCRATCH_PAGES + page * PAGE_SIZE
}

fn words_of(page: usize) -> impl Iterator<Item = *mut u64> {
    let start = address_of(page) as *mut u64;
    (0..WORDS_PER_PAGE).map(move |word| start.wrapping_add(word))
}
