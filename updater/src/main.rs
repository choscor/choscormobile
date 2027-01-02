#![no_std]
#![no_main]

use choscormobile_kcore::system::Status;
use choscormobile_slots::flash::Flash;
use choscormobile_slots::marks::{Marks, mark_as_working};
use choscormobile_user::kernel::{Slot as Right, receive};
use choscormobile_user::layout::MARKS;
use choscormobile_user::text::Console;
use core::fmt::Write as _;

const REQUESTS: Right = Right(0);
const CONSOLE: Right = Right(1);

choscormobile_user::program!(main);

fn main(_: u64) {
    tell_that_system_works();
    while receive(REQUESTS).status != Status::Denied {}
}

fn tell_that_system_works() {
    let mut marks = unsafe { Flash::at(MARKS) };
    marks.make_readable();
    if Marks::read(&marks).works {
        return;
    }
    let outcome = if mark_as_working(&mut marks) {
        "this copy of the system works"
    } else {
        "this copy of the system could not be marked as working"
    };
    let _ = writeln!(Console(CONSOLE), "{outcome}");
}
