#![no_std]
#![no_main]

use choscormobile_kcore::system::Message;
use choscormobile_user::kernel::{Slot, receive, reply_and_receive};
use choscormobile_user::layout::{DRAWING, SCREEN_PIXELS};
use choscormobile_user::screen::{DESCRIBE, HEIGHT, Rectangle, SCALE_PERCENT, SHOW, WIDTH};

const REQUESTS: Slot = Slot(0);

choscormobile_user::program!(main);

fn main(_: u64) {
    let mut request = receive(REQUESTS).message;
    loop {
        let answer = match request {
            Message([DESCRIBE, ..]) => Message([WIDTH as u64, HEIGHT as u64, SCALE_PERCENT, 0]),
            Message([SHOW, start, end, _]) => Message([u64::from(show(start, end)), 0, 0, 0]),
            _ => Message::default(),
        };
        request = reply_and_receive(REQUESTS, answer).message;
    }
}

fn show(start: u64, end: u64) -> bool {
    let Some(area) = Rectangle::from_words(start, end) else {
        return false;
    };
    for row in area.top..area.bottom {
        for column in area.left..area.right {
            let pixel = row * WIDTH + column;
            unsafe {
                let color = (DRAWING as *const u32).add(pixel).read_volatile();
                (SCREEN_PIXELS as *mut u32).add(pixel).write_volatile(color);
            }
        }
    }
    true
}
