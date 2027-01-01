pub const FINGERS: usize = 10;

const SYNCHRONIZE: u16 = 0;
const KEY: u16 = 1;
const ABSOLUTE: u16 = 3;
const LEFT_BUTTON: u16 = 0x110;
const POINTER_X: u16 = 0x00;
const POINTER_Y: u16 = 0x01;
const FINGER_SLOT: u16 = 0x2F;
const FINGER_X: u16 = 0x35;
const FINGER_Y: u16 = 0x36;
const FINGER_IDENTITY: u16 = 0x39;
const NO_FINGER: u32 = u32::MAX;
const POSITIONS: u32 = 0x8000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub kind: u16,
    pub code: u16,
    pub value: u32,
}

impl Event {
    #[expect(clippy::cast_possible_truncation)]
    pub const fn from_bits(bits: u64) -> Self {
        Self {
            kind: bits as u16,
            code: (bits >> 16) as u16,
            value: (bits >> 32) as u32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down = 1,
    Move = 2,
    Up = 3,
    Cancel = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Touch {
    pub finger: u8,
    pub phase: Phase,
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Finger {
    was_down: bool,
    is_down: bool,
    moved: bool,
    x: u32,
    y: u32,
}

pub struct Fingers {
    all: [Finger; FINGERS],
    current: Option<usize>,
    width: u32,
    height: u32,
}

impl Fingers {
    pub const fn new(width: u32, height: u32) -> Self {
        assert!(width <= POSITIONS && height <= POSITIONS);
        let nobody = Finger {
            was_down: false,
            is_down: false,
            moved: false,
            x: 0,
            y: 0,
        };
        Self {
            all: [nobody; FINGERS],
            current: Some(0),
            width,
            height,
        }
    }

    pub fn apply(&mut self, event: Event, mut report: impl FnMut(Touch)) {
        match (event.kind, event.code) {
            (SYNCHRONIZE, _) => self.finish_frame(report),
            (ABSOLUTE, FINGER_SLOT) => {
                self.current = usize::try_from(event.value)
                    .ok()
                    .filter(|slot| *slot < FINGERS);
            }
            (ABSOLUTE, FINGER_IDENTITY) => {
                self.press(event.value != NO_FINGER, &mut report);
            }
            (KEY, LEFT_BUTTON) => self.press(event.value != 0, &mut report),
            (ABSOLUTE, FINGER_X | POINTER_X) => {
                let x = scale(event.value, self.width);
                self.change(|finger| finger.x = x);
            }
            (ABSOLUTE, FINGER_Y | POINTER_Y) => {
                let y = scale(event.value, self.height);
                self.change(|finger| finger.y = y);
            }
            _ => {}
        }
    }

    pub fn cancel_all(&mut self, mut report: impl FnMut(Touch)) {
        for (number, finger) in self.all.iter_mut().enumerate() {
            if finger.was_down {
                report(touch(number, Phase::Cancel, finger));
            }
            finger.was_down = false;
            finger.is_down = false;
            finger.moved = false;
        }
    }

    fn press(&mut self, is_down: bool, report: &mut impl FnMut(Touch)) {
        let Some(number) = self.current else { return };
        let finger = &mut self.all[number];
        if is_down && !finger.is_down && finger.was_down {
            report(touch(number, Phase::Up, finger));
            finger.was_down = false;
        }
        finger.is_down = is_down;
    }

    fn change(&mut self, update: impl FnOnce(&mut Finger)) {
        let Some(number) = self.current else { return };
        let finger = &mut self.all[number];
        let before = (finger.x, finger.y);
        update(finger);
        finger.moved |= before != (finger.x, finger.y);
    }

    fn finish_frame(&mut self, mut report: impl FnMut(Touch)) {
        for (number, finger) in self.all.iter_mut().enumerate() {
            let phase = match (finger.was_down, finger.is_down) {
                (false, true) => Some(Phase::Down),
                (true, false) => Some(Phase::Up),
                (true, true) if finger.moved => Some(Phase::Move),
                _ => None,
            };
            finger.was_down = finger.is_down;
            finger.moved = false;
            if let Some(phase) = phase {
                report(touch(number, phase, finger));
            }
        }
    }
}

const fn scale(position: u32, size: u32) -> u32 {
    let inside = if position < POSITIONS {
        position
    } else {
        POSITIONS - 1
    };
    inside * size / POSITIONS
}

#[expect(clippy::cast_possible_truncation)]
const fn touch(number: usize, phase: Phase, finger: &Finger) -> Touch {
    Touch {
        finger: number as u8,
        phase,
        x: finger.x,
        y: finger.y,
    }
}
