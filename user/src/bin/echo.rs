#![no_std]
#![no_main]

use choscormobile_user::kernel::{Slot, receive, reply_and_receive};

const REQUESTS: Slot = Slot(0);

choscormobile_user::program!(main);

fn main(_: u64) {
    let mut request = receive(REQUESTS);
    loop {
        request = reply_and_receive(REQUESTS, request.message);
    }
}
