use crate::kernel::{Slot, call};
use choscormobile_kcore::system::{MESSAGE_WORDS, Message};
use core::fmt;

const WORD_BYTES: usize = 8;
const MESSAGE_BYTES: usize = MESSAGE_WORDS * WORD_BYTES;

pub struct Console(pub Slot);

impl fmt::Write for Console {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for chunk in text.as_bytes().chunks(MESSAGE_BYTES) {
            call(self.0, message_from(chunk));
        }
        Ok(())
    }
}

fn message_from(chunk: &[u8]) -> Message {
    let mut words = [0; MESSAGE_WORDS];
    for (word, bytes) in words.iter_mut().zip(chunk.chunks(WORD_BYTES)) {
        for (position, byte) in bytes.iter().enumerate() {
            *word |= u64::from(*byte) << (position * 8);
        }
    }
    Message(words)
}

pub fn bytes_of(message: Message) -> impl Iterator<Item = u8> {
    message
        .0
        .into_iter()
        .flat_map(u64::to_le_bytes)
        .filter(|byte| *byte != 0)
}
