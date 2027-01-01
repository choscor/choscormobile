use crate::fingers::{Event, FINGERS, Fingers};

const WIDTH: u32 = 360;
const HEIGHT: u32 = 640;

#[kani::proof]
#[kani::unwind(11)]
fn any_four_events_report_only_known_fingers_on_the_screen() {
    let mut fingers = Fingers::new(WIDTH, HEIGHT);
    let mut reports = 0;
    for _ in 0..4 {
        fingers.apply(Event::from_bits(kani::any()), |touch| {
            assert!(usize::from(touch.finger) < FINGERS);
            assert!(touch.x < WIDTH && touch.y < HEIGHT);
            reports += 1;
        });
    }
    kani::cover!(reports == 0);
    kani::cover!(reports == 1);
}
