use choscormobile_heap::classes::{CLASSES, LARGEST_SMALL, SMALLEST, class_of};
use choscormobile_heap::runs::Runs;
use choscormobile_heap::space::Space;

const STEPS: usize = 200_000;
const UNITS: usize = 512;

struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % limit as u64).unwrap()
    }
}

fn free_units<const MOST: usize>(runs: &Runs<MOST>) -> Vec<bool> {
    let mut free = vec![false; UNITS];
    let mut previous_end = None;
    for (start, end) in runs.iter() {
        assert!(start < end && previous_end.is_none_or(|previous| previous < start));
        free[start..end].fill(true);
        previous_end = Some(end);
    }
    free
}

fn use_at_random<const MOST: usize>(seed: u64) -> (Runs<MOST>, Vec<bool>) {
    let mut dice = Dice(seed);
    let mut runs = Runs::<MOST>::new();
    runs.give(0, UNITS);
    let mut used: Vec<(usize, usize)> = Vec::new();
    let mut is_used = vec![false; UNITS];
    for _ in 0..STEPS {
        if dice.below(2) == 0 {
            let size = 1 + dice.below(40);
            let fits = runs.iter().any(|(start, end)| end - start >= size);
            let taken = runs.take(size);
            assert_eq!(taken.is_some(), fits);
            if let Some(start) = taken {
                assert!(is_used[start..start + size].iter().all(|used| !used));
                is_used[start..start + size].fill(true);
                used.push((start, size));
            }
        } else if !used.is_empty() {
            let (start, size) = used.swap_remove(dice.below(used.len()));
            is_used[start..start + size].fill(false);
            runs.give(start, size);
        }
        let free = free_units(&runs);
        assert!((0..UNITS).all(|unit| !(free[unit] && is_used[unit])));
    }
    for (start, size) in used {
        runs.give(start, size);
    }
    (runs, is_used)
}

#[test]
fn freed_memory_joins_again_into_one_piece() {
    for seed in 1..=3 {
        let (runs, _) = use_at_random::<256>(seed);
        assert_eq!(runs.iter().collect::<Vec<_>>(), [(0, UNITS)]);
    }
}

#[test]
fn a_full_list_forgets_memory_but_never_gives_it_out_twice() {
    for seed in 1..=3 {
        use_at_random::<4>(seed);
    }
}

#[test]
fn free_memory_at_the_end_is_found() {
    let mut runs = Runs::<4>::new();
    assert_eq!(runs.free_before(10), 0);
    runs.give(2, 3);
    runs.give(7, 3);
    assert_eq!(runs.free_before(10), 3);
    assert_eq!(runs.free_before(11), 0);
}

const PAGE: usize = 8;
const MOST_MAPPED_AT_ONCE: usize = 3;

struct Phone<const MOST: usize> {
    space: Space<PAGE, MOST>,
    is_mapped: Vec<bool>,
    used: Vec<(usize, usize)>,
}

impl<const MOST: usize> Phone<MOST> {
    const fn new() -> Self {
        Self {
            space: Space::starting_at(0),
            is_mapped: Vec::new(),
            used: Vec::new(),
        }
    }

    fn take(&mut self, size: usize) {
        let start = loop {
            if let Some(start) = self.space.take(size) {
                break start;
            }
            let (start, bytes) = self.space.place_to_map(size).unwrap();
            let bytes = bytes.min(MOST_MAPPED_AT_ONCE * PAGE);
            assert!(bytes > 0 && start.is_multiple_of(PAGE) && bytes.is_multiple_of(PAGE));
            let end = start + bytes;
            self.is_mapped.resize(self.is_mapped.len().max(end), false);
            assert!(self.is_mapped[start..end].iter().all(|mapped| !mapped));
            self.is_mapped[start..end].fill(true);
            self.space.has_mapped(start, bytes);
        };
        assert!(
            self.is_mapped[start..start + size]
                .iter()
                .all(|mapped| *mapped)
        );
        let overlaps =
            |&(other, length): &(usize, usize)| start < other + length && other < start + size;
        assert!(!self.used.iter().any(overlaps));
        self.used.push((start, size));
    }

    fn give_back(&mut self) {
        while let Some((start, bytes)) = self.space.pages_to_give_back(5) {
            assert!(start.is_multiple_of(PAGE) && bytes.is_multiple_of(PAGE));
            let end = start + bytes;
            assert!(self.is_mapped[start..end].iter().all(|mapped| *mapped));
            let overlaps =
                |&(other, length): &(usize, usize)| start < other + length && other < end;
            assert!(!self.used.iter().any(overlaps));
            self.is_mapped[start..end].fill(false);
            self.space.has_given_back(start, bytes);
        }
    }

    fn live_a_day(&mut self, seed: u64) {
        let mut dice = Dice(seed);
        for _ in 0..STEPS / 10 {
            match dice.below(40) {
                0 => self.give_back(),
                1..=20 if self.used.len() < 60 => self.take(1 + dice.below(60)),
                _ if !self.used.is_empty() => {
                    let (start, size) = self.used.swap_remove(dice.below(self.used.len()));
                    self.space.give(start, size);
                }
                _ => {}
            }
        }
    }
}

#[test]
fn memory_given_back_to_the_kernel_is_mapped_again_before_it_is_used() {
    for seed in 1..=3 {
        let mut phone = Phone::<256>::new();
        phone.live_a_day(seed);
        let addresses = phone.is_mapped.len();
        for (start, size) in std::mem::take(&mut phone.used) {
            phone.space.give(start, size);
        }
        phone.give_back();
        assert!(phone.is_mapped.iter().all(|mapped| !mapped));
        phone.live_a_day(seed);
        assert!(phone.is_mapped.len() <= addresses * 5 / 4);
    }
}

#[test]
fn full_lists_never_lead_to_memory_that_is_not_there() {
    for seed in 1..=3 {
        Phone::<4>::new().live_a_day(seed);
    }
}

#[test]
fn every_small_size_fits_its_class_with_little_waste() {
    let mut last = 0;
    for size in 0..=LARGEST_SMALL {
        let (class, block) = class_of(size);
        assert!(class < CLASSES && class >= last && class <= last + 1);
        assert!(block >= size && block.is_multiple_of(SMALLEST));
        assert!(block - size < SMALLEST.max(size.div_ceil(4)) || size == 0);
        last = class;
    }
    assert_eq!(last, CLASSES - 1);
}
