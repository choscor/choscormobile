use choscormobile_app::{Contact, Hand};
use choscormobile_ui::{Point, Touch};

const fn at(x: f32) -> Point {
    Point { x, y: 1.0 }
}

#[test]
fn two_fingers_become_one_touch_and_a_second() {
    let mut hand = Hand::new();
    let steps = [
        (4, Contact::Down, Some(Touch::Down(at(0.0)))),
        (7, Contact::Move, None),
        (7, Contact::Down, Some(Touch::Second(at(2.0)))),
        (9, Contact::Down, None),
        (9, Contact::Move, None),
        (7, Contact::Move, Some(Touch::Second(at(5.0)))),
        (4, Contact::Move, Some(Touch::Move(at(6.0)))),
        (7, Contact::Up, Some(Touch::SecondUp)),
        (9, Contact::Up, None),
        (4, Contact::Up, Some(Touch::Up(at(9.0)))),
        (4, Contact::Up, None),
    ];
    for (x, (finger, contact, expected)) in (0_u8..).zip(steps) {
        assert_eq!(hand.feel(finger, contact, at(x.into())), expected, "{x}");
    }
}

#[test]
fn a_finger_left_behind_stays_silent_until_it_lifts() {
    let mut hand = Hand::new();
    hand.feel(1, Contact::Down, at(0.0));
    hand.feel(2, Contact::Down, at(0.0));
    let up = hand.feel(1, Contact::Up, at(0.0));
    assert_eq!(up, Some(Touch::Up(at(0.0))));
    assert_eq!(hand.feel(2, Contact::Move, at(1.0)), None);
    assert_eq!(hand.feel(3, Contact::Down, at(1.0)), None);
    assert_eq!(hand.feel(2, Contact::Up, at(1.0)), None);
    let down = hand.feel(3, Contact::Down, at(2.0));
    assert_eq!(down, Some(Touch::Down(at(2.0))));
    let cancelled = hand.feel(3, Contact::Cancel, at(2.0));
    assert_eq!(cancelled, Some(Touch::Cancel));
}
