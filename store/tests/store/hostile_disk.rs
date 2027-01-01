use crate::simulated::{
    Contents, Medium, Numbers, PASSCODE, SharedDisk, TestStore, contents, create, open, pattern,
    read,
};
use choscormobile_store::disk::BLOCK_BYTES;
use choscormobile_store::error::StoreError;
use choscormobile_store::root::CHECKED_BYTES;
use choscormobile_store::seal::checksum;
use choscormobile_store::tries::FIRST_FREE_BLOCK;

const BLOCKS: usize = 600;

fn filled_store() -> (Medium, Vec<Medium>, Contents) {
    let disk = SharedDisk::new(BLOCKS);
    let mut store = create(&disk, 3).unwrap();
    let mut history = Vec::new();
    for number in 0..40_u32 {
        let app = number % 3;
        let name = [b'a' + u8::try_from(number % 5).unwrap()];
        let length = if number == 37 {
            900_000
        } else {
            3000 * (number as usize % 4)
        };
        store
            .write(app, &name, &pattern(u64::from(number), length))
            .unwrap();
        history.push(disk.snapshot());
    }
    let expected = contents(&mut store).unwrap();
    (disk.snapshot(), history, expected)
}

fn never_gives_wrong_data(medium: Medium, known: &[&Contents]) -> Result<usize, StoreError> {
    let disk = SharedDisk::holding(medium);
    let mut store = open(&disk, 9, PASSCODE)?;
    let damaged = [0, 1, 2]
        .into_iter()
        .map(|app| count_damaged(&mut store, app, known))
        .sum();
    let _ = store.write(0, b"after", b"still working");
    let _ = store.remove(1, b"a");
    let _ = store.remove_app(2);
    Ok(damaged)
}

fn count_damaged(store: &mut TestStore, app: u32, known: &[&Contents]) -> usize {
    let names: Vec<Vec<u8>> = match store.files(app) {
        Ok(files) => files.map(|(name, _)| name.to_vec()).collect(),
        Err(problem) => {
            assert_eq!(problem, StoreError::Damaged);
            return 1;
        }
    };
    let mut damaged = 0;
    for name in names {
        match read(store, app, &name) {
            Ok(file) => assert!(
                known
                    .iter()
                    .any(|contents| contents.get(&(app, name.clone())) == Some(&file)),
                "app {app} read contents that were never saved"
            ),
            Err(problem) => {
                assert_eq!(problem, StoreError::Damaged);
                damaged += 1;
            }
        }
    }
    damaged
}

fn repair_checksum(medium: &mut Medium, slot: usize) {
    let sum = checksum(&medium.durable[slot][..CHECKED_BYTES]);
    medium.durable[slot][CHECKED_BYTES..CHECKED_BYTES + sum.len()].copy_from_slice(&sum);
}

fn every_state(history: &[Medium]) -> Vec<Contents> {
    history
        .iter()
        .map(|medium| {
            let disk = SharedDisk::holding(medium.clone());
            contents(&mut open(&disk, 1, PASSCODE).unwrap()).unwrap()
        })
        .collect()
}

#[test]
fn one_changed_bit_in_any_block_is_noticed_or_harmless() {
    let (good, _, expected) = filled_store();
    let mut numbers = Numbers(1);
    let mut noticed = 0;
    for block in FIRST_FREE_BLOCK as usize..BLOCKS {
        let mut medium = good.clone();
        let place = numbers.below(BLOCK_BYTES);
        medium.durable[block][place] ^= 1 << numbers.below(8);
        match never_gives_wrong_data(medium, &[&expected]) {
            Ok(damaged) => noticed += usize::from(damaged > 0),
            Err(problem) => {
                assert_eq!(problem, StoreError::Damaged);
                noticed += 1;
            }
        }
    }
    let disk = SharedDisk::holding(good);
    let free = open(&disk, 1, PASSCODE).unwrap().free_blocks() as usize;
    assert_eq!(
        noticed,
        BLOCKS - FIRST_FREE_BLOCK as usize - free,
        "a used block was changed unnoticed"
    );
}

#[test]
fn any_changed_byte_of_the_newest_root_is_refused_even_with_a_new_checksum() {
    let (good, history, _) = filled_store();
    let states = every_state(&history);
    let known: Vec<&Contents> = states.iter().collect();
    let newest = history.len() + 1;
    let slot = newest % 32;
    for place in 0..CHECKED_BYTES {
        let mut medium = good.clone();
        medium.durable[slot][place] ^= 0x10;
        repair_checksum(&mut medium, slot);
        let disk = SharedDisk::holding(medium.clone());
        match open(&disk, 1, PASSCODE) {
            Ok(store) => assert!(store.generation() < newest as u64),
            Err(problem) => assert!(
                matches!(problem, StoreError::NewerFormat | StoreError::Damaged),
                "{problem}"
            ),
        }
        let _ = never_gives_wrong_data(medium, &known);
    }
}

#[test]
fn blocks_moved_or_brought_back_from_the_past_are_noticed() {
    let (good, history, _) = filled_store();
    let states = every_state(&history);
    let known: Vec<&Contents> = states.iter().collect();
    let mut numbers = Numbers(4);
    for _ in 0..600 {
        let mut medium = good.clone();
        for _ in 0..=numbers.below(4) {
            let to = numbers.below(BLOCKS);
            let past = &history[numbers.below(history.len())];
            let from = if numbers.below(2) == 0 {
                to
            } else {
                numbers.below(BLOCKS)
            };
            medium.durable[to] = past.durable[from];
        }
        let _ = never_gives_wrong_data(medium, &known);
    }
}

#[test]
fn random_bytes_anywhere_never_crash_the_store() {
    let (good, history, _) = filled_store();
    let states = every_state(&history);
    let known: Vec<&Contents> = states.iter().collect();
    let mut numbers = Numbers(5);
    for round in 0..1500 {
        let mut medium = good.clone();
        for _ in 0..=numbers.below(20) {
            let block = if numbers.below(2) == 0 {
                numbers.below(32)
            } else {
                numbers.below(BLOCKS)
            };
            let start = numbers.below(BLOCK_BYTES);
            let end = (start + numbers.below(64)).min(BLOCK_BYTES);
            for byte in &mut medium.durable[block][start..end] {
                *byte = u8::try_from(numbers.below(256)).unwrap();
            }
            if block < 32 && round % 2 == 0 {
                let place = 8 + numbers.below(CHECKED_BYTES - 8);
                medium.durable[block][place] = u8::try_from(numbers.below(256)).unwrap();
                repair_checksum(&mut medium, block);
            }
        }
        let _ = never_gives_wrong_data(medium, &known);
    }
}

#[test]
fn a_damaged_app_does_not_affect_the_others() {
    let (good, _, expected) = filled_store();
    let mut isolated = 0;
    for block in 32..BLOCKS {
        let mut medium = good.clone();
        medium.durable[block] = [0; BLOCK_BYTES];
        let disk = SharedDisk::holding(medium);
        let Ok(mut store) = open(&disk, 1, PASSCODE) else {
            continue;
        };
        let damaged: Vec<u32> = [0, 1, 2]
            .into_iter()
            .filter(|app| count_damaged(&mut store, *app, &[&expected]) > 0)
            .collect();
        assert!(damaged.len() <= 1);
        if let [app] = damaged[..] {
            store.remove_app(app).unwrap();
            store.write(app, b"new", b"start").unwrap();
            assert_eq!(read(&mut store, app, b"new").unwrap(), b"start");
            isolated += 1;
        }
    }
    assert!(isolated > 100);
}

#[test]
fn a_shrunken_disk_and_a_foreign_disk_are_refused() {
    let (mut small, _, _) = filled_store();
    small.durable.truncate(BLOCKS - 1);
    assert_eq!(
        open(&SharedDisk::holding(small), 1, PASSCODE).err(),
        Some(StoreError::Damaged)
    );
    assert_eq!(
        open(&SharedDisk::new(BLOCKS), 1, PASSCODE).err(),
        Some(StoreError::NoStore)
    );
}
