use crate::simulated::{
    Contents, Medium, Numbers, PASSCODE, QUICK, SharedDisk, TestStore, contents, create, open,
    pattern,
};
use choscormobile_store::error::StoreError;

const NEW_PASSCODE: &[u8] = b"battery staple";
const BLOCKS: usize = 2000;
const MOST_LISTED: usize = 6;

#[derive(Clone, Debug)]
enum Step {
    Write(u32, &'static [u8], usize),
    Remove(u32, &'static [u8]),
    RemoveApp(u32),
    ChangePasscode,
}

const STEPS: [Step; 11] = [
    Step::Write(1, b"note", 10),
    Step::Write(1, b"note", 5000),
    Step::Write(2, b"note", 1),
    Step::Write(1, b"picture", 850_000),
    Step::Remove(1, b"note"),
    Step::Write(2, b"empty", 0),
    Step::ChangePasscode,
    Step::Write(1, b"picture", 300),
    Step::RemoveApp(1),
    Step::Write(3, b"note", 9000),
    Step::Write(2, b"note", 4096),
];

fn apply(step: &Step, number: usize, all: &mut Contents) {
    match step {
        Step::Write(app, name, length) => {
            all.insert((*app, name.to_vec()), pattern(number as u64, *length));
        }
        Step::Remove(app, name) => {
            all.remove(&(*app, name.to_vec()));
        }
        Step::RemoveApp(gone) => all.retain(|(app, _), _| app != gone),
        Step::ChangePasscode => {}
    }
}

fn run(store: &mut TestStore, step: &Step, number: usize) -> Result<(), StoreError> {
    match step {
        Step::Write(app, name, length) => store.write(*app, name, &pattern(number as u64, *length)),
        Step::Remove(app, name) => store.remove(*app, name),
        Step::RemoveApp(app) => store.remove_app(*app),
        Step::ChangePasscode => store.change_passcode(NEW_PASSCODE, QUICK),
    }
}

fn survivors(waiting: usize) -> Vec<Box<dyn Fn(usize, usize) -> bool>> {
    let mut ways: Vec<Box<dyn Fn(usize, usize) -> bool>> = Vec::new();
    if waiting <= MOST_LISTED {
        for chosen in 0..1_usize << waiting {
            ways.push(Box::new(move |write, _| chosen >> write & 1 == 1));
        }
    } else {
        ways.push(Box::new(|_, _| false));
        ways.push(Box::new(|_, _| true));
        ways.push(Box::new(move |write, _| write + 1 == waiting));
        ways.push(Box::new(move |write, _| write + 1 != waiting));
    }
    for seed in 0..4 {
        ways.push(Box::new(move |write, sector| {
            Numbers(seed << 32 | (write * 8 + sector) as u64).next() & 1 == 1
        }));
    }
    ways
}

fn open_after_cut(disk: &SharedDisk, changing_passcode: bool, passcode: &[u8]) -> TestStore {
    let first = open(
        disk,
        77,
        if changing_passcode {
            NEW_PASSCODE
        } else {
            passcode
        },
    );
    match first {
        Err(StoreError::WrongPasscode) if changing_passcode => open(disk, 78, PASSCODE),
        other => other,
    }
    .unwrap_or_else(|problem| panic!("the store did not open after a cut: {problem}"))
}

fn check_after_cut(
    medium: Medium,
    step: &Step,
    before: &Contents,
    after: &Contents,
    was_done: bool,
    passcode: &[u8],
) {
    let disk = SharedDisk::holding(medium);
    let changing = matches!(step, Step::ChangePasscode);
    let mut store = open_after_cut(&disk, changing, passcode);
    let found = contents(&mut store).unwrap();
    assert!(
        found == *after || (!was_done && found == *before),
        "a cut during {step:?} left something else"
    );
    if changing {
        let opens = [PASSCODE, NEW_PASSCODE].map(|passcode| open(&disk, 1, passcode).is_ok());
        assert!(opens == [false, true] || (!was_done && opens == [true, false]));
    }
    let free = store.free_blocks();
    store.write(9, b"later", &pattern(99, 20_000)).unwrap();
    let mut expected = found;
    expected.insert((9, b"later".to_vec()), pattern(99, 20_000));
    assert_eq!(contents(&mut store).unwrap(), expected);
    store.remove_app(9).unwrap();
    assert!(store.free_blocks() >= free, "blocks were lost");
}

#[test]
fn a_cut_at_any_write_keeps_the_state_before_or_after_the_step() {
    let disk = SharedDisk::new(BLOCKS);
    let mut store = create(&disk, 5).unwrap();
    let mut before = Contents::new();
    let mut passcode = PASSCODE;
    let mut cuts = 0;
    let mut ways = 0;
    for (number, step) in STEPS.iter().enumerate() {
        let start = disk.snapshot();
        let mut after = before.clone();
        apply(step, number, &mut after);
        run(&mut store, step, number).unwrap();
        let length = disk.snapshot().operations - start.operations;
        let places: Vec<usize> = (0..=length)
            .filter(|cut| length < 40 || *cut < 3 || *cut + 12 > length || cut % 37 == 0)
            .collect();
        for cut in places {
            let mut medium = start.clone();
            medium.fails_from = medium.operations + cut;
            let trial = SharedDisk::holding(medium.clone());
            trial.0.borrow_mut().fails_from = usize::MAX;
            let mut replayed = open(&trial, 6, passcode).unwrap();
            let opened = trial.0.borrow().operations;
            trial.0.borrow_mut().fails_from = opened + cut;
            let was_done = run(&mut replayed, step, number).is_ok();
            assert_eq!(was_done, cut >= length);
            let stopped = trial.snapshot();
            for way in survivors(stopped.waiting.len()) {
                let mut lost = stopped.clone();
                lost.lose_power(way);
                check_after_cut(lost, step, &before, &after, was_done, passcode);
                ways += 1;
            }
            cuts += 1;
        }
        if matches!(step, Step::ChangePasscode) {
            passcode = NEW_PASSCODE;
        }
        before = after;
    }
    println!("{cuts} cuts, {ways} ways to lose writes");
}

#[test]
fn a_cut_while_creating_leaves_no_store_or_an_empty_one() {
    let whole = SharedDisk::new(BLOCKS);
    drop(create(&whole, 5).unwrap());
    let length = whole.snapshot().operations;
    let mut outcomes = [0; 2];
    for cut in 0..=length {
        let disk = SharedDisk::new(BLOCKS);
        disk.0.borrow_mut().fails_from = cut;
        assert_eq!(create(&disk, 5).is_ok(), cut == length);
        for way in survivors(disk.snapshot().waiting.len()) {
            let mut medium = disk.snapshot();
            medium.lose_power(way);
            match open(&SharedDisk::holding(medium), 6, PASSCODE) {
                Ok(mut store) => {
                    assert!(contents(&mut store).unwrap().is_empty());
                    outcomes[1] += 1;
                }
                Err(problem) => {
                    assert_eq!(problem, StoreError::NoStore);
                    assert!(cut < length);
                    outcomes[0] += 1;
                }
            }
        }
    }
    assert!(outcomes.iter().all(|seen| *seen > 0));
}

#[test]
fn a_cut_while_erasing_leaves_everything_or_no_store() {
    let whole = SharedDisk::new(BLOCKS);
    let mut store = create(&whole, 5).unwrap();
    for number in 0..40 {
        store.write(1, b"note", &pattern(number, 100)).unwrap();
    }
    let expected = contents(&mut store).unwrap();
    for cut in 0..=34 {
        let disk = SharedDisk::holding(whole.snapshot());
        let start = disk.0.borrow().operations;
        disk.0.borrow_mut().fails_from = start + cut;
        let done = choscormobile_store::store::erase(&mut disk.clone()).is_ok();
        assert_eq!(done, cut == 34);
        for way in survivors(disk.snapshot().waiting.len()) {
            let mut medium = disk.snapshot();
            medium.lose_power(way);
            match open(&SharedDisk::holding(medium), 6, PASSCODE) {
                Ok(mut store) => {
                    assert!(!done);
                    assert_eq!(contents(&mut store).unwrap(), expected);
                }
                Err(problem) => assert_eq!(problem, StoreError::NoStore),
            }
        }
    }
}

#[test]
fn many_cuts_restarts_and_disk_errors_in_a_row_never_mix_states() {
    let mut reached = [0_u32; 4];
    let mut refused = 0;
    for seed in 0..60 {
        let mut numbers = Numbers(seed);
        let disk = SharedDisk::new(150);
        let mut store = create(&disk, seed).unwrap();
        let mut known = Contents::new();
        if seed % 2 == 0 {
            let filler = pattern(seed, 58 * 4096);
            store.write(8, b"filler", &filler).unwrap();
            known.insert((8, b"filler".to_vec()), filler);
        }
        for round in 0..120_u64 {
            let app = u32::try_from(numbers.below(3)).unwrap();
            let name = vec![b'a' + u8::try_from(numbers.below(3)).unwrap()];
            let trouble = numbers.below(6);
            let now = disk.0.borrow().operations;
            if trouble < 2 {
                let mut medium = disk.0.borrow_mut();
                medium.fails_from = now + numbers.below(12);
                medium.fails_until = if trouble == 0 {
                    usize::MAX
                } else {
                    medium.fails_from + 1
                };
            }
            let mut after = known.clone();
            let result = if numbers.below(4) == 0 && known.contains_key(&(app, name.clone())) {
                after.remove(&(app, name.clone()));
                store.remove(app, &name)
            } else {
                let length = numbers.below(5) * 2500;
                let file = pattern(round, length);
                after.insert((app, name.clone()), file.clone());
                store.write(app, &name, &file)
            };
            let mut medium = disk.0.borrow_mut();
            medium.fails_from = usize::MAX;
            medium.fails_until = usize::MAX;
            drop(medium);
            match result {
                Ok(()) => {
                    known = after.clone();
                    reached[0] += 1;
                }
                Err(StoreError::Disk) => {
                    assert_eq!(store.write(app, &name, b"x"), Err(StoreError::MustReopen));
                }
                Err(StoreError::DiskFull) => {
                    assert_eq!(contents(&mut store).unwrap(), known);
                    refused += 1;
                }
                Err(problem) => panic!("unexpected: {problem}"),
            }
            let cuts_power = trouble == 0 || numbers.below(10) == 0;
            let restarts = trouble == 1 || numbers.below(10) == 0;
            if cuts_power {
                let way = numbers.next();
                disk.0.borrow_mut().lose_power(|write, sector| {
                    Numbers(way ^ (write * 8 + sector) as u64).next() & 1 == 1
                });
                reached[1] += 1;
            }
            if cuts_power || restarts || result.is_err() {
                store = open(&disk, seed << 32 | round, PASSCODE).unwrap();
                let found = contents(&mut store).unwrap();
                if found != known {
                    assert!(
                        result.is_err() && found == after,
                        "seed {seed} round {round}"
                    );
                    reached[2] += 1;
                }
                known = found;
                reached[3] += 1;
            }
        }
    }
    assert!(
        refused > 0 && reached.iter().all(|count| *count > 50),
        "{refused} {reached:?}"
    );
}
