use crate::kernel::{Slot, call};
use crate::layout::{NET_RECEIVED, NET_TO_SEND};
use choscormobile_kcore::system::{Message, Status};
pub use choscormobile_netcard::frame::{LONGEST, SHORTEST};
pub use choscormobile_netcard::layout::{BUFFER_BYTES, BUFFERS};

pub const DESCRIBE: u64 = 1;
pub const SEND: u64 = 2;
pub const TAKE_RECEIVED: u64 = 3;
pub const ADDRESS_BYTES: usize = 6;

pub struct NetworkCard(pub Slot);

impl NetworkCard {
    pub fn address(&self) -> Option<[u8; ADDRESS_BYTES]> {
        let [_, address, ..] = self.ask([DESCRIBE, 0, 0, 0])?;
        address.to_le_bytes().first_chunk().copied()
    }

    pub fn send(&mut self, buffer: u16, frame: &[u8]) -> bool {
        if buffer >= BUFFERS || frame.len() > BUFFER_BYTES {
            return false;
        }
        let start = NET_TO_SEND + usize::from(buffer) * BUFFER_BYTES;
        for (offset, byte) in frame.iter().enumerate() {
            unsafe { ((start + offset) as *mut u8).write_volatile(*byte) };
        }
        self.ask([SEND, u64::from(buffer), frame.len() as u64, 0])
            .is_some()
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
        let answer = call(self.0, Message(request));
        (answer.status == Status::Completed && answer.message.0[0] == 1).then_some(answer.message.0)
    }
}
