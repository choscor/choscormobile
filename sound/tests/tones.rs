use choscormobile_sound::tone::{LOUDEST, Note, Player, SAMPLES_PER_SECOND, Tone};

fn rises(samples: &[i16]) -> usize {
    let signs = samples.iter().filter(|sample| **sample != 0);
    let signs: Vec<bool> = signs.map(|sample| *sample > 0).collect();
    signs.windows(2).filter(|pair| !pair[0] && pair[1]).count()
}

#[test]
fn every_note_has_its_pitch_and_ends_softly() {
    for tone in Tone::ALL {
        let mut player = Player::new(tone);
        for note in tone.notes() {
            let length = note.samples() as usize;
            let samples: Vec<i16> = player.by_ref().take(length).collect();
            assert_eq!(samples.len(), length);
            let expected = (note.hertz * note.milliseconds / 1000) as usize;
            assert!(rises(&samples).abs_diff(expected) <= 2, "{note:?}");
            let loudest = samples.iter().map(|sample| sample.unsigned_abs()).max();
            assert!(loudest <= Some(LOUDEST.unsigned_abs()));
            assert_eq!(note.hertz == 0, loudest == Some(0));
            for end in [samples[0], samples[length - 1]] {
                assert!(end.unsigned_abs() < 200, "{note:?} clicks");
            }
        }
    }
}

#[test]
fn an_alarm_goes_on_and_a_message_ends() {
    let minute = SAMPLES_PER_SECOND as usize * 60;
    assert_eq!(Player::new(Tone::Alarm).take(minute).count(), minute);
    let message: u32 = Tone::Message.notes().iter().map(Note::samples).sum();
    assert_eq!(Player::new(Tone::Message).count(), message as usize);
}

#[test]
fn every_tone_has_its_own_number() {
    for tone in Tone::ALL {
        assert_eq!(Tone::from_number(tone.number()), Some(tone));
    }
    assert_eq!(Tone::from_number(u64::MAX), None);
}
