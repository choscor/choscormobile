use crate::service::{MANAGER, NOTES, Phone};
use crate::simulated::{Numbers, SharedDisk, create, pattern};
use choscormobile_store::deposits::MOST_DEPOSITS;
use choscormobile_store::disk::BLOCK_BYTES;
use choscormobile_store_api::{Answer, Client, MOST_DEPOSITED_BYTES, Operation};

const MESSAGES: Client = Client {
    app: 9,
    window: 3,
    manages: false,
    deposits: true,
};

fn lock(phone: &mut Phone) {
    phone.number(MANAGER, Operation::Lock, 0).unwrap();
}

fn unlock(phone: &mut Phone) {
    phone
        .send(MANAGER, Operation::Unlock, b"1234", [0; 2])
        .unwrap();
}

fn deposit(phone: &mut Phone, contents: &[u8]) -> Result<(), Answer> {
    phone
        .send(MESSAGES, Operation::Deposit, contents, [0; 2])
        .map(|_| ())
}

fn clear(phone: &mut Phone) -> Result<(), Answer> {
    phone
        .number(MESSAGES, Operation::ClearDeposits, 0)
        .map(|_| ())
}

fn deposits(phone: &mut Phone) -> Vec<Vec<u8>> {
    let mut all = Vec::new();
    loop {
        match phone.number(MESSAGES, Operation::ReadDeposit, all.len() as u64) {
            Ok([length, _]) => {
                let length = usize::try_from(length).unwrap();
                all.push(phone.window.0[..length].to_vec());
            }
            Err(problem) => {
                assert_eq!(problem, Answer::NotFound);
                return all;
            }
        }
    }
}

fn text(number: usize) -> Vec<u8> {
    pattern(number as u64, 1 + number * 37 % MOST_DEPOSITED_BYTES)
}

fn with_deposits(count: usize) -> Phone {
    let mut phone = Phone::with_store();
    lock(&mut phone);
    for number in 0..count {
        deposit(&mut phone, &text(number)).unwrap();
    }
    phone
}

#[test]
fn a_locked_store_takes_deposits_and_shows_them_only_when_open() {
    let mut phone = with_deposits(3);
    for operation in [Operation::ReadDeposit, Operation::ClearDeposits] {
        assert_eq!(phone.number(MESSAGES, operation, 0), Err(Answer::Locked));
    }
    assert_eq!(
        phone.send(MANAGER, Operation::Unlock, b"4321", [0; 2]),
        Err(Answer::WrongPasscode)
    );
    deposit(&mut phone, &text(3)).unwrap();
    unlock(&mut phone);
    assert_eq!(deposit(&mut phone, b"open"), Err(Answer::BadRequest));
    assert_eq!(deposits(&mut phone), [0, 1, 2, 3].map(text));
    lock(&mut phone);
    deposit(&mut phone, &text(4)).unwrap();
    unlock(&mut phone);
    assert_eq!(deposits(&mut phone), [0, 1, 2, 3, 4].map(text));
    clear(&mut phone).unwrap();
    assert_eq!(deposits(&mut phone), [[0; 0]; 0]);
    lock(&mut phone);
    deposit(&mut phone, b"after").unwrap();
    unlock(&mut phone);
    assert_eq!(deposits(&mut phone), [b"after"]);
}

#[test]
fn a_restarted_phone_keeps_deposits_but_takes_none_before_the_passcode() {
    let phone = with_deposits(2);
    let mut phone = Phone::start(phone.disk);
    assert_eq!(deposit(&mut phone, b"early"), Err(Answer::DiskFailed));
    unlock(&mut phone);
    assert_eq!(deposits(&mut phone), [0, 1].map(text));
    lock(&mut phone);
    deposit(&mut phone, &text(2)).unwrap();
    unlock(&mut phone);
    assert_eq!(deposits(&mut phone), [0, 1, 2].map(text));
}

#[test]
fn only_the_right_to_deposit_reaches_deposits() {
    let mut phone = with_deposits(1);
    for operation in [
        Operation::Deposit,
        Operation::ReadDeposit,
        Operation::ClearDeposits,
    ] {
        for client in [MANAGER, NOTES] {
            assert_eq!(phone.number(client, operation, 0), Err(Answer::NotAllowed));
        }
    }
    unlock(&mut phone);
    let mut grant = |third| {
        let request = [Operation::Grant as u64, 9, 3, third];
        let reply = phone.service.handle(MANAGER, request, &mut phone.window);
        reply.grant.unwrap()
    };
    assert!(!grant(0).deposits);
    assert_eq!(grant(1), MESSAGES);
    assert_eq!(Client::from_badge(MESSAGES.to_badge()), MESSAGES);
}

#[test]
fn a_flood_stops_at_the_limit_and_leaves_the_files_alone() {
    let mut phone = Phone::with_store();
    phone.save(NOTES, b"note", b"mine").unwrap();
    lock(&mut phone);
    for _ in 0..MOST_DEPOSITS {
        deposit(&mut phone, b"flood").unwrap();
    }
    assert_eq!(deposit(&mut phone, b"more"), Err(Answer::DiskFull));
    let too_long = [0; MOST_DEPOSITED_BYTES + 1];
    assert_eq!(deposit(&mut phone, &too_long), Err(Answer::BadRequest));
    unlock(&mut phone);
    assert_eq!(deposits(&mut phone).len(), MOST_DEPOSITS as usize);
    assert_eq!(phone.load(NOTES, b"note").unwrap(), b"mine");
}

#[test]
fn nothing_readable_reaches_the_disk() {
    let secret = b"OTP 123456 for your bank";
    let mut phone = with_deposits(0);
    deposit(&mut phone, secret).unwrap();
    let disk = phone.disk.snapshot();
    let is_secret = |part: &[u8]| part == secret;
    assert!(
        disk.durable
            .iter()
            .all(|block| !block.windows(secret.len()).any(is_secret))
    );
}

#[test]
fn a_store_that_fills_the_whole_disk_still_opens() {
    let disk = SharedDisk::new(1500);
    let mut store = create(&disk, 1).unwrap();
    store.write(7, b"note", b"old").unwrap();
    let mut phone = Phone::start(disk);
    phone
        .send(
            MANAGER,
            Operation::Unlock,
            crate::simulated::PASSCODE,
            [0; 2],
        )
        .unwrap();
    assert_eq!(phone.load(NOTES, b"note").unwrap(), b"old");
    lock(&mut phone);
    assert!(deposit(&mut phone, b"a").is_err());
}

fn cut_everywhere(mut work: impl FnMut(&mut Phone) -> bool, check: impl Fn(&mut Phone, bool)) {
    for operations in 0.. {
        let mut is_finished = false;
        for seed in 0..10 {
            let mut phone = with_deposits(2);
            unlock(&mut phone);
            let now = phone.disk.0.borrow().operations;
            phone.disk.0.borrow_mut().fails_from = now + operations;
            let was_done = work(&mut phone);
            is_finished = phone.disk.0.borrow().operations <= now + operations;
            let mut medium = phone.disk.snapshot();
            medium.lose_power(|write, sector| match seed {
                0 => false,
                1 => true,
                _ => Numbers(seed << 32 | (write * 8 + sector) as u64).next() & 1 == 1,
            });
            let mut phone = Phone::start(SharedDisk::holding(medium));
            unlock(&mut phone);
            check(&mut phone, was_done);
            lock(&mut phone);
            deposit(&mut phone, b"later").unwrap();
            unlock(&mut phone);
            assert_eq!(deposits(&mut phone).last().unwrap(), b"later");
        }
        if is_finished {
            assert!(operations > 1, "no power cut was tried");
            return;
        }
    }
}

#[test]
fn a_power_cut_loses_no_finished_deposit() {
    cut_everywhere(
        |phone| {
            lock(phone);
            deposit(phone, &text(2)).is_ok()
        },
        |phone, was_done| {
            let found = deposits(phone);
            assert_eq!(found[..2], [0, 1].map(text));
            assert!(found.len() == 3 || (!was_done && found.len() == 2));
            assert!(found.get(2).is_none_or(|third| *third == text(2)));
        },
    );
}

#[test]
fn a_power_cut_while_clearing_leaves_all_or_none() {
    cut_everywhere(
        |phone| clear(phone).is_ok(),
        |phone, was_done| {
            let count = deposits(phone).len();
            assert!(count == 0 || (!was_done && count == 2), "{count} are left");
        },
    );
}

#[test]
fn a_failed_clearing_takes_no_deposit_that_it_could_lose() {
    for operations in 0..12 {
        let mut phone = with_deposits(2);
        unlock(&mut phone);
        let now = phone.disk.0.borrow().operations;
        phone.disk.0.borrow_mut().fails_from = now + operations;
        let was_cleared = clear(&mut phone).is_ok();
        phone.disk.0.borrow_mut().fails_from = usize::MAX;
        lock(&mut phone);
        let was_taken = deposit(&mut phone, &text(2)).is_ok();
        assert_eq!(was_taken, was_cleared);
        unlock(&mut phone);
        assert_eq!(deposits(&mut phone).contains(&text(2)), was_taken);
    }
}

#[test]
fn a_damaged_deposit_gives_no_wrong_text() {
    let phone = with_deposits(3);
    let mut medium = phone.disk.snapshot();
    let first = medium.durable.len() - MOST_DEPOSITS as usize;
    medium.durable[first + 1][BLOCK_BYTES / 2] ^= 1;
    let mut phone = Phone::start(SharedDisk::holding(medium));
    unlock(&mut phone);
    assert_eq!(deposits(&mut phone), [text(0)]);
}
