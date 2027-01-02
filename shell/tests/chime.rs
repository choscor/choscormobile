use choscormobile_shell::{Chime, REST_BETWEEN_SOUNDS};

#[test]
fn texts_without_end_sound_only_once_in_a_while() {
    let mut chime = Chime::rested();
    let minute = 60_000;
    let sounds = (0..minute).filter(|now| chime.may_sound(*now)).count();
    assert_eq!(sounds as u64, minute / REST_BETWEEN_SOUNDS);
}

#[test]
fn a_text_after_a_rest_sounds_at_once() {
    let mut chime = Chime::rested();
    assert!(chime.may_sound(7));
    assert!(!chime.may_sound(6 + REST_BETWEEN_SOUNDS));
    assert!(chime.may_sound(7 + REST_BETWEEN_SOUNDS));
}
