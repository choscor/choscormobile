use crate::kernel::{Slot, call};
use crate::layout::{PAGE_SIZE, SURFACE};
use crate::screen::{HEIGHT, Rectangle, WIDTH};
use crate::touch::TimedTouch;
use choscormobile_kcore::system::{MESSAGE_WORDS, Message, Status};

pub const BAR: usize = 32;
pub const STRIP: usize = 24;
pub const APPS: usize = 6;
pub const SURFACES: usize = APPS + 1;
pub const SURFACE_SPACING: usize = (WIDTH * HEIGHT * size_of::<u32>()).next_multiple_of(PAGE_SIZE);

pub const NEXT: u64 = 0;
pub const DREW: u64 = 1;
pub const LAUNCH: u64 = 2;
pub const CLOSE: u64 = 3;
pub const GO_HOME: u64 = 4;
pub const DISMISS: u64 = 5;
pub const READ_PLACE: u64 = 6;
pub const NO_APP: u64 = u64::MAX;

const NOTHING: u64 = 0;
const PAUSE: u64 = 5;
const RESUME: u64 = 6;
const PLACE: u64 = 7;
pub const PLACE_BYTES_PER_MESSAGE: usize = (MESSAGE_WORDS - 1) * size_of::<u64>();

#[derive(Clone, Copy)]
pub enum Event {
    Touch(TimedTouch),
    Pause,
    Resume,
    Place,
}

impl Event {
    pub fn to_message(event: Option<Self>) -> Message {
        match event {
            None => Message([NOTHING, 0, 0, 0]),
            Some(Self::Touch(touch)) => touch.to_message(),
            Some(Self::Pause) => Message([PAUSE, 0, 0, 0]),
            Some(Self::Resume) => Message([RESUME, 0, 0, 0]),
            Some(Self::Place) => Message([PLACE, 0, 0, 0]),
        }
    }

    fn from_message(message: Message) -> Option<Self> {
        match message.0[0] {
            PAUSE => Some(Self::Pause),
            RESUME => Some(Self::Resume),
            PLACE => Some(Self::Place),
            _ => TimedTouch::from_message(message).map(Self::Touch),
        }
    }
}

pub struct ShellService(pub Slot);

impl ShellService {
    pub fn next_event(&self) -> Option<Event> {
        let answer = call(self.0, Message([NEXT, 0, 0, 0]));
        (answer.status == Status::Completed)
            .then(|| Event::from_message(answer.message))
            .flatten()
    }

    pub fn draw(&mut self, column: usize, row: usize, color: u32) {
        assert!(column < WIDTH && row < HEIGHT);
        let pixel = (SURFACE as *mut u32).wrapping_add(row * WIDTH + column);
        unsafe { pixel.write_volatile(color) };
    }

    pub fn drew(&self, area: Rectangle) {
        let [start, end] = area.to_words();
        call(self.0, Message([DREW, start, end, 0]));
    }

    pub fn ask(&self, request: u64, app: u64) -> bool {
        let answer = call(self.0, Message([request, app, 0, 0]));
        answer.status == Status::Completed && answer.message.0[0] == 1
    }

    pub fn read_place(&self, mut take: impl FnMut(&[u8])) {
        let mut offset = 0;
        loop {
            let answer = call(self.0, Message([READ_PLACE, offset, 0, 0]));
            let [length, words @ ..] = answer.message.0;
            if answer.status != Status::Completed || offset >= length {
                return;
            }
            for word in words {
                let left = usize::try_from(length - offset).unwrap_or(0);
                let bytes = word.to_le_bytes();
                take(&bytes[..left.min(bytes.len())]);
                offset = length.min(offset + bytes.len() as u64);
            }
        }
    }
}
