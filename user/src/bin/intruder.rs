#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_shell::Outcome;
use choscormobile_user::kernel::{Slot, call, exit, is_stopped, stop};
use choscormobile_user::layout::{DRAWING, PACKAGE, PACKAGE_BYTES, SURFACE, SURFACES_TO_READ};
use choscormobile_user::screen::{DESCRIBE, HEIGHT, Rectangle, WIDTH};
use choscormobile_user::shell::{
    CANT_OPEN, CLOSE, COPIED, DECLINE, DISMISS, END_PICK, GIVE, GO_HOME, INSTALL, KeeperService,
    LAUNCH, LISTED, LOCK, NEXT_ORDER, READ_PICKED, READ_PLACE, REMOVE, SILENCE, SURFACE_SPACING,
    ShellService, Ticket, claim_store,
};
use choscormobile_user::text::Console;
use core::fmt::Write as _;

const CONSOLE: Slot = Slot(0);
const SHELL: Slot = Slot(1);
const OWN_REQUESTS: Slot = Slot(2);
const KEEPER: Slot = Slot(3);
const GUESSES: u64 = 64;
const SLOTS: u64 = 48;
const RED: u32 = 0xFFFF_0000;

const FREEZE: u64 = 1;
const READ_OTHER_PICTURE: u64 = 2;
const READ_SHELL_VIEW: u64 = 3;
const DRAW_ON_SCREEN: u64 = 4;
const READ_OTHER_PACKAGE: u64 = 5;
const CHANGE_OWN_PACKAGE: u64 = 6;

choscormobile_user::program!(main);

fn main(attack: u64) {
    let mut console = Console(CONSOLE);
    let _ = writeln!(console, "intruder {attack} is open");
    match attack {
        FREEZE => freeze(&mut console),
        READ_OTHER_PICTURE => read(SURFACE + SURFACE_SPACING),
        READ_SHELL_VIEW => read(SURFACES_TO_READ),
        DRAW_ON_SCREEN => unsafe { (DRAWING as *mut u32).write_volatile(RED) },
        READ_OTHER_PACKAGE => read(PACKAGE + PACKAGE_BYTES),
        CHANGE_OWN_PACKAGE => unsafe { (PACKAGE as *mut u32).write_volatile(RED) },
        _ => exit(),
    }
    let _ = writeln!(console, "FAILED intruder {attack} got through");
}

fn read(address: usize) {
    unsafe { (address as *const u32).read_volatile() };
}

fn freeze(console: &mut Console) {
    let mut shell = ShellService(SHELL);
    for row in 0..HEIGHT {
        for column in 0..WIDTH {
            shell.draw(column, row, RED);
        }
    }
    shell.drew(Rectangle::WHOLE);
    ask_for_everything(&mut shell, console);
    let place = call(SHELL, Message([READ_PLACE, 0, 0, 0]));
    if place.message != Message::default() {
        let _ = writeln!(console, "FAILED an app learned which apps run");
    }
    call(SHELL, Message([GIVE, 0, GUESSES, GUESSES]));
    let picked = call(SHELL, Message([READ_PICKED, 0, 0, 0]));
    if picked.message != Message::default() {
        let _ = writeln!(console, "FAILED an app read what another one picked");
    }
    let order = call(SHELL, Message([NEXT_ORDER, 0, 0, 0]));
    if order.message != Message::default() {
        let _ = writeln!(console, "FAILED an app got an order for the keeper");
    }
    if (0..GUESSES).any(|guess| claim_store(KEEPER, Ticket(guess)).is_some()) {
        let _ = writeln!(console, "FAILED an app opened the store without a ticket");
    }
    KeeperService(SHELL).report(Outcome::Failed, 0);
    for slot in (0..SLOTS).map(Slot) {
        let is_known = [CONSOLE.0, SHELL.0, OWN_REQUESTS.0, KEEPER.0].contains(&slot.0);
        let answers = call(slot, Message([DESCRIBE, 0, 0, 0])).status != Status::Denied;
        if !is_known && answers || is_stopped(slot) || stop(slot) != Status::Denied {
            let _ = writeln!(console, "FAILED an app holds right {}", slot.0);
        }
    }
    let _ = writeln!(console, "intruder ignores the shell");
    loop {
        ask_for_everything(&mut shell, console);
    }
}

fn ask_for_everything(shell: &mut ShellService, console: &mut Console) {
    for request in [
        LAUNCH, CLOSE, GO_HOME, DISMISS, LOCK, INSTALL, DECLINE, REMOVE, LISTED, CANT_OPEN,
        END_PICK, COPIED, SILENCE,
    ] {
        if shell.ask(request, 1) {
            let _ = writeln!(console, "FAILED the shell did what an app asked");
        }
    }
}
