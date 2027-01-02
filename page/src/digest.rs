use alloc::vec::Vec;

use crate::scripts::base64;

const ROOTS: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

const LONG_ROOTS: [u64; 80] = [
    0x428a_2f98_d728_ae22,
    0x7137_4491_23ef_65cd,
    0xb5c0_fbcf_ec4d_3b2f,
    0xe9b5_dba5_8189_dbbc,
    0x3956_c25b_f348_b538,
    0x59f1_11f1_b605_d019,
    0x923f_82a4_af19_4f9b,
    0xab1c_5ed5_da6d_8118,
    0xd807_aa98_a303_0242,
    0x1283_5b01_4570_6fbe,
    0x2431_85be_4ee4_b28c,
    0x550c_7dc3_d5ff_b4e2,
    0x72be_5d74_f27b_896f,
    0x80de_b1fe_3b16_96b1,
    0x9bdc_06a7_25c7_1235,
    0xc19b_f174_cf69_2694,
    0xe49b_69c1_9ef1_4ad2,
    0xefbe_4786_384f_25e3,
    0x0fc1_9dc6_8b8c_d5b5,
    0x240c_a1cc_77ac_9c65,
    0x2de9_2c6f_592b_0275,
    0x4a74_84aa_6ea6_e483,
    0x5cb0_a9dc_bd41_fbd4,
    0x76f9_88da_8311_53b5,
    0x983e_5152_ee66_dfab,
    0xa831_c66d_2db4_3210,
    0xb003_27c8_98fb_213f,
    0xbf59_7fc7_beef_0ee4,
    0xc6e0_0bf3_3da8_8fc2,
    0xd5a7_9147_930a_a725,
    0x06ca_6351_e003_826f,
    0x1429_2967_0a0e_6e70,
    0x27b7_0a85_46d2_2ffc,
    0x2e1b_2138_5c26_c926,
    0x4d2c_6dfc_5ac4_2aed,
    0x5338_0d13_9d95_b3df,
    0x650a_7354_8baf_63de,
    0x766a_0abb_3c77_b2a8,
    0x81c2_c92e_47ed_aee6,
    0x9272_2c85_1482_353b,
    0xa2bf_e8a1_4cf1_0364,
    0xa81a_664b_bc42_3001,
    0xc24b_8b70_d0f8_9791,
    0xc76c_51a3_0654_be30,
    0xd192_e819_d6ef_5218,
    0xd699_0624_5565_a910,
    0xf40e_3585_5771_202a,
    0x106a_a070_32bb_d1b8,
    0x19a4_c116_b8d2_d0c8,
    0x1e37_6c08_5141_ab53,
    0x2748_774c_df8e_eb99,
    0x34b0_bcb5_e19b_48a8,
    0x391c_0cb3_c5c9_5a63,
    0x4ed8_aa4a_e341_8acb,
    0x5b9c_ca4f_7763_e373,
    0x682e_6ff3_d6b2_b8a3,
    0x748f_82ee_5def_b2fc,
    0x78a5_636f_4317_2f60,
    0x84c8_7814_a1f0_ab72,
    0x8cc7_0208_1a64_39ec,
    0x90be_fffa_2363_1e28,
    0xa450_6ceb_de82_bde9,
    0xbef9_a3f7_b2c6_7915,
    0xc671_78f2_e372_532b,
    0xca27_3ece_ea26_619c,
    0xd186_b8c7_21c0_c207,
    0xeada_7dd6_cde0_eb1e,
    0xf57d_4f7f_ee6e_d178,
    0x06f0_67aa_7217_6fba,
    0x0a63_7dc5_a2c8_98a6,
    0x113f_9804_bef9_0dae,
    0x1b71_0b35_131c_471b,
    0x28db_77f5_2304_7d84,
    0x32ca_ab7b_40c7_2493,
    0x3c9e_be0a_15c9_bebc,
    0x431d_67c4_9c10_0d4c,
    0x4cc5_d4be_cb3e_42b6,
    0x597f_299c_fc65_7e2a,
    0x5fcb_6fab_3ad6_faec,
    0x6c44_198c_4a47_5817,
];

const START_OF_512: [u64; 8] = [
    0x6a09_e667_f3bc_c908,
    0xbb67_ae85_84ca_a73b,
    0x3c6e_f372_fe94_f82b,
    0xa54f_f53a_5f1d_36f1,
    0x510e_527f_ade6_82d1,
    0x9b05_688c_2b3e_6c1f,
    0x1f83_d9ab_fb41_bd6b,
    0x5be0_cd19_137e_2179,
];

const START_OF_384: [u64; 8] = [
    0xcbbb_9d5d_c105_9ed8,
    0x629a_292a_367c_d507,
    0x9159_015a_3070_dd17,
    0x152f_ecd8_f70e_5939,
    0x6733_2667_ffc0_0b31,
    0x8eb4_4a87_6858_1511,
    0xdb0c_2e0d_64f9_8fa7,
    0x47b5_481d_befa_4fa4,
];

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut hash: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend((data.len() as u64 * 8).to_be_bytes());
    for block in padded.as_chunks::<64>().0 {
        let mut words = [0_u32; 64];
        for (word, bytes) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        for at in 16..64 {
            let (early, late) = (words[at - 15], words[at - 2]);
            let early = early.rotate_right(7) ^ early.rotate_right(18) ^ early >> 3;
            let late = late.rotate_right(17) ^ late.rotate_right(19) ^ late >> 10;
            words[at] = words[at - 16]
                .wrapping_add(early)
                .wrapping_add(words[at - 7])
                .wrapping_add(late);
        }
        let mut state = hash;
        for (root, word) in ROOTS.iter().zip(words) {
            let [one, two, three, four, five, six, seven, eight] = state;
            let high = five.rotate_right(6) ^ five.rotate_right(11) ^ five.rotate_right(25);
            let first = eight
                .wrapping_add(high)
                .wrapping_add(five & six ^ !five & seven)
                .wrapping_add(*root)
                .wrapping_add(word);
            let low = one.rotate_right(2) ^ one.rotate_right(13) ^ one.rotate_right(22);
            let second = low.wrapping_add(one & two ^ one & three ^ two & three);
            state = [
                first.wrapping_add(second),
                one,
                two,
                three,
                four.wrapping_add(first),
                five,
                six,
                seven,
            ];
        }
        for (whole, part) in hash.iter_mut().zip(state) {
            *whole = whole.wrapping_add(part);
        }
    }
    let mut out = [0; 32];
    for (bytes, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(hash) {
        *bytes = word.to_be_bytes();
    }
    out
}

fn long(data: &[u8], mut hash: [u64; 8]) -> Vec<u8> {
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 128 != 112 {
        padded.push(0);
    }
    padded.extend((data.len() as u128 * 8).to_be_bytes());
    for block in padded.as_chunks::<128>().0 {
        let mut words = [0_u64; 80];
        for (word, bytes) in words.iter_mut().zip(block.as_chunks::<8>().0) {
            *word = u64::from_be_bytes(*bytes);
        }
        for at in 16..80 {
            let (early, late) = (words[at - 15], words[at - 2]);
            let early = early.rotate_right(1) ^ early.rotate_right(8) ^ early >> 7;
            let late = late.rotate_right(19) ^ late.rotate_right(61) ^ late >> 6;
            words[at] = words[at - 16]
                .wrapping_add(early)
                .wrapping_add(words[at - 7])
                .wrapping_add(late);
        }
        let mut state = hash;
        for (root, word) in LONG_ROOTS.iter().zip(words) {
            let [one, two, three, four, five, six, seven, eight] = state;
            let high = five.rotate_right(14) ^ five.rotate_right(18) ^ five.rotate_right(41);
            let first = eight
                .wrapping_add(high)
                .wrapping_add(five & six ^ !five & seven)
                .wrapping_add(*root)
                .wrapping_add(word);
            let low = one.rotate_right(28) ^ one.rotate_right(34) ^ one.rotate_right(39);
            let second = low.wrapping_add(one & two ^ one & three ^ two & three);
            state = [
                first.wrapping_add(second),
                one,
                two,
                three,
                four.wrapping_add(first),
                five,
                six,
                seven,
            ];
        }
        for (known, new) in hash.iter_mut().zip(state) {
            *known = known.wrapping_add(new);
        }
    }
    hash.iter().flat_map(|word| word.to_be_bytes()).collect()
}

pub fn digest(name: &str, data: &[u8]) -> Option<Vec<u8>> {
    Some(match name.to_ascii_lowercase().as_str() {
        "sha256" | "sha-256" => sha256(data).to_vec(),
        "sha384" | "sha-384" => {
            let mut found = long(data, START_OF_384);
            found.truncate(48);
            found
        }
        "sha512" | "sha-512" => long(data, START_OF_512),
        _ => return None,
    })
}

pub fn is_intact(wanted: &str, data: &[u8]) -> bool {
    let known = |name: &str| matches!(name, "sha256" | "sha384" | "sha512");
    let all: Vec<(&str, &str)> = wanted
        .split_ascii_whitespace()
        .filter_map(|word| word.split_once('-'))
        .filter(|(name, _)| known(name))
        .collect();
    let Some(strongest) = all.iter().map(|(name, _)| *name).max() else {
        return true;
    };
    let found = digest(strongest, data).map(|found| base64(&found));
    all.iter().any(|(name, text)| {
        let text = text.split('?').next().unwrap_or_default();
        let text = text.replace('-', "+").replace('_', "/");
        *name == strongest && Some(text) == found
    })
}

#[cfg(test)]
mod tests {
    use super::{digest, is_intact};

    #[test]
    fn digests_are_the_published_ones() {
        let starts = [
            ("SHA-256", [0xBA, 0x78, 0x16, 0xBF], 32),
            ("SHA-384", [0xCB, 0x00, 0x75, 0x3F], 48),
            ("SHA-512", [0xDD, 0xAF, 0x35, 0xA1], 64),
        ];
        for (name, start, length) in starts {
            let found = digest(name, b"abc").unwrap();
            assert_eq!((&found[..4], found.len()), (&start[..], length), "{name}");
        }
    }

    #[test]
    fn a_changed_file_is_not_intact() {
        let right = "sha384-ywB1P0WjXou1oD1pmsZQBycsMqsO3tFjGotgWkP/W+2AhgcroefMI1i67KE0yCWn";
        assert!(is_intact(right, b"abc"));
        assert!(!is_intact(right, b"abd"));
        assert!(is_intact("md5-x", b"abc"));
        let weaker = alloc::format!("sha256-AAAA {right}");
        assert!(is_intact(&weaker, b"abc"));
        assert!(!is_intact(&alloc::format!("{right} sha512-AAAA"), b"abc"));
    }
}
