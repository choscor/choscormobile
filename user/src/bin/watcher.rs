#![no_std]
#![no_main]

use choscormobile_kcore::system::Status;
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::dice::Dice;
use choscormobile_user::disk::Disk;
use choscormobile_user::kernel::{
    Slot, freeze, is_stopped, map_pages, power_off, random_words, receive_until, reply, restart,
    stop, thaw,
};
use choscormobile_user::layout::{PAGE_SIZE, SECRET_PAGE};
use choscormobile_user::screen::{HEIGHT, Screen, WIDTH};
use choscormobile_user::text::Console;
use choscormobile_user::touch::TouchService;
use core::fmt::Write as _;

const CONSOLE: Slot = Slot(0);
const POWER: Slot = Slot(1);
const OWN_REQUESTS: Slot = Slot(2);
const DISPLAY: Slot = Slot(3);
const TOUCH: Slot = Slot(4);
const DISK: Slot = Slot(5);
const FIRST_SUPERVISED: u64 = 6;
const WILD_PROCESSES: u64 = 6;
const ROUNDS: u64 = 5000;
const ROUNDS_BETWEEN_CHECKS: u64 = 50;
const ROUNDS_PER_SECOND: u64 = 1000;
const OWN_WORDS: usize = 4 * PAGE_SIZE / 8;

choscormobile_user::program!(main);

fn main(_: u64) {
    let mut console = Console(CONSOLE);
    let Some([seed, ..]) = random_words() else {
        let _ = writeln!(console, "  FAILED no randomness to start from");
        power_off(POWER, false);
        return;
    };
    let mut dice = Dice::new(seed);
    let started = ticks();
    fill_own_memory();
    let mut restarts = 0_u64;
    let mut stops = 0_u64;
    let mut served = Served::default();
    let mut latest = 0;
    let mut services_answer = true;
    for round in 0..ROUNDS {
        let deadline = ticks() + dice.below(2 * ticks_per_second() / ROUNDS_PER_SECOND);
        answer_until(deadline, &mut served);
        latest = latest.max(ticks() - deadline);
        let wild = Slot(FIRST_SUPERVISED + dice.below(WILD_PROCESSES));
        if is_stopped(wild) {
            restarts += u64::from(restart(wild, dice.word()) == Status::Completed);
        } else {
            match dice.below(16) {
                0..4 => stops += u64::from(stop(wild) == Status::Completed && is_stopped(wild)),
                4..7 => services_answer &= freeze(wild) == Status::Completed,
                _ => services_answer &= thaw(wild) == Status::Completed,
            }
        }
        if round % ROUNDS_BETWEEN_CHECKS == 0 {
            services_answer &= every_service_answers();
        }
    }
    let mut all_passed = true;
    let mut record = |name: &str, passed: bool| {
        let verdict = if passed { "ok    " } else { "FAILED" };
        let _ = writeln!(console, "  {verdict} {name}");
        all_passed &= passed;
    };
    record("every service still answers", services_answer);
    record(
        "no memory of another process changed",
        own_memory_is_intact(),
    );
    record("no request brought a right", served.with_rights == 0);
    record(
        "programs were stopped, restarted and answered many times",
        restarts > ROUNDS / 20 && stops > ROUNDS / 20 && served.requests > ROUNDS / 50,
    );
    let latest = latest * 1_000_000_000 / ticks_per_second();
    let _ = writeln!(
        console,
        "METRIC late_in_storm_ns max={latest} rounds={ROUNDS}"
    );
    let milliseconds = (ticks() - started) * 1000 / ticks_per_second();
    let _ = writeln!(
        console,
        "  storm: {restarts} restarts, {stops} stops, {} requests, {milliseconds} ms",
        served.requests
    );
    power_off(POWER, all_passed);
}

#[derive(Default)]
struct Served {
    requests: u64,
    with_rights: u64,
}

fn answer_until(deadline: u64, served: &mut Served) {
    while ticks() < deadline {
        let request = receive_until(OWN_REQUESTS, deadline);
        if request.status == Status::Completed {
            served.with_rights += u64::from(request.right().is_some());
            served.requests += u64::from(reply(request.message) == Status::Completed);
        }
    }
}

fn every_service_answers() -> bool {
    Screen(DISPLAY).size_and_scale() == (WIDTH as u64, HEIGHT as u64, 100)
        && Disk(DISK).blocks() > 0
        && !TouchService(TOUCH).is_present()
}

const fn own_word(word: usize) -> *mut u64 {
    (SECRET_PAGE as *mut u64).wrapping_add(word)
}

fn fill_own_memory() {
    map_pages(SECRET_PAGE, (OWN_WORDS * 8 / PAGE_SIZE) as u64);
    for word in 0..OWN_WORDS {
        unsafe { own_word(word).write_volatile(!(word as u64)) };
    }
}

fn own_memory_is_intact() -> bool {
    (0..OWN_WORDS).all(|word| unsafe { own_word(word).read_volatile() } == !(word as u64))
}
