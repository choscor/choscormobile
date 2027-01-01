#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_user::button::TAKE_PRESSES;
use choscormobile_user::kernel::{Received, Slot, notify, receive, reply_and_receive};
use choscormobile_user::layout::BUTTON_DEVICE;

const REQUESTS: Slot = Slot(0);
const OWNER: Slot = Slot(1);
const BUTTON: u32 = 1 << 3;
const DIRECTION: usize = 0x400;
const FOLLOWS_LEVEL: usize = 0x404;
const FOLLOWS_BOTH_EDGES: usize = 0x408;
const FOLLOWS_RISING_EDGE: usize = 0x40C;
const INTERRUPTS: usize = 0x410;
const PENDING: usize = 0x414;
const ACKNOWLEDGE: usize = 0x41C;

choscormobile_user::program!(main);

fn main(_: u64) {
    write(INTERRUPTS, 0);
    write(DIRECTION, 0);
    write(FOLLOWS_LEVEL, 0);
    write(FOLLOWS_BOTH_EDGES, 0);
    write(FOLLOWS_RISING_EDGE, BUTTON);
    write(ACKNOWLEDGE, BUTTON);
    write(INTERRUPTS, BUTTON);
    let mut presses = 0;
    let mut request = receive(REQUESTS);
    loop {
        if read(PENDING) & BUTTON != 0 {
            write(ACKNOWLEDGE, BUTTON);
            presses += 1;
            notify(OWNER);
        }
        request = respond(&request, &mut presses);
    }
}

fn respond(request: &Received, presses: &mut u64) -> Received {
    if request.status != Status::Completed {
        return receive(REQUESTS);
    }
    let answer = match request.message.0[0] {
        TAKE_PRESSES => core::mem::take(presses),
        _ => 0,
    };
    reply_and_receive(REQUESTS, Message([answer, 0, 0, 0]))
}

fn read(register: usize) -> u32 {
    unsafe { ((BUTTON_DEVICE + register) as *const u32).read_volatile() }
}

fn write(register: usize, value: u32) {
    unsafe { ((BUTTON_DEVICE + register) as *mut u32).write_volatile(value) };
}
