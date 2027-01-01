use choscormobile_touch::fingers::{Event, FINGERS, Fingers, Phase, Touch};

const SYNCHRONIZE: Event = event(0, 0, 0);
const WIDTH: u32 = 360;
const HEIGHT: u32 = 640;

const fn event(kind: u16, code: u16, value: u32) -> Event {
    Event { kind, code, value }
}

fn touches(fingers: &mut Fingers, events: &[Event]) -> Vec<Touch> {
    let mut seen = Vec::new();
    for event in events {
        fingers.apply(*event, |touch| seen.push(touch));
    }
    seen
}

const fn touch(finger: u8, phase: Phase, x: u32, y: u32) -> Touch {
    Touch {
        finger,
        phase,
        x,
        y,
    }
}

const fn place(slot: u32, identity: u32, x: u32, y: u32) -> [Event; 4] {
    [
        event(3, 0x2F, slot),
        event(3, 0x39, identity),
        event(3, 0x35, x),
        event(3, 0x36, y),
    ]
}

#[test]
fn two_fingers_are_told_apart() {
    let mut fingers = Fingers::new(WIDTH, HEIGHT);
    let mut events = place(0, 7, 0x4000, 0x4000).to_vec();
    events.extend(place(1, 8, 0, 0x7FFF));
    events.push(SYNCHRONIZE);
    assert_eq!(
        touches(&mut fingers, &events),
        [
            touch(0, Phase::Down, 180, 320),
            touch(1, Phase::Down, 0, 639)
        ]
    );
    let lift_first = [
        event(3, 0x2F, 0),
        event(3, 0x39, u32::MAX),
        event(3, 0x2F, 1),
        event(3, 0x35, 0x2000),
        SYNCHRONIZE,
    ];
    assert_eq!(
        touches(&mut fingers, &lift_first),
        [
            touch(0, Phase::Up, 180, 320),
            touch(1, Phase::Move, 90, 639)
        ]
    );
}

#[test]
fn a_mouse_button_acts_as_one_finger() {
    let mut fingers = Fingers::new(WIDTH, HEIGHT);
    let hover = [event(3, 0, 0x4000), event(3, 1, 0), SYNCHRONIZE];
    assert_eq!(touches(&mut fingers, &hover), []);
    let click = [
        event(1, 0x110, 1),
        SYNCHRONIZE,
        event(1, 0x110, 0),
        SYNCHRONIZE,
    ];
    assert_eq!(
        touches(&mut fingers, &click),
        [touch(0, Phase::Down, 180, 0), touch(0, Phase::Up, 180, 0)]
    );
}

#[test]
fn a_finger_that_lands_again_within_one_frame_is_lifted_first() {
    let mut fingers = Fingers::new(WIDTH, HEIGHT);
    let mut events = place(0, 1, 0, 0).to_vec();
    events.extend([
        SYNCHRONIZE,
        event(3, 0x39, u32::MAX),
        event(3, 0x39, 2),
        SYNCHRONIZE,
    ]);
    let phases: Vec<_> = touches(&mut fingers, &events)
        .iter()
        .map(|touch| touch.phase)
        .collect();
    assert_eq!(phases, [Phase::Down, Phase::Up, Phase::Down]);
}

#[test]
fn cancelling_reports_each_finger_that_was_down_once() {
    let mut fingers = Fingers::new(WIDTH, HEIGHT);
    let mut events = place(3, 1, 0, 0).to_vec();
    events.push(SYNCHRONIZE);
    touches(&mut fingers, &events);
    let mut cancelled = Vec::new();
    fingers.cancel_all(|touch| cancelled.push(touch));
    fingers.cancel_all(|touch| cancelled.push(touch));
    assert_eq!(cancelled, [touch(3, Phase::Cancel, 0, 0)]);
}

#[test]
fn hostile_events_stay_on_the_screen_and_each_finger_alternates() {
    let mut fingers = Fingers::new(WIDTH, HEIGHT);
    let mut is_down = [false; FINGERS];
    let mut random = 1_u64;
    let interesting = [0, 1, 9, 10, 0x7FFF, 0x8000, u32::MAX];
    for _ in 0..200_000 {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        let pick = |shift: u32, count: u64| usize::try_from((random >> shift) % count).unwrap();
        let (kind, code) = [
            (0, 0),
            (1, 0x110),
            (3, 0),
            (3, 1),
            (3, 0x2F),
            (3, 0x35),
            (3, 0x36),
            (3, 0x39),
            (9, 9),
        ][pick(8, 9)];
        fingers.apply(event(kind, code, interesting[pick(24, 7)]), |touch| {
            assert!(touch.x < WIDTH && touch.y < HEIGHT);
            let down = &mut is_down[usize::from(touch.finger)];
            assert_eq!(*down, touch.phase != Phase::Down);
            *down = matches!(touch.phase, Phase::Down | Phase::Move);
        });
    }
}
