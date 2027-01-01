#![no_std]
#![no_main]

use choscormobile_kcore::system::Message;
use choscormobile_user::kernel::{Slot, receive, reply_and_receive};
use choscormobile_user::layout::CONSOLE_DEVICE;
use choscormobile_user::text::bytes_of;

const REQUESTS: Slot = Slot(0);
const DATA_REGISTER: *mut u32 = CONSOLE_DEVICE as *mut u32;
const FLAG_REGISTER: *const u32 = (CONSOLE_DEVICE + 0x18) as *const u32;
const TRANSMIT_QUEUE_FULL: u32 = 1 << 5;

const CLIENTS: usize = 64;
const LONGEST_LINE: usize = 120;

choscormobile_user::program!(main);

struct Line {
    bytes: [u8; LONGEST_LINE],
    length: usize,
}

impl Line {
    const EMPTY: Self = Self {
        bytes: [0; LONGEST_LINE],
        length: 0,
    };

    fn push(&mut self, byte: u8) {
        self.bytes[self.length] = byte;
        self.length += 1;
        if byte == b'\n' || self.length == LONGEST_LINE {
            self.bytes[..self.length]
                .iter()
                .copied()
                .for_each(send_byte);
            self.length = 0;
        }
    }
}

fn main(_: u64) {
    let mut lines = [const { Line::EMPTY }; CLIENTS];
    let mut request = receive(REQUESTS);
    loop {
        let client = usize::try_from(request.badge).unwrap_or(0) % CLIENTS;
        let line = &mut lines[client];
        for byte in bytes_of(request.message) {
            line.push(byte);
        }
        request = reply_and_receive(REQUESTS, Message::default());
    }
}

fn send_byte(byte: u8) {
    if byte == b'\n' {
        send_byte(b'\r');
    }
    unsafe {
        while FLAG_REGISTER.read_volatile() & TRANSMIT_QUEUE_FULL != 0 {}
        DATA_REGISTER.write_volatile(u32::from(byte));
    }
}
