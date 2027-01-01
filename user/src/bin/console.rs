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

choscormobile_user::program!(main);

fn main(_: u64) {
    let mut request = receive(REQUESTS);
    loop {
        for byte in bytes_of(request.message) {
            if byte == b'\n' {
                send_byte(b'\r');
            }
            send_byte(byte);
        }
        request = reply_and_receive(REQUESTS, Message::default());
    }
}

fn send_byte(byte: u8) {
    unsafe {
        while FLAG_REGISTER.read_volatile() & TRANSMIT_QUEUE_FULL != 0 {}
        DATA_REGISTER.write_volatile(u32::from(byte));
    }
}
