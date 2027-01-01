use choscormobile_heap::classes::{CLASSES, LARGEST_SMALL, SMALLEST, class_of};
use choscormobile_heap::runs::Runs;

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
