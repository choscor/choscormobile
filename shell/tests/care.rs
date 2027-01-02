use choscormobile_shell::{Care, FIRST_PAUSE, LONGEST_PAUSE, TIME_TO_TRUST};

#[test]
fn a_driver_that_broke_once_is_revived_at_once() {
    let mut care = Care::HEALTHY;
    assert!(!care.must_revive());
    assert_eq!(care.next_change(), None);
    care.broke();
    assert!(care.is_broken());
    assert_eq!(care.next_change(), Some(0));
    assert!(care.must_revive());
    assert!(!care.is_broken());
    assert!(!care.must_revive());
}

#[test]
fn a_driver_that_breaks_without_end_is_revived_ever_less_often_but_never_given_up() {
    let mut care = Care::HEALTHY;
    let mut revived_at = Vec::new();
    for now in 0..200_000_u32 {
        care.broke();
        if care.must_revive() {
            revived_at.push(now);
        }
        care.advance(1);
    }
    let pauses: Vec<u32> = revived_at
        .windows(2)
        .map(|times| times[1] - times[0])
        .collect();
    assert_eq!(pauses[0], FIRST_PAUSE);
    assert!(
        pauses
            .windows(2)
            .all(|pair| pair[1] == (pair[0] * 2).min(LONGEST_PAUSE))
    );
    assert_eq!(pauses.last(), Some(&LONGEST_PAUSE));
}

#[test]
fn a_driver_that_went_well_for_long_is_trusted_again() {
    let mut care = Care::HEALTHY;
    for _ in 0..4 {
        care.broke();
        care.advance(LONGEST_PAUSE);
        assert!(care.must_revive());
    }
    care.advance(TIME_TO_TRUST);
    care.broke();
    assert!(care.must_revive());
    care.broke();
    assert_eq!(care.next_change(), Some(FIRST_PAUSE));
}

#[test]
fn time_spent_broken_does_not_earn_trust() {
    let mut care = Care::HEALTHY;
    care.broke();
    assert!(care.must_revive());
    care.broke();
    care.advance(2 * TIME_TO_TRUST);
    assert!(care.must_revive());
    care.broke();
    assert_eq!(care.next_change(), Some(2 * FIRST_PAUSE));
}
