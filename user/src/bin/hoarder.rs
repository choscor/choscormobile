#![no_std]
#![no_main]

use choscormobile_user::heap::Heap;
use choscormobile_user::kernel::{Slot, receive};
use choscormobile_user::shell::{MAKE_ROOM, NO_APP, ShellService};
use choscormobile_user::text::Console;
use core::fmt::Write as _;

extern crate alloc;

use alloc::vec::Vec;

const CONSOLE: Slot = Slot(0);
const SHELL: Slot = Slot(1);
const WAKES: Slot = Slot(2);
const WANTED_MIB: usize = 50;
const BYTES_PER_MIB: usize = 1 << 20;

#[global_allocator]
static HEAP: Heap = Heap::making_room_with(close_another_app);

choscormobile_user::program!(main);

fn close_another_app() -> bool {
    ShellService(SHELL).ask(MAKE_ROOM, NO_APP)
}

fn main(number: u64) {
    let shell = ShellService(SHELL);
    let mark = number.to_le_bytes()[0];
    let mut hoard: Vec<Vec<u8>> = Vec::new();
    while hoard.len() < WANTED_MIB {
        let mut part = Vec::new();
        if part.try_reserve_exact(BYTES_PER_MIB).is_err() {
            break;
        }
        part.resize(BYTES_PER_MIB, mark);
        hoard.push(part);
        while shell.next_event().is_some() {}
    }
    let is_whole = hoard.iter().flatten().all(|byte| *byte == mark);
    let verdict = if is_whole {
        "holds"
    } else {
        "FAILED, lost some of"
    };
    let _ = writeln!(
        Console(CONSOLE),
        "hoarder {number} {verdict} {} MiB",
        hoard.len()
    );
    loop {
        while shell.next_event().is_some() {}
        receive(WAKES);
    }
}
