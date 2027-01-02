use choscormobile_kcore::device_tree::{
    HEADER_BYTES, core_addresses, core_capacity, file_from_firmware, find_property, has_part,
    memory, taken_memory,
};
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
    tree_of(&structure, names)
}

fn tree_of(structure: &[u8], names: &[u8]) -> Vec<u8> {
    const LISTED_FIRST: [u64; 4] = [0x4000_0400, 0x20, 0, 0];
    let structure_start = HEADER_BYTES + size_of_val(&LISTED_FIRST);
    let names_start = structure_start + structure.len();
    let total = names_start + names.len();
    let mut tree = vec![0; HEADER_BYTES];
    for (position, value) in [
        0xD00D_FEED,
        total,
        structure_start,
        names_start,
        HEADER_BYTES,
    ]
    .into_iter()
    .enumerate()
    {
        let bytes = u32::try_from(value).unwrap().to_be_bytes();
        tree[position * 4..][..4].copy_from_slice(&bytes);
    }
    tree.extend(LISTED_FIRST.iter().flat_map(|word| word.to_be_bytes()));
    tree.extend(structure);
    tree.extend(names);
    tree
}

fn phone_tree() -> Vec<u8> {
    phone_tree_with_file(&[0x40, 0, 2, 0], &[0, 0, 0, 0, 0x40, 0, 3, 7])
}

fn phone_tree_with_file(file_start: &[u8], file_end: &[u8]) -> Vec<u8> {
    let names = b"reg\0compatible\0linux,initrd-start\0linux,initrd-end\0capacity-dmips-mhz\0";
    let mut structure = Vec::new();
    let begin = |name: &[u8]| [&1_u32.to_be_bytes()[..], name, &[0; 4][name.len() % 4..]].concat();
    let property = |name: u32, value: &[u8]| {
        let length = u32::try_from(value.len()).unwrap();
        let padding = &[0; 3][..(4 - value.len() % 4) % 4];
        let words = [3, length, name].map(u32::to_be_bytes).concat();
        [&words[..], value, padding].concat()
    };
    let end = 2_u32.to_be_bytes();
    structure.extend(begin(b""));
    structure.extend(begin(b"cpus"));
    for (name, address) in [
        (b"cpu@0", &[0, 0, 0, 0][..]),
        (b"cpu@1", &[0, 0, 1, 0]),
        (b"cpu@2", &[0, 0, 0, 1, 0, 0, 7, 2]),
        (b"cache", &[0, 0, 0, 9]),
    ] {
        structure.extend(begin(name));
        structure.extend(property(0, address));
        if name == b"cpu@2" {
            structure.extend(property(51, &[0, 0, 4, 0]));
        }
        structure.extend(end);
    }
    structure.extend(end);
    let pairs = |pairs: &[u64]| {
        pairs
            .iter()
            .flat_map(|word| word.to_be_bytes())
            .collect::<Vec<_>>()
    };
    structure.extend(begin(b"memory@40000000"));
    structure.extend(property(
        0,
        &pairs(&[0x4000_0000, 0x1000, 0x1_0000_0000, 0x2000]),
    ));
    structure.extend(end);
    structure.extend(begin(b"reserved-memory"));
    structure.extend(begin(b"firmware@40000800"));
    structure.extend(property(0, &pairs(&[0x4000_0800, 0x100])));
    structure.extend([end, end].concat());
    structure.extend(begin(b"chosen"));
    structure.extend(property(15, file_start));
    structure.extend(property(34, file_end));
    structure.extend(end);
    structure.extend(begin(b"soc"));
    structure.extend(begin(b"interrupts"));
    structure.extend(property(4, b"maker,chip\0arm,gic-v3\0"));
    structure.extend([end, end, end, 9_u32.to_be_bytes()].concat());
    tree_of(&structure, names)
}

#[test]
fn cores_and_parts_are_read_from_a_phone_with_nested_parts() {
    let tree = phone_tree();
    let cores: Vec<_> = core_addresses(&tree).collect();
    assert_eq!(cores, [0, 0x100, 0x1_0000_0702]);
    assert!(has_part(&tree, b"arm,gic-v3") && has_part(&tree, b"maker,chip"));
    assert!(!has_part(&tree, b"arm,gic") && !has_part(&tree, b"gic-v3"));
    assert_eq!(core_capacity(&tree, 0x1_0000_0702), Some(1024));
    assert_eq!(core_capacity(&tree, 0x100), None);
    assert_eq!(core_capacity(&tree, 0x702), None);
    assert_eq!(core_addresses(&example_tree()).count(), 0);
}

#[test]
fn memory_and_its_taken_parts_are_read_from_a_phone() {
    let tree = phone_tree();
    let found: Vec<_> = memory(&tree).collect();
    assert_eq!(
        found,
        [0x4000_0000..0x4000_1000, 0x1_0000_0000..0x1_0000_2000]
    );
    let taken: Vec<_> = taken_memory(&tree).collect();
    assert_eq!(taken, [0x4000_0800..0x4000_0900, 0x4000_0400..0x4000_0420]);
}

#[test]
fn the_file_from_the_firmware_must_lie_in_memory() {
    let found = |start: &[u8], end: &[u8]| file_from_firmware(&phone_tree_with_file(start, end));
    assert_eq!(
        file_from_firmware(&phone_tree()),
        Some(0x4000_0200..0x4000_0307)
    );
    assert_eq!(found(&[0x40, 0, 2, 0], &[0x40, 0, 0x10, 1]), None);
    assert_eq!(found(&[0x3F, 0, 2, 0], &[0x40, 0, 3, 0]), None);
    assert_eq!(found(&[0x40, 0, 3, 0], &[0x40, 0, 2, 0]), None);
    assert_eq!(found(&[0x40, 0, 3, 0], &[0x40, 0, 3, 0]), None);
    assert_eq!(found(&[0x40, 0, 3], &[0x40, 0, 4, 0]), None);
    assert_eq!(file_from_firmware(&example_tree()), None);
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
    let whole_phone = phone_tree();
    for length in 0..whole_phone.len() {
        let _ = core_addresses(&whole_phone[..length]).count();
    }
    for position in 0..whole_phone.len() {
        for value in [0, 1, 2, 3, 4, 0x7F, 0x80, 0xFF] {
            let mut damaged = whole_phone.clone();
            damaged[position] = value;
            assert!(core_addresses(&damaged).count() <= whole_phone.len());
            let _ = has_part(&damaged, b"arm,gic-v3");
            let _ = core_capacity(&damaged, 0x1_0000_0702);
            let file = file_from_firmware(&damaged);
            assert!(file.is_none_or(|file| file.start < file.end));
            assert!(memory(&damaged).chain(taken_memory(&damaged)).count() <= whole_phone.len());
        }
    }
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
