mod orders;

use choscormobile_lock::Lock;
use orders::{Cell, Shared, in_every_order};

const NEXT: usize = 0;
const SERVING: usize = 1;
const FIRST_PARKED: usize = 2;
const KERNEL: Shared = Shared(5);
const TABLES: Shared = Shared(6);
const IDLE: u32 = 0;
const RUNNING: u32 = 1;
const STOPPED: u32 = 2;
const ROUNDS: usize = 3;
const PLACES: usize = 7;
const CORES: usize = 3;

const fn lock() -> Lock<Cell, CORES> {
    Lock::from_words(
        Cell(NEXT),
        Cell(SERVING),
        [
            Cell(FIRST_PARKED),
            Cell(FIRST_PARKED + 1),
            Cell(FIRST_PARKED + 2),
        ],
    )
}

const fn starting_at(ticket: u32) -> [u32; PLACES] {
    let mut starts = [0; PLACES];
    starts[NEXT] = ticket;
    starts[SERVING] = ticket;
    starts
}

fn use_kernel(core: usize, times: usize) {
    for _ in 0..times {
        let turn = lock().enter(core, || ());
        KERNEL.touch();
        lock().leave(&turn);
    }
}

#[test]
fn one_core_at_a_time_uses_the_kernel_and_sees_what_the_last_one_did() {
    let once = |core| move || use_kernel(core, 1);
    let twice = || use_kernel(0, 2);
    let states = in_every_order(&starting_at(u32::MAX), &[&twice, &once(1), &once(2)]);
    assert!(states.expect("the lock works") > 1000);
    let states = in_every_order(
        &starting_at(u32::MAX - 2),
        &[&|| use_kernel(0, 3), &|| use_kernel(1, 3)],
    );
    assert!(states.expect("the lock works") > 1000);
}

#[test]
fn a_process_loses_its_tables_only_after_its_core_has_left_them() {
    let runs_a_process = || {
        for round in 1..=ROUNDS {
            TABLES.touch();
            let turn = lock().enter(0, || TABLES.touch());
            let is_stopped = KERNEL.swap(IDLE) == STOPPED;
            if !is_stopped {
                TABLES.touch();
                KERNEL.swap(if round == ROUNDS { IDLE } else { RUNNING });
            }
            lock().leave(&turn);
            if is_stopped {
                return;
            }
        }
    };
    let stops_it = || {
        lock().leave(&lock().enter(1, || ()));
        let turn = lock().enter(1, || ());
        if KERNEL.swap(RUNNING) == RUNNING {
            lock().wait_until_parked(0);
        }
        TABLES.touch();
        KERNEL.swap(STOPPED);
        lock().leave(&turn);
    };
    let mut starts = starting_at(0);
    starts[KERNEL.0] = RUNNING;
    let states = in_every_order(&starts, &[&runs_a_process, &stops_it]);
    assert!(states.expect("the lock works") > 100);
}
