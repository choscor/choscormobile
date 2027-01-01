use choscormobile_shell::{LONGEST_RING, Ringer};

const fn loud() -> Ringer {
    let mut ringer = Ringer::Quiet;
    ringer.start();
    ringer
}

#[test]
fn an_alarm_that_nobody_hears_goes_quiet_by_itself() {
    let mut ringer = loud();
    ringer.advance(LONGEST_RING - 1);
    assert!(ringer.is_loud());
    assert_eq!(ringer.next_change(), Some(1));
    ringer.advance(1);
    assert!(!ringer.is_loud());
    assert_eq!(ringer.next_change(), None);
}

#[test]
fn muting_tells_if_there_was_something_to_mute() {
    let mut ringer = loud();
    assert!(ringer.mute());
    assert!(!ringer.is_loud());
    assert!(!ringer.mute());
}

#[test]
fn a_later_alarm_sounds_again_for_the_whole_time() {
    let mut ringer = loud();
    ringer.advance(LONGEST_RING / 2);
    ringer.start();
    assert_eq!(ringer.next_change(), Some(LONGEST_RING));
    ringer.mute();
    ringer.start();
    assert_eq!(ringer.next_change(), Some(LONGEST_RING));
}
