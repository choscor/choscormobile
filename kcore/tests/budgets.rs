use choscormobile_kcore::budgets::{Budgets, LEAST_URGENT, Limits};
use choscormobile_kcore::capability::ProcessId;
use choscormobile_kcore::system::Urgency;

const APP: ProcessId = ProcessId(0);
const SHELL: ProcessId = ProcessId(1);
const DRIVER: ProcessId = ProcessId(2);
const MODEM: ProcessId = ProcessId(3);
const USUAL: [Urgency; 4] = [LEAST_URGENT, Urgency(1), Urgency(2), Urgency(2)];
const LIMITS: Limits = Limits {
    period: 100,
    alone: 50,
    together: 80,
};

fn in_a_new_period() -> Budgets<4> {
    let mut budgets = Budgets::new(USUAL);
    budgets.charge(APP, 10, 1000, LIMITS, &USUAL);
    assert_eq!(budgets.period_ends, 1100);
    budgets
}

#[test]
fn a_driver_that_never_stops_soon_runs_like_an_app() {
    let mut budgets = in_a_new_period();
    budgets.charge(DRIVER, 49, 1049, LIMITS, &USUAL);
    assert_eq!(budgets.urgencies, USUAL);
    budgets.charge(DRIVER, 1, 1050, LIMITS, &USUAL);
    assert_eq!(
        budgets.urgencies,
        [LEAST_URGENT, Urgency(1), LEAST_URGENT, Urgency(2)]
    );
    budgets.charge(DRIVER, 40, 1099, LIMITS, &USUAL);
    assert_eq!(budgets.used_together, 50, "time as an app is free");
    budgets.charge(DRIVER, 1, 1100, LIMITS, &USUAL);
    assert_eq!(budgets.urgencies, USUAL);
}

#[test]
fn two_that_take_turns_still_leave_time_for_apps() {
    let mut budgets = in_a_new_period();
    for turn in 1..=4 {
        let process = if turn % 2 == 0 { DRIVER } else { MODEM };
        budgets.charge(process, 20, 1000 + 20 * turn, LIMITS, &USUAL);
    }
    assert_eq!(budgets.urgencies, [LEAST_URGENT; 4]);
}

#[test]
fn an_app_uses_up_nothing() {
    let mut budgets = in_a_new_period();
    let before = budgets.clone();
    budgets.charge(APP, 99, 1099, LIMITS, &USUAL);
    assert_eq!(budgets, before);
}

#[test]
fn a_phone_that_slept_starts_a_new_period() {
    let mut budgets = in_a_new_period();
    budgets.charge(SHELL, 60, 1060, LIMITS, &USUAL);
    budgets.charge(SHELL, 0, 1_000_000, LIMITS, &USUAL);
    assert_eq!(budgets.urgencies, USUAL);
}
