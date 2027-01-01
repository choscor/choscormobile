use crate::system::{MESSAGE_WORDS, Message};

pub const SEED_BYTES: usize = 32;

const KEY_WORDS: usize = 8;
const BLOCK_WORDS: usize = 16;
const DOUBLE_ROUNDS: usize = 10;
const CONSTANTS: [u32; 4] = [0x6170_7865, 0x3320_646E, 0x7962_2D32, 0x6B20_6574];

pub struct Generator {
    key: Option<[u32; KEY_WORDS]>,
}

impl Generator {
    pub const WITHOUT_SEED: Self = Self { key: None };

    pub fn from_seed(seed: &[u8; SEED_BYTES]) -> Self {
        let mut key = [0; KEY_WORDS];
        for (word, bytes) in key.iter_mut().zip(seed.as_chunks().0) {
            *word = u32::from_le_bytes(*bytes);
        }
        Self { key: Some(key) }
    }

    pub fn generate(&mut self) -> Option<Message> {
        let block = chacha20_block(&self.key?, [0; 4]);
        let (next_key, output) = block.split_at(KEY_WORDS);
        self.key = next_key.try_into().ok();
        let mut words = [0; MESSAGE_WORDS];
        for (word, halves) in words.iter_mut().zip(output.as_chunks::<2>().0) {
            *word = u64::from(halves[0]) | u64::from(halves[1]) << 32;
        }
        Some(Message(words))
    }
}

pub fn chacha20_block(key: &[u32; KEY_WORDS], counter_and_nonce: [u32; 4]) -> [u32; BLOCK_WORDS] {
    let mut start = [0; BLOCK_WORDS];
    start[..4].copy_from_slice(&CONSTANTS);
    start[4..12].copy_from_slice(key);
    start[12..].copy_from_slice(&counter_and_nonce);
    let mut state = start;
    for _ in 0..DOUBLE_ROUNDS {
        for column in 0..4 {
            mix(&mut state, [column, column + 4, column + 8, column + 12]);
        }
        for diagonal in 0..4 {
            mix(
                &mut state,
                [
                    diagonal,
                    4 + (diagonal + 1) % 4,
                    8 + (diagonal + 2) % 4,
                    12 + (diagonal + 3) % 4,
                ],
            );
        }
    }
    for (word, first) in state.iter_mut().zip(start) {
        *word = word.wrapping_add(first);
    }
    state
}

const fn mix(state: &mut [u32; BLOCK_WORDS], [a, b, c, d]: [usize; 4]) {
    add_and_rotate(state, a, b, d, 16);
    add_and_rotate(state, c, d, b, 12);
    add_and_rotate(state, a, b, d, 8);
    add_and_rotate(state, c, d, b, 7);
}

const fn add_and_rotate(
    state: &mut [u32; BLOCK_WORDS],
    sum: usize,
    added: usize,
    rotated: usize,
    bits: u32,
) {
    state[sum] = state[sum].wrapping_add(state[added]);
    state[rotated] = (state[rotated] ^ state[sum]).rotate_left(bits);
}
