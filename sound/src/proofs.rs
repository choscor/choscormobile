use crate::control::buffers_with_device;
use crate::layout::BUFFERS;
use crate::tone::{LOUDEST, Player, Tone};

#[kani::proof]
#[kani::solver(cadical)]
fn no_tone_ever_crashes_or_gets_too_loud() {
    let tone = if kani::any() {
        Tone::Alarm
    } else {
        Tone::Message
    };
    let place: usize = kani::any();
    kani::assume(place <= tone.notes().len());
    let sample: u32 = kani::any();
    kani::assume(sample < 48_000);
    let height = Player::at(tone, place, sample).next();
    assert!(height.is_none_or(|height| height.unsigned_abs() <= LOUDEST.unsigned_abs()));
    kani::cover!(height.is_none());
    kani::cover!(height.is_some_and(|height| height < 0));
}

#[kani::proof]
fn a_device_never_seems_to_hold_more_buffers_than_exist() {
    let waiting = buffers_with_device(kani::any(), kani::any());
    assert!(waiting.is_none_or(|waiting| waiting <= BUFFERS));
    kani::cover!(waiting.is_none());
    kani::cover!(waiting == Some(BUFFERS));
}
