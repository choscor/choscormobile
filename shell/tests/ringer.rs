use choscormobile_shell::{LONGEST_RING, MOST_REVIVALS, Ringer};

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

#[test]
fn a_speaker_that_always_crashes_is_given_up_until_the_next_alarm() {
    let mut ringer = loud();
    for _ in 0..MOST_REVIVALS {
        assert!(ringer.may_revive_speaker());
    }
    assert!(!ringer.may_revive_speaker());
    assert!(ringer.is_loud());
    ringer.start();
    assert!(ringer.may_revive_speaker());
}

#[test]
fn a_speaker_that_never_answers_is_given_up_after_two_tries() {
    let mut ringer = loud();
    ringer.speaker_did_not_answer();
    assert!(ringer.may_revive_speaker());
    ringer.speaker_did_not_answer();
    assert!(!ringer.may_revive_speaker());
    assert!(ringer.is_loud());
    ringer.start();
    assert!(ringer.may_revive_speaker());
}

#[test]
fn a_crashed_speaker_stays_off_while_nothing_sounds() {
    assert!(!Ringer::Quiet.may_revive_speaker());
}
