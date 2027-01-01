use crate::simulated::{
    Contents, LIMITS, Numbers, PASSCODE, QUICK, SharedDisk, contents, create, open, pattern, read,
};
use choscormobile_store::error::StoreError;
use choscormobile_store::listing::{MOST_APPS, MOST_FILES, MOST_NAME_BYTES};
use choscormobile_store::seal::{Effort, checksum};
use choscormobile_store::store::{LEAST_BLOCKS, Limits, Store};
use choscormobile_store::tries::FIRST_FREE_BLOCK;

#[test]
fn files_come_back_after_a_restart_and_belong_to_one_app() {
    let disk = SharedDisk::new(3000);
    let mut store = create(&disk, 1).unwrap();
    for (number, length) in [0, 1, 4095, 4096, 4097, 835_584, 835_585, 3_000_000]
        .into_iter()
        .enumerate()
    {
        let name = format!("file {number}");
        store
            .write(1, name.as_bytes(), &pattern(length as u64, length))
            .unwrap();
    }
    store.write(2, b"file 0", b"of another app").unwrap();
    let before = contents(&mut store).unwrap();
    drop(store);
    let mut store = open(&disk, 2, PASSCODE).unwrap();
    assert_eq!(contents(&mut store).unwrap(), before);
    assert_eq!(read(&mut store, 1, b"file 0").unwrap(), b"");
    assert_eq!(read(&mut store, 2, b"file 0").unwrap(), b"of another app");
    assert_eq!(read(&mut store, 2, b"file 1"), Err(StoreError::NotFound));
    assert_eq!(read(&mut store, 3, b"file 0"), Err(StoreError::NotFound));
    let mut part = [0; 5000];
    assert_eq!(store.read(1, b"file 6", 834_000, &mut part), Ok(1585));
    assert_eq!(part[..1585], pattern(835_585, 835_585)[834_000..]);
    assert_eq!(store.read(1, b"file 6", u64::MAX, &mut part), Ok(0));
}

#[test]
fn only_the_right_passcode_opens_the_store() {
    let disk = SharedDisk::new(200);
    let mut store = create(&disk, 1).unwrap();
    store.write(1, b"note", b"hello").unwrap();
    for wrong in [&b""[..], b"correct horsf", b"correct horse "] {
        assert_eq!(open(&disk, 2, wrong).err(), Some(StoreError::WrongPasscode));
    }
    store.change_passcode(b"new", QUICK).unwrap();
    assert_eq!(
        open(&disk, 2, PASSCODE).err(),
        Some(StoreError::WrongPasscode)
    );
    let mut store = open(&disk, 2, b"new").unwrap();
    assert_eq!(read(&mut store, 1, b"note").unwrap(), b"hello");
}

#[test]
fn nothing_readable_reaches_the_disk() {
    let disk = SharedDisk::new(200);
    let mut store = create(&disk, 1).unwrap();
    let secret = b"meet me at the lake at nine";
    for _ in 0..3 {
        store.write(1, b"a private name", secret).unwrap();
    }
    let medium = disk.snapshot();
    for needle in [&secret[..], b"a private name", PASSCODE] {
        assert!(
            medium
                .durable
                .iter()
                .all(|block| !block.windows(needle.len()).any(|window| window == needle))
        );
    }
    let used: Vec<_> = medium.durable[FIRST_FREE_BLOCK as usize..]
        .iter()
        .filter(|block| **block != [0xA5; 4096])
        .collect();
    for (number, block) in used.iter().enumerate() {
        assert!(used[..number].iter().all(|other| other != block));
    }
}

#[test]
fn random_steps_match_a_simple_map_and_lose_no_space() {
    for seed in 0..20 {
        let disk = SharedDisk::new(1500);
        let mut store = create(&disk, seed).unwrap();
        let empty = store.free_blocks();
        let mut numbers = Numbers(seed);
        let mut known = Contents::new();
        for round in 0..150 {
            let app = u32::try_from(numbers.below(4)).unwrap();
            let name = vec![b'a' + u8::try_from(numbers.below(6)).unwrap(); 1 + numbers.below(3)];
            match numbers.below(10) {
                0..=5 => {
                    let file = pattern(round, numbers.below(30_000));
                    store.write(app, &name, &file).unwrap();
                    known.insert((app, name), file);
                }
                6 | 7 => {
                    let expected = known.remove(&(app, name.clone()));
                    let result = store.remove(app, &name);
                    assert_eq!(result.is_ok(), expected.is_some());
                }
                8 => {
                    let mut file = store.start_file(app).unwrap();
                    store.append(&mut file, &pattern(round, 9000)).unwrap();
                    store.cancel_file(file);
                }
                _ => {
                    let free = store.free_blocks();
                    store = open(&disk, seed << 32 | round, PASSCODE).unwrap();
                    assert_eq!(store.free_blocks(), free);
                }
            }
        }
        assert_eq!(contents(&mut store).unwrap(), known);
        let apps: Vec<u32> = store.apps().collect();
        for app in apps {
            store.remove_app(app).unwrap();
        }
        assert_eq!(store.free_blocks(), empty);
    }
}

#[test]
fn a_full_disk_still_allows_removing() {
    let disk = SharedDisk::new(LEAST_BLOCKS as usize + 60);
    let mut store = create(&disk, 1).unwrap();
    let long_name = |number: usize| format!("{number:0MOST_NAME_BYTES$}").into_bytes();
    let refusal = (0..MOST_FILES * 2)
        .find_map(|number| {
            let app = u32::try_from(number % 2).unwrap();
            let length = usize::from(number >= 1000);
            store
                .write(app, &long_name(number), &pattern(number as u64, length))
                .err()
        })
        .unwrap();
    assert_eq!(refusal, StoreError::DiskFull);
    let before = contents(&mut store).unwrap();
    let mut store = open(&disk, 2, PASSCODE).unwrap();
    assert_eq!(contents(&mut store).unwrap(), before);
    for (app, name) in before.into_keys() {
        store.remove(app, &name).unwrap();
    }
    assert!(contents(&mut store).unwrap().is_empty());
}

#[test]
fn limits_hold_for_each_app() {
    let disk = SharedDisk::new(3000);
    let limits = Limits { blocks_per_app: 10 };
    let mut store = Store::create(disk, Numbers(1), PASSCODE, QUICK, limits).unwrap();
    store.write(1, b"a", &pattern(1, 20_000)).unwrap();
    assert_eq!(
        store.write(1, b"b", &pattern(1, 30_000)),
        Err(StoreError::AppFull)
    );
    store.write(2, b"b", &pattern(1, 30_000)).unwrap();
    for bad in [&b""[..], &[b'x'; MOST_NAME_BYTES + 1]] {
        assert_eq!(store.write(1, bad, b""), Err(StoreError::BadName));
    }
    for number in 1..MOST_FILES {
        store.write(1, format!("{number}").as_bytes(), b"").unwrap();
    }
    assert_eq!(store.write(1, b"more", b""), Err(StoreError::AppFull));
    let free = store.free_blocks();
    for app in 3..=u32::try_from(MOST_APPS).unwrap() {
        store.write(app, b"a", b"").unwrap();
    }
    assert_eq!(store.write(1000, b"a", b""), Err(StoreError::DiskFull));
    assert!(store.free_blocks() < free);
}

#[test]
fn a_file_for_a_removed_app_is_not_saved() {
    let disk = SharedDisk::new(200);
    let mut store = create(&disk, 1).unwrap();
    store.write(1, b"a", b"1").unwrap();
    let file = store.start_file(1).unwrap();
    store.remove_app(1).unwrap();
    store.write(1, b"b", b"2").unwrap();
    assert_eq!(store.finish_file(file, b"c"), Err(StoreError::NotFound));
}

#[test]
fn rewriting_one_small_file_wears_the_whole_disk_evenly() {
    let disk = SharedDisk::new(512);
    let mut store = create(&disk, 1).unwrap();
    let before = disk.snapshot().writes_of;
    let saves = 5000;
    for number in 0..saves {
        store.write(1, b"note", &pattern(number, 100)).unwrap();
    }
    let writes: Vec<u32> = disk
        .snapshot()
        .writes_of
        .iter()
        .zip(before)
        .map(|(after, before)| after - before)
        .collect();
    assert_eq!(
        writes.iter().sum::<u32>(),
        4 * u32::try_from(saves).unwrap()
    );
    for area in [&writes[..32], &writes[FIRST_FREE_BLOCK as usize..]] {
        let (least, most) = (area.iter().min().unwrap(), area.iter().max().unwrap());
        assert!(most - least <= 2, "{least} to {most}");
    }
}

#[test]
fn extreme_effort_is_refused_before_any_work() {
    for (memory_kib, passes) in [(0, 1), (8, 0), (u32::MAX, 1), (8, u32::MAX)] {
        assert!(!Effort { memory_kib, passes }.is_allowed());
    }
    assert!(Effort::RECOMMENDED.is_allowed());
}

#[test]
fn a_recommended_passcode_lock_opens() {
    let disk = SharedDisk::new(200);
    let store = Store::create(
        disk.clone(),
        Numbers(1),
        PASSCODE,
        Effort::RECOMMENDED,
        LIMITS,
    )
    .unwrap();
    drop(store);
    assert!(open(&disk, 1, PASSCODE).is_ok());
}

#[test]
fn the_format_stays_the_same() {
    let disk = SharedDisk::new(200);
    let mut store = create(&disk, 1).unwrap();
    store.write(1, b"note", &pattern(1, 10_000)).unwrap();
    let image: Vec<u8> = disk.snapshot().durable.concat();
    let sum = checksum(&image)[..8].to_vec();
    assert_eq!(sum, [179, 29, 201, 138, 56, 230, 248, 30]);
}
