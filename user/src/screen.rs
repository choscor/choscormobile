use crate::kernel::{Slot, call};
use crate::layout::DRAWING;
use choscormobile_kcore::system::{Message, Status};

pub const WIDTH: usize = 360;
pub const HEIGHT: usize = 640;
pub const DESCRIBE: u64 = 0;
pub const SHOW: u64 = 1;
pub const TURN: u64 = 2;
pub const OFF: u64 = 0;
pub const ON: u64 = 1;
pub const SCALE_PERCENT: u64 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rectangle {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

impl Rectangle {
    pub const WHOLE: Self = Self {
        left: 0,
        top: 0,
        right: WIDTH,
        bottom: HEIGHT,
    };

    pub const fn to_words(self) -> [u64; 2] {
        [
            (self.left as u64) << 32 | self.top as u64,
            (self.right as u64) << 32 | self.bottom as u64,
        ]
    }

    pub fn from_words(start: u64, end: u64) -> Option<Self> {
        let high = |word: u64| usize::try_from(word >> 32).ok();
        let low = |word: u64| usize::try_from(word & 0xFFFF_FFFF).ok();
        let rectangle = Self {
            left: high(start)?,
            top: low(start)?,
            right: high(end)?,
            bottom: low(end)?,
        };
        rectangle.fits().then_some(rectangle)
    }

    const fn fits(&self) -> bool {
        self.left <= self.right
            && self.right <= WIDTH
            && self.top <= self.bottom
            && self.bottom <= HEIGHT
    }
}

pub struct Screen(pub Slot);

impl Screen {
    pub fn size_and_scale(&self) -> (u64, u64, u64) {
        let Message([width, height, scale, _]) = call(self.0, Message([DESCRIBE, 0, 0, 0])).message;
        (width, height, scale)
    }

    pub fn draw(&mut self, column: usize, row: usize, color: u32) {
        assert!(column < WIDTH && row < HEIGHT);
        let pixel = (DRAWING as *mut u32).wrapping_add(row * WIDTH + column);
        unsafe { pixel.write_volatile(color) };
    }

    pub fn turn(&self, is_on: bool) -> bool {
        let wanted = if is_on { ON } else { OFF };
        call(self.0, Message([TURN, wanted, 0, 0])).message.0[0] == 1
    }

    pub fn show(&self, area: Rectangle) -> bool {
        let [start, end] = area.to_words();
        self.show_words(start, end) == Some(true)
    }

    pub fn show_words(&self, start: u64, end: u64) -> Option<bool> {
        let answer = call(self.0, Message([SHOW, start, end, 0]));
        (answer.status == Status::Completed).then_some(answer.message.0[0] == 1)
    }
}
