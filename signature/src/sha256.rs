pub const BLOCK_BYTES: usize = 64;
pub const DIGEST_BYTES: usize = 32;
const LENGTH_BYTES: usize = 8;

const START: [u32; 8] = [
    0x6A09_E667,
    0xBB67_AE85,
    0x3C6E_F372,
    0xA54F_F53A,
    0x510E_527F,
    0x9B05_688C,
    0x1F83_D9AB,
    0x5BE0_CD19,
];
const ROUNDS: [u32; 64] = [
    0x428A_2F98,
    0x7137_4491,
    0xB5C0_FBCF,
    0xE9B5_DBA5,
    0x3956_C25B,
    0x59F1_11F1,
    0x923F_82A4,
    0xAB1C_5ED5,
    0xD807_AA98,
    0x1283_5B01,
    0x2431_85BE,
    0x550C_7DC3,
    0x72BE_5D74,
    0x80DE_B1FE,
    0x9BDC_06A7,
    0xC19B_F174,
    0xE49B_69C1,
    0xEFBE_4786,
    0x0FC1_9DC6,
    0x240C_A1CC,
    0x2DE9_2C6F,
    0x4A74_84AA,
    0x5CB0_A9DC,
    0x76F9_88DA,
    0x983E_5152,
    0xA831_C66D,
    0xB003_27C8,
    0xBF59_7FC7,
    0xC6E0_0BF3,
    0xD5A7_9147,
    0x06CA_6351,
    0x1429_2967,
    0x27B7_0A85,
    0x2E1B_2138,
    0x4D2C_6DFC,
    0x5338_0D13,
    0x650A_7354,
    0x766A_0ABB,
    0x81C2_C92E,
    0x9272_2C85,
    0xA2BF_E8A1,
    0xA81A_664B,
    0xC24B_8B70,
    0xC76C_51A3,
    0xD192_E819,
    0xD699_0624,
    0xF40E_3585,
    0x106A_A070,
    0x19A4_C116,
    0x1E37_6C08,
    0x2748_774C,
    0x34B0_BCB5,
    0x391C_0CB3,
    0x4ED8_AA4A,
    0x5B9C_CA4F,
    0x682E_6FF3,
    0x748F_82EE,
    0x78A5_636F,
    0x84C8_7814,
    0x8CC7_0208,
    0x90BE_FFFA,
    0xA450_6CEB,
    0xBEF9_A3F7,
    0xC671_78F2,
];

#[derive(Clone)]
pub struct Sha256 {
    state: [u32; 8],
    waiting: [u8; BLOCK_BYTES],
    length: usize,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self {
            state: START,
            waiting: [0; BLOCK_BYTES],
            length: 0,
        }
    }
}

impl Sha256 {
    #[must_use]
    pub fn of(parts: &[&[u8]]) -> [u8; DIGEST_BYTES] {
        Self::default().with(parts).finish()
    }

    #[must_use]
    pub fn with(mut self, parts: &[&[u8]]) -> Self {
        for part in parts {
            self.take(part);
        }
        self
    }

    fn take(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let filled = self.length % BLOCK_BYTES;
            let (now, later) = bytes.split_at(bytes.len().min(BLOCK_BYTES - filled));
            self.waiting[filled..filled + now.len()].copy_from_slice(now);
            self.length += now.len();
            if self.length.is_multiple_of(BLOCK_BYTES) {
                mix(&mut self.state, &self.waiting);
            }
            bytes = later;
        }
    }

    #[must_use]
    pub fn finish(mut self) -> [u8; DIGEST_BYTES] {
        let bits = (self.length as u64) * 8;
        let filled = self.length % BLOCK_BYTES;
        let blocks = (filled + 1 + LENGTH_BYTES).div_ceil(BLOCK_BYTES);
        let mut end = [0; 2 * BLOCK_BYTES];
        end[0] = 0x80;
        let size = blocks * BLOCK_BYTES - filled;
        end[size - LENGTH_BYTES..size].copy_from_slice(&bits.to_be_bytes());
        self.take(&end[..size]);
        let mut digest = [0; DIGEST_BYTES];
        for (bytes, word) in digest.as_chunks_mut().0.iter_mut().zip(self.state) {
            *bytes = word.to_be_bytes();
        }
        digest
    }
}

fn mix(state: &mut [u32; 8], block: &[u8; BLOCK_BYTES]) {
    let mut words = [0_u32; 64];
    for (word, bytes) in words.iter_mut().zip(block.as_chunks().0) {
        *word = u32::from_be_bytes(*bytes);
    }
    for place in 16..64 {
        let (near, far) = (words[place - 2], words[place - 15]);
        let near = near.rotate_right(17) ^ near.rotate_right(19) ^ (near >> 10);
        let far = far.rotate_right(7) ^ far.rotate_right(18) ^ (far >> 3);
        words[place] = words[place - 16]
            .wrapping_add(far)
            .wrapping_add(words[place - 7])
            .wrapping_add(near);
    }
    let mut now = *state;
    for (word, round) in words.iter().zip(ROUNDS) {
        let [first, second, third, fourth, fifth, sixth, seventh, eighth] = now;
        let turned = fifth.rotate_right(6) ^ fifth.rotate_right(11) ^ fifth.rotate_right(25);
        let chosen = (fifth & sixth) ^ (!fifth & seventh);
        let added = eighth
            .wrapping_add(turned)
            .wrapping_add(chosen)
            .wrapping_add(round)
            .wrapping_add(*word);
        let turned = first.rotate_right(2) ^ first.rotate_right(13) ^ first.rotate_right(22);
        let most = (first & second) ^ (first & third) ^ (second & third);
        now = [
            added.wrapping_add(turned).wrapping_add(most),
            first,
            second,
            third,
            fourth.wrapping_add(added),
            fifth,
            sixth,
            seventh,
        ];
    }
    for (word, change) in state.iter_mut().zip(now) {
        *word = word.wrapping_add(change);
    }
}
