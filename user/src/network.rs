use crate::kernel::{Slot, call_or_exit};
use crate::layout::{NET_RECEIVED, NET_TO_SEND};
use choscormobile_kcore::system::{Message, Status};
pub use choscormobile_netcard::frame::{LONGEST, SHORTEST};
pub use choscormobile_netcard::layout::{BUFFER_BYTES, BUFFERS};

pub const DESCRIBE: u64 = 1;
pub const SEND: u64 = 2;
pub const TAKE_RECEIVED: u64 = 3;
pub const FIND_FREE: u64 = 4;
pub const ADDRESS_BYTES: usize = 6;
const PATIENCE_IN_SECONDS: u64 = 5;

pub struct NetworkCard {
    driver: Slot,
    free: Option<u16>,
}

impl NetworkCard {
    pub const fn new(driver: Slot) -> Self {
        Self { driver, free: None }
    }

    pub fn address(&self) -> Option<[u8; ADDRESS_BYTES]> {
        let [_, address, ..] = self.ask([DESCRIBE, 0, 0, 0])?;
        address.to_le_bytes().first_chunk().copied()
    }

    pub fn send(&mut self, frame: &[u8]) -> bool {
        if frame.len() > BUFFER_BYTES {
            return false;
        }
        let free = self.free.take().or_else(|| {
            let [_, buffer, ..] = self.ask([FIND_FREE, 0, 0, 0])?;
            buffer_from_word(buffer)
        });
        let Some(buffer) = free else {
            return false;
        };
        let start = NET_TO_SEND + usize::from(buffer) * BUFFER_BYTES;
        for (offset, byte) in frame.iter().enumerate() {
            unsafe { ((start + offset) as *mut u8).write_volatile(*byte) };
        }
        let sent = self.ask([SEND, buffer.into(), frame.len() as u64, 0]);
        self.free = sent.and_then(|[_, next, ..]| buffer_from_word(next));
        sent.is_some()
    }

    pub fn take_received<'a>(&mut self, room: &'a mut [u8; BUFFER_BYTES]) -> Option<&'a [u8]> {
        let [_, buffer, length, _] = self.ask([TAKE_RECEIVED, 0, 0, 0])?;
        let buffer = usize::try_from(buffer).ok()?;
        let frame = room.get_mut(..usize::try_from(length).ok()?)?;
        if buffer >= usize::from(BUFFERS) {
            return None;
        }
        let start = NET_RECEIVED + buffer * BUFFER_BYTES;
        for (offset, byte) in frame.iter_mut().enumerate() {
            *byte = unsafe { ((start + offset) as *const u8).read_volatile() };
        }
        Some(frame)
    }

    fn ask(&self, request: [u64; 4]) -> Option<[u64; 4]> {
        let answer = call_or_exit(PATIENCE_IN_SECONDS, self.driver, Message(request));
        (answer.status == Status::Completed && answer.message.0[0] == 1).then_some(answer.message.0)
    }
}

fn buffer_from_word(word: u64) -> Option<u16> {
    u16::try_from(word).ok().filter(|buffer| *buffer < BUFFERS)
}
