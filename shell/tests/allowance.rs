use choscormobile_shell::Allowance;

const MOST: u8 = 4;
const REST: u64 = 2_000;

fn granted(times: impl Iterator<Item = u64>) -> usize {
    let mut allowance = Allowance::full(MOST, REST);
    times.filter(|now| allowance.may_go_on(*now)).count()
}

#[test]
fn a_few_in_a_row_are_fine_and_then_one_for_each_rest() {
    assert_eq!(granted([5_000; 10].into_iter()), 4);
    let asked_without_end = granted(0..100 * REST);
    assert!((100..=104).contains(&asked_without_end));
}

#[test]
fn whoever_asks_seldom_is_never_refused() {
    assert_eq!(granted((0..100).map(|nth| nth * REST)), 100);
}

#[test]
fn a_long_rest_earns_no_more_than_the_most() {
    let mut allowance = Allowance::full(MOST, REST);
    while allowance.may_go_on(1) {}
    let later = 1_000 * REST;
    assert_eq!((0..10).filter(|_| allowance.may_go_on(later)).count(), 4);
}

#[test]
fn a_clock_that_goes_back_earns_nothing() {
    let mut allowance = Allowance::full(MOST, REST);
    while allowance.may_go_on(10 * REST) {}
    assert!(!allowance.may_go_on(0));
    assert!(!allowance.may_go_on(10 * REST));
    assert!(allowance.may_go_on(11 * REST));
}
