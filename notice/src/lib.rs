#![no_std]

use core::fmt::{self, Display, Write};

pub const PAPER: [u8; 3] = [0x10, 0x10, 0x14];
pub const INK: [u8; 3] = [0xF4, 0xF4, 0xF6];
pub const SECONDS_TO_READ_A_FAILURE: u64 = 10;

const ROWS: usize = 22;
const LETTERS: usize = 95;
const WIDEST: usize = u32::BITS as usize;
const MARGIN: usize = 8;
const LETTER_GAP: usize = 1;
const MOST_BYTES: usize = 1024;
const PIXELS_PER_SCALE: usize = 360;

struct Letter {
    advance: usize,
    rows: [u32; ROWS],
}

static LETTERS_BY_CODE: [Letter; LETTERS] = include!(concat!(env!("OUT_DIR"), "/letters.rs"));

fn letter(code: u8) -> &'static Letter {
    let known = code.checked_sub(b' ').map(usize::from);
    known
        .and_then(|place| LETTERS_BY_CODE.get(place))
        .unwrap_or(&LETTERS_BY_CODE[usize::from(b'?' - b' ')])
}

pub struct Failure<Details>(pub Details);

impl<Details: Display> Display for Failure<Details> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(details) = self;
        writeln!(out, "ChoscorMobile had to stop.\n")?;
        writeln!(
            out,
            "The phone turns off in {SECONDS_TO_READ_A_FAILURE} seconds.\n"
        )?;
        write!(out, "{details}")
    }
}

pub struct Text {
    bytes: [u8; MOST_BYTES],
    length: usize,
}

impl Text {
    pub fn of(content: &impl Display) -> Self {
        let mut text = Self {
            bytes: [0; MOST_BYTES],
            length: 0,
        };
        let _is_complete = write!(text, "{content}").is_ok();
        text
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}

impl Write for Text {
    fn write_str(&mut self, more: &str) -> fmt::Result {
        let room = &mut self.bytes[self.length..];
        let fitting = more.len().min(room.len());
        room[..fitting].copy_from_slice(&more.as_bytes()[..fitting]);
        self.length += fitting;
        if fitting == more.len() {
            Ok(())
        } else {
            Err(fmt::Error)
        }
    }
}

pub struct Notice {
    width: usize,
    height: usize,
    scale: usize,
    x: usize,
    y: usize,
}

impl Notice {
    #[must_use]
    pub fn on_screen(width: usize, height: usize) -> Self {
        let scale = (width / PIXELS_PER_SCALE).max(1);
        Self {
            width,
            height,
            scale,
            x: MARGIN * scale,
            y: MARGIN * scale,
        }
    }

    pub fn write(&mut self, text: &[u8], mut ink: impl FnMut(usize, usize)) {
        for line in text.split_inclusive(|byte| *byte == b'\n') {
            let words = line.strip_suffix(b"\n").unwrap_or(line);
            for word in words.split_inclusive(|byte| *byte == b' ') {
                self.write_word(word, &mut ink);
            }
            if words.len() < line.len() {
                self.start_line();
            }
        }
    }

    fn write_word(&mut self, word: &[u8], ink: &mut impl FnMut(usize, usize)) {
        let letters = word.trim_ascii_end().iter().map(|code| letter(*code));
        let word_width = letters.map(|letter| self.width_of(letter)).sum();
        if !self.has_room_for(word_width) {
            self.start_line();
        }
        for letter in word.iter().map(|code| letter(*code)) {
            let width = self.width_of(letter);
            if !self.has_room_for(width) {
                self.start_line();
            }
            self.draw(letter, ink);
            self.x += width;
        }
    }

    const fn width_of(&self, letter: &Letter) -> usize {
        (letter.advance + LETTER_GAP) * self.scale
    }

    const fn has_room_for(&self, width: usize) -> bool {
        let is_at_start = self.x == MARGIN * self.scale;
        is_at_start || self.x + width + MARGIN * self.scale <= self.width
    }

    const fn start_line(&mut self) {
        self.x = MARGIN * self.scale;
        self.y += ROWS * self.scale;
    }

    fn draw(&self, letter: &Letter, ink: &mut impl FnMut(usize, usize)) {
        for (row, bits) in letter.rows.iter().enumerate() {
            for column in (0..WIDEST).filter(|column| bits >> column & 1 == 1) {
                let (left, top) = (self.x + column * self.scale, self.y + row * self.scale);
                for (x, y) in (0..self.scale * self.scale)
                    .map(|dot| (left + dot % self.scale, top + dot / self.scale))
                {
                    if x < self.width && y < self.height {
                        ink(x, y);
                    }
                }
            }
        }
    }
}
