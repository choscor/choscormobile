#![no_std]
#![no_main]

use choscormobile_user::clock::{ticks, ticks_to_ns};
use choscormobile_user::kernel::{Slot, power_off, stop};
use choscormobile_user::layout::STORE_WINDOW;
use choscormobile_user::store::{Answer, StoreService, WINDOW_BYTES};
use choscormobile_user::text::Console;
use core::fmt::{Display, Write as _};

const CONSOLE: Slot = Slot(0);
const POWER: Slot = Slot(1);
const STORE: Slot = Slot(2);
const DISK_SUPERVISION: Slot = Slot(3);
const OTHER_WINDOW: usize = STORE_WINDOW + WINDOW_BYTES;
const NOTES: u32 = 7;
const THIEF: u32 = 8;
const PASSCODE: &[u8] = b"lake at nine";
const LETTER: &[u8] = b"written before the power went off";
const PART_BYTES: usize = 4096;
const COUNT_BYTES: usize = 6000;
const SAVES: u64 = 300;
const SAMPLES: usize = 50;

static LARGE: &[u8] = include_bytes!("../../../ui/fonts/BeVietnamPro-Regular.ttf");

choscormobile_user::program!(main);

struct Checks {
    console: Console,
    all_passed: bool,
}

impl Checks {
    fn record(&mut self, name: impl Display, passed: bool) {
        let verdict = if passed { "ok    " } else { "FAILED" };
        let _ = writeln!(self.console, "  {verdict} {name}");
        self.all_passed &= passed;
    }
}

fn main(_: u64) {
    let mut checks = Checks {
        console: Console(CONSOLE),
        all_passed: true,
    };
    let mut store = StoreService::new(STORE, STORE_WINDOW);
    match store.state() {
        Err(Answer::NoStore) => first_start(&mut checks, &mut store),
        Err(Answer::Locked) => later_start(&mut checks, &mut store),
        other => checks.record(format_args!("the store starts: {other:?}"), false),
    }
    if checks.all_passed {
        keep_saving(&mut checks, &mut store);
    }
    power_off(POWER, checks.all_passed);
}

fn holds(store: &mut StoreService, name: &[u8], expected: &[u8]) -> bool {
    let mut offset = 0;
    let mut part = [0; PART_BYTES];
    while offset < expected.len() {
        let Ok((length, copied)) = store.read(name, offset as u64, &mut part) else {
            return false;
        };
        if copied == 0
            || length != expected.len() as u64
            || expected.get(offset..offset + copied) != Some(&part[..copied])
        {
            return false;
        }
        offset += copied;
    }
    true
}

fn first_start(checks: &mut Checks, store: &mut StoreService) {
    checks.record(
        "nothing can be saved before the store exists",
        store.save(b"letter", LETTER) == Err(Answer::Locked),
    );
    checks.record("a store can be made", store.create(PASSCODE) == Ok(()));
    checks.record(
        "a small and a large file can be saved",
        store.save(b"letter", LETTER) == Ok(()) && store.save(b"large", LARGE) == Ok(()),
    );
    check_other_apps(checks, store);
    check_deposits(checks, store);
    check_driver_stop(checks, store);
}

fn check_other_apps(checks: &mut Checks, store: &mut StoreService) {
    let rights = (store.grant(NOTES, 1), store.grant(THIEF, 1));
    checks.record(
        "the store hands out a right for each app",
        rights.0.is_ok() && rights.1.is_ok(),
    );
    let (Ok(notes), Ok(thief)) = rights else {
        return;
    };
    let mut notes = StoreService::new(notes, OTHER_WINDOW);
    let mut thief = StoreService::new(thief, OTHER_WINDOW);
    let mut name = [0; 64];
    checks.record(
        "an app finds its own file",
        notes.save(b"note", b"private") == Ok(()) && holds(&mut notes, b"note", b"private"),
    );
    checks.record(
        "another app can't read, list or remove it",
        thief.read(b"note", 0, &mut name) == Err(Answer::NotFound)
            && thief.list(0, &mut name) == Err(Answer::NotFound)
            && thief.remove(b"note") == Err(Answer::NotFound),
    );
    checks.record(
        "an app can't manage the store",
        thief.erase() == Err(Answer::NotAllowed)
            && thief.unlock(PASSCODE) == Err(Answer::NotAllowed)
            && thief.wrong_tries() == Err(Answer::NotAllowed)
            && thief.open_word(0) == Err(Answer::NotAllowed)
            && thief.space() == Err(Answer::NotAllowed)
            && thief.used(1) == Err(Answer::NotAllowed)
            && thief.keep_open_word(0, 1) == Err(Answer::NotAllowed)
            && thief.remove_app(NOTES) == Err(Answer::NotAllowed)
            && thief.grant(NOTES, 1).err() == Some(Answer::NotAllowed),
    );
}

fn check_deposits(checks: &mut Checks, store: &mut StoreService) {
    let rights = (store.grant_with_deposits(NOTES, 1), store.grant(THIEF, 1));
    let (Ok(notes), Ok(thief)) = rights else {
        checks.record("the store hands out a right to deposit", false);
        return;
    };
    let mut notes = StoreService::new(notes, OTHER_WINDOW);
    let mut thief = StoreService::new(thief, OTHER_WINDOW);
    let mut found = [0; 64];
    let was_locked = store.lock() == Ok(());
    checks.record(
        "a locked store takes a deposit and doesn't give it back",
        was_locked
            && notes.deposit(LETTER) == Ok(())
            && notes.read_deposit(0, &mut found) == Err(Answer::Locked),
    );
    checks.record(
        "an app without the right can't deposit",
        thief.deposit(LETTER) == Err(Answer::NotAllowed),
    );
    checks.record(
        "the deposit can be read once the store opens",
        store.unlock(PASSCODE) == Ok(())
            && notes.read_deposit(0, &mut found) == Ok(LETTER.len())
            && found.starts_with(LETTER)
            && notes.clear_deposits() == Ok(())
            && notes.read_deposit(0, &mut found) == Err(Answer::NotFound),
    );
}

fn check_driver_stop(checks: &mut Checks, store: &mut StoreService) {
    stop(DISK_SUPERVISION);
    let refused = store.save(b"letter", b"lost") == Err(Answer::DiskFailed);
    checks.record(
        "a stopped disk driver fails the save and locks the store",
        refused && store.state() == Err(Answer::Locked),
    );
    checks.record(
        "the store opens again with a new driver and the old contents",
        store.unlock(PASSCODE) == Ok(()) && holds(store, b"letter", LETTER),
    );
}

fn later_start(checks: &mut Checks, store: &mut StoreService) {
    checks.record(
        "a locked store gives nothing",
        store.read(b"letter", 0, &mut [0; 1]) == Err(Answer::Locked),
    );
    checks.record(
        "a wrong passcode is refused",
        store.unlock(b"lake at ten") == Err(Answer::WrongPasscode),
    );
    checks.record(
        "the wrong try was counted on the disk",
        store.wrong_tries() == Ok(1),
    );
    let start = ticks();
    let opened = store.unlock(PASSCODE);
    let taken = ticks_to_ns(ticks() - start);
    checks.record("the passcode opens the store", opened == Ok(()));
    checks.record(
        "the right passcode clears the count",
        store.wrong_tries() == Ok(0),
    );
    let _ = writeln!(
        checks.console,
        "METRIC store_unlock_ns median={taken} samples=1"
    );
    checks.record(
        "files are still there after a restart",
        holds(store, b"letter", LETTER) && holds(store, b"large", LARGE),
    );
}

fn counted(number: u64) -> [u8; COUNT_BYTES] {
    let mut contents = [0; COUNT_BYTES];
    for chunk in contents.chunks_mut(8) {
        chunk.copy_from_slice(&number.to_le_bytes()[..chunk.len()]);
    }
    contents
}

fn keep_saving(checks: &mut Checks, store: &mut StoreService) {
    let mut word = [0; 8];
    let found = match store.read(b"count", 0, &mut word) {
        Ok(_) => u64::from_le_bytes(word),
        Err(Answer::NotFound) => 0,
        Err(_) => u64::MAX,
    };
    let is_whole = found == 0 || (found < u64::MAX && holds(store, b"count", &counted(found)));
    checks.record("the last save is whole", is_whole);
    let _ = writeln!(checks.console, "found save {found}");
    let mut times = [0; SAMPLES];
    let mut saved = is_whole;
    for number in 1..=SAVES {
        if !saved {
            break;
        }
        let start = ticks();
        saved = store.save(b"count", &counted(found + number)) == Ok(());
        times[usize::try_from(number).unwrap_or(0) % SAMPLES] = ticks_to_ns(ticks() - start);
        if saved {
            let _ = writeln!(checks.console, "finished save {}", found + number);
        }
    }
    checks.record("every save succeeds", saved);
    times.sort_unstable();
    let _ = writeln!(
        checks.console,
        "METRIC store_save_ns median={} max={} samples={SAMPLES}",
        times[SAMPLES / 2],
        times[SAMPLES - 1],
    );
}
