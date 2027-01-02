use crate::board::Serial;
use core::fmt::{self, Write};

const ROOM: usize = 1024;

pub struct Log {
    bytes: [u8; ROOM],
    length: usize,
}

impl Log {
    pub const EMPTY: Self = Self {
        bytes: [0; ROOM],
        length: 0,
    };

    pub const fn is_empty(&self) -> bool {
        self.length == 0
    }

    pub fn print(&mut self) {
        for part in self.bytes[..self.length].utf8_chunks() {
            let _ = Serial.write_str(part.valid());
        }
        self.length = 0;
    }
}

impl Write for Log {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if text.len() > ROOM - self.length {
            self.print();
        }
        match self.bytes.get_mut(self.length..self.length + text.len()) {
            Some(room) => {
                room.copy_from_slice(text.as_bytes());
                self.length += text.len();
                Ok(())
            }
            None => Serial.write_str(text),
        }
    }
}
