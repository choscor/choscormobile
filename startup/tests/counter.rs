use choscormobile_startup::counter::{MOST_AGE, OneWayBits, WORDS, least_age, raise};

#[derive(Clone)]
struct Fuses {
    words: [u32; WORDS],
    clears_before_cut: usize,
    bits_kept_by_cut: u32,
}

impl Fuses {
    const fn new() -> Self {
        Self {
            words: [u32::MAX; WORDS],
            clears_before_cut: usize::MAX,
            bits_kept_by_cut: 0,
        }
    }
}

impl OneWayBits for Fuses {
    fn read(&self, word: usize) -> u32 {
        self.words[word]
    }

    fn clear(&mut self, word: usize, kept: u32) {
        match self.clears_before_cut {
            0 => {}
            1 => self.words[word] &= kept | self.bits_kept_by_cut,
            _ => self.words[word] &= kept,
        }
        self.clears_before_cut = self.clears_before_cut.saturating_sub(1);
    }
}

#[test]
fn the_counter_reaches_every_age_and_never_goes_back() {
    let mut fuses = Fuses::new();
    assert_eq!(least_age(&fuses), 0);
    for age in 1..=MOST_AGE {
        assert!(raise(&mut fuses, age));
        assert_eq!(least_age(&fuses), age);
        assert!(raise(&mut fuses, age / 2));
        assert_eq!(least_age(&fuses), age);
    }
}

#[test]
fn an_age_that_does_not_fit_uses_nothing_up() {
    let mut fuses = Fuses::new();
    assert!(raise(&mut fuses, 3));
    assert!(!raise(&mut fuses, MOST_AGE + 1));
    assert_eq!(least_age(&fuses), 3);
}

#[test]
fn a_cut_leaves_an_age_between_the_old_and_the_new_one() {
    for (old, new) in [(0, 1), (5, 40), (31, 33), (20, 200)] {
        for clears_before_cut in 0..8 {
            for bits_kept_by_cut in [0, u32::MAX, 0xAAAA_AAAA, 0x0000_FFFF] {
                let mut fuses = Fuses::new();
                assert!(raise(&mut fuses, old));
                fuses.clears_before_cut = clears_before_cut;
                fuses.bits_kept_by_cut = bits_kept_by_cut;
                let has_risen = raise(&mut fuses, new);
                let after = least_age(&fuses);
                assert!((old..=new).contains(&after));
                assert_eq!(has_risen, after == new);
                fuses.clears_before_cut = usize::MAX;
                assert!(raise(&mut fuses, new));
                assert_eq!(least_age(&fuses), new);
            }
        }
    }
}
