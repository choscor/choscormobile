use crate::simulated::{PASSCODE, SharedDisk, create, open};
use choscormobile_store::error::StoreError;
use choscormobile_store::store::{erase, wrong_tries};
use std::collections::BTreeSet;

const WRONG: &[u8] = b"wrong";
const PLACES: std::ops::Range<usize> = 32..34;

fn count(disk: &SharedDisk) -> u64 {
    wrong_tries(&mut disk.clone()).unwrap()
}

fn disk_after(wrong: u64) -> SharedDisk {
    let disk = SharedDisk::new(200);
    drop(create(&disk, 1).unwrap());
    for tried in 1..=wrong {
        assert_eq!(open(&disk, 2, WRONG).err(), Some(StoreError::WrongPasscode));
        assert_eq!(count(&disk), tried);
    }
    disk
}

#[test]
fn wrong_tries_add_up_across_restarts_until_the_right_one() {
    let disk = disk_after(5);
    let disk = SharedDisk::holding(disk.snapshot());
    assert_eq!(count(&disk), 5);
    let mut store = open(&disk, 2, PASSCODE).unwrap();
    assert_eq!(count(&disk), 0);
    store.write(1, b"note", b"hello").unwrap();
    assert_eq!(count(&disk), 0);
    assert!(open(&disk, 2, WRONG).is_err());
    assert_eq!(count(&disk), 1);
}

#[test]
fn a_new_store_starts_without_wrong_tries() {
    let disk = disk_after(4);
    erase(&mut disk.clone()).unwrap();
    assert_eq!(wrong_tries(&mut disk.clone()), Err(StoreError::NoStore));
    drop(create(&disk, 3).unwrap());
    assert_eq!(count(&disk), 0);
}

#[test]
fn a_try_is_counted_before_its_answer_is_known_wherever_power_is_cut() {
    for (passcode, before) in [(WRONG, 3), (PASSCODE, 3), (WRONG, 4), (PASSCODE, 4)] {
        let start = disk_after(before).snapshot();
        let whole = SharedDisk::holding(start.clone());
        let opens = open(&whole, 2, passcode).is_ok();
        let length = whole.snapshot().operations - start.operations;
        let mut seen = BTreeSet::new();
        for cut in 0..length {
            for torn in 0..16 {
                let disk = SharedDisk::holding(start.clone());
                disk.0.borrow_mut().fails_from = start.operations + cut;
                let answer = open(&disk, 2, passcode).err();
                assert_eq!(answer, Some(StoreError::Disk));
                disk.0
                    .borrow_mut()
                    .lose_power(|_, sector| torn == 15 || sector < torn % 8);
                let found = count(&disk);
                let is_cleared = opens && found == 0 && cut >= 2;
                assert!(
                    found == before + 1 || is_cleared || (found == before && cut < 2),
                    "{found} tries after a cut at {cut}"
                );
                seen.insert(found);
                open(&disk, 2, PASSCODE).unwrap();
            }
        }
        assert!(seen.contains(&before) && seen.contains(&(before + 1)));
    }
}

#[test]
fn no_passcode_is_tried_when_the_count_cannot_be_saved() {
    let disk = disk_after(1);
    for passcode in [WRONG, PASSCODE] {
        for failing in 0..2 {
            let now = disk.0.borrow().operations;
            disk.0.borrow_mut().fails_from = now + failing;
            disk.0.borrow_mut().fails_until = now + failing + 1;
            assert_eq!(open(&disk, 2, passcode).err(), Some(StoreError::Disk));
        }
    }
}

#[test]
fn a_damaged_count_never_keeps_the_owner_out() {
    let good = disk_after(7).snapshot();
    for place in 0..56 {
        for block in PLACES {
            let mut medium = good.clone();
            medium.durable[block][place] ^= 0x10;
            let disk = SharedDisk::holding(medium);
            assert!([6, 7].contains(&count(&disk)));
            open(&disk, 2, PASSCODE).unwrap();
            assert_eq!(count(&disk), 0);
        }
    }
    let mut medium = good;
    for block in PLACES {
        medium.durable[block].fill(0xFF);
    }
    let disk = SharedDisk::holding(medium);
    assert_eq!(count(&disk), 0);
    open(&disk, 2, PASSCODE).unwrap();
}
