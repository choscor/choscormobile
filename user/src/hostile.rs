use crate::dice::Dice;
use crate::layout::PAGE_SIZE;
use choscormobile_kcore::system::Message;

pub const WORDS_PER_PAGE: u64 = PAGE_SIZE as u64 / 8;
const REQUESTS: u64 = 48;
const WORDS_TO_CHANGE: u64 = 24;
const LIMITS: [u64; 10] = [
    u64::MAX,
    1 << 63,
    1 << 32,
    u32::MAX as u64,
    1 << 31,
    1 << 20,
    PAGE_SIZE as u64,
    0xFFFF,
    0xFF,
    0x7F,
];

pub fn message(dice: &mut Dice, known: &[u64]) -> Message {
    let request = if dice.is_one_in(30) {
        word(dice, known)
    } else {
        dice.below(REQUESTS)
    };
    Message([
        request,
        word(dice, known),
        word(dice, known),
        word(dice, known),
    ])
}

pub fn word(dice: &mut Dice, known: &[u64]) -> u64 {
    match dice.below(10) {
        0 => dice.word(),
        1 => dice.pick(&LIMITS).wrapping_add(dice.below(3)),
        2 => dice.below(1 << 16),
        3 => dice.below(64) << 32 | dice.below(64),
        4 => dice.pick(known) ^ (1 << dice.below(64)),
        5 | 6 => dice.pick(known),
        _ => dice.below(12),
    }
}

pub fn fill_window(dice: &mut Dice, known: &[u64], (window, words): (usize, u64)) {
    let window = window as *mut u64;
    let first = if dice.is_one_in(2) {
        0
    } else {
        dice.below(words)
    };
    for place in first..words.min(first + WORDS_TO_CHANGE) {
        let word = word(dice, known);
        let place = usize::try_from(place).unwrap_or(0);
        unsafe { window.wrapping_add(place).write_volatile(word) };
    }
}
