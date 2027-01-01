const COUNT: u32 = 64;
pub const WORDS: usize = COUNT as usize;
pub const MOST_AGE: u32 = COUNT * u32::BITS;

pub trait OneWayBits {
    fn read(&self, word: usize) -> u32;
    fn clear(&mut self, word: usize, kept: u32);
}

#[must_use]
pub fn least_age(bits: &impl OneWayBits) -> u32 {
    (0..WORDS).map(|word| bits.read(word).count_zeros()).sum()
}

#[must_use]
pub fn raise(bits: &mut impl OneWayBits, age: u32) -> bool {
    if age > MOST_AGE {
        return false;
    }
    for word in 0..WORDS {
        let missing = age.saturating_sub(least_age(bits));
        let before = bits.read(word);
        let mut kept = before;
        for _ in 0..missing.min(before.count_ones()) {
            kept &= kept - 1;
        }
        if kept != before {
            bits.clear(word, kept);
        }
    }
    least_age(bits) >= age
}
