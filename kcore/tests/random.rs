use choscormobile_kcore::device_tree::{HEADER_BYTES, find_property};
use choscormobile_kcore::random::{Generator, SEED_BYTES, chacha20_block};

#[test]
fn the_block_function_matches_the_published_example() {
    let key = [
        0x0302_0100,
        0x0706_0504,
        0x0B0A_0908,
        0x0F0E_0D0C,
        0x1312_1110,
        0x1716_1514,
        0x1B1A_1918,
        0x1F1E_1D1C,
    ];
    let rfc_8439_section_2_3_2 = [
        0xE4E7_F110,
        0x1559_3BD1,
        0x1FDD_0F50,
        0xC471_20A3,
        0xC7F4_D1C7,
        0x0368_C033,
        0x9AAA_2204,
        0x4E6C_D4C3,
        0x4664_82D2,
        0x09AA_9F07,
        0x05D7_C214,
        0xA202_8BD9,
        0xD19C_12B5,
        0xB94E_16DE,
        0xE883_D0CB,
        0x4E3C_50A2,
    ];
    assert_eq!(
        chacha20_block(&key, [1, 0x0900_0000, 0x4A00_0000, 0]),
        rfc_8439_section_2_3_2
    );
}

#[test]
fn outputs_differ_from_each_other_and_between_seeds() {
    let mut first = Generator::from_seed(&[1; SEED_BYTES]);
    let mut second = Generator::from_seed(&[2; SEED_BYTES]);
    let mut outputs: Vec<_> = (0..1000)
        .flat_map(|_| [first.generate().unwrap(), second.generate().unwrap()])
        .flat_map(|message| message.0)
        .collect();
    outputs.sort_unstable();
    outputs.dedup();
    assert_eq!(outputs.len(), 8000);
}

#[test]
fn without_a_seed_there_is_no_output() {
    let mut generator = Generator::WITHOUT_SEED;
    assert_eq!(generator.generate(), None);
}

fn example_tree() -> Vec<u8> {
    let names = b"other\0rng-seed\0";
    let (other, seed) = (0_u32, 6_u32);
    let mut structure = Vec::new();
    let mut word = |value: u32| structure.extend(value.to_be_bytes());
    word(1);
    word(0);
    for (node, contents) in [(*b"aaaaaa\0\0", 0xAAAA_AAAA), (*b"chosen\0\0", 0xCCCC_CCCC)] {
        word(1);
        for part in node.as_chunks().0 {
            word(u32::from_be_bytes(*part));
        }
        for (name, value) in [(other, 0x1111_1111), (seed, contents)] {
            for value in [3, 4, name, value] {
                word(value);
            }
        }
        word(2);
    }
    word(2);
    word(9);
    let names_start = HEADER_BYTES + structure.len();
    let total = names_start + names.len();
    let mut tree = vec![0; HEADER_BYTES];
    for (position, value) in [0xD00D_FEED, total, HEADER_BYTES, names_start]
        .into_iter()
        .enumerate()
    {
        let bytes = u32::try_from(value).unwrap().to_be_bytes();
        tree[position * 4..][..4].copy_from_slice(&bytes);
    }
    tree.extend(structure);
    tree.extend(names);
    tree
}

#[test]
fn a_property_is_found_in_its_own_node_only() {
    let tree = example_tree();
    let found = find_property(&tree, b"chosen", b"rng-seed").unwrap();
    assert_eq!(tree[found], [0xCC; 4]);
    assert_eq!(find_property(&tree, b"chosen", b"missing"), None);
    assert_eq!(find_property(&tree, b"missing", b"rng-seed"), None);
}

#[test]
fn damaged_trees_never_crash_or_point_outside() {
    let tree = example_tree();
    for length in 0..tree.len() {
        let _ = find_property(&tree[..length], b"chosen", b"rng-seed");
    }
    for position in 0..tree.len() {
        for value in [0, 1, 2, 3, 4, 0x7F, 0x80, 0xFF] {
            let mut damaged = tree.clone();
            damaged[position] = value;
            if let Some(found) = find_property(&damaged, b"chosen", b"rng-seed") {
                assert!(damaged.get(found).is_some());
            }
        }
    }
}
