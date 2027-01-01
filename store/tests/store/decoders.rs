use crate::simulated::{Numbers, pattern};
use choscormobile_store::error::StoreError;
use choscormobile_store::listing::{
    Files, MOST_APPS, MOST_FILES, decode_files, decode_table, encode_files, encode_table,
};
use choscormobile_store::object::{ENCODED_BYTES, MOST_BYTES, Object};
use choscormobile_store::seal::Key;
use choscormobile_store::space::Space;

fn object(length: u64) -> Object {
    let mut bytes = [7; ENCODED_BYTES];
    bytes[..8].copy_from_slice(&length.to_le_bytes());
    Object::decode(&bytes).unwrap()
}

#[test]
fn listings_and_tables_decode_to_what_was_encoded() {
    let files: Files = (0..MOST_FILES)
        .map(|number| (number.to_le_bytes().to_vec(), object(number as u64)))
        .collect();
    assert_eq!(decode_files(&encode_files(&files)), Ok(files.clone()));
    let mut too_many = files;
    too_many.insert(b"one more".to_vec(), object(1));
    assert_eq!(
        decode_files(&encode_files(&too_many)),
        Err(StoreError::Damaged)
    );
    let key = Key::new([3; 32]);
    let listing = object(5);
    let table = |apps: usize| encode_table((0..).take(apps).map(|app| (app, &key, &listing)));
    let decoded = decode_table(&table(MOST_APPS)).unwrap();
    assert_eq!(decoded.len(), MOST_APPS);
    assert!(
        decoded.iter().zip(0..).all(|(entry, app)| {
            entry.app == app && entry.key == key && entry.listing == listing
        })
    );
    assert!(decode_table(&table(MOST_APPS + 1)).is_err());
}

#[test]
fn damaged_listings_are_refused() {
    let entry = |name: &[u8]| {
        let mut bytes = vec![u8::try_from(name.len()).unwrap()];
        bytes.extend_from_slice(name);
        bytes.extend_from_slice(&object(1).encode());
        bytes
    };
    assert!(decode_files(&entry(b"name")).is_ok());
    for damaged in [
        entry(b""),
        entry(&[b'x'; 65]),
        [entry(b"same"), entry(b"same")].concat(),
        entry(b"name")[..40].to_vec(),
    ] {
        assert_eq!(decode_files(&damaged), Err(StoreError::Damaged));
    }
    let mut too_long = object(1).encode();
    too_long[..8].copy_from_slice(&(MOST_BYTES + 1).to_le_bytes());
    assert_eq!(Object::decode(&too_long), None);
}

#[test]
fn any_bytes_are_decoded_or_refused() {
    let mut numbers = Numbers(1);
    for seed in 0..100_000 {
        let mut bytes = pattern(seed, numbers.below(300));
        if let Some(first) = bytes.first_mut() {
            *first %= 70;
        }
        drop(decode_files(&bytes));
        drop(decode_table(&bytes));
        let _ = Object::decode(&bytes);
    }
}

#[test]
fn a_block_has_one_owner_at_a_time() {
    let mut space = Space::new(10, 200, 190).unwrap();
    assert_eq!(space.take(0), Ok(190));
    assert_eq!(space.claim(190), Err(StoreError::Damaged));
    for outside in [0, 9, 200, u32::MAX] {
        assert_eq!(space.claim(outside), Err(StoreError::Damaged));
    }
    let taken: std::collections::BTreeSet<u32> =
        core::iter::from_fn(|| space.take(5).ok()).collect();
    assert_eq!((taken.len(), space.free()), (184, 5));
    assert!(
        taken
            .iter()
            .all(|block| (10..200).contains(block) && *block != 190)
    );
    space.release(50);
    space.release(50);
    assert_eq!((space.free(), space.is_used(50)), (6, false));
}
