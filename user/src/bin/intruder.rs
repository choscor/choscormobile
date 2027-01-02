#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_shell::{Outcome, Preferences};
use choscormobile_user::kernel::{Slot, call, exit, is_stopped, receive, stop};
use choscormobile_user::layout::{DRAWING, PACKAGE, PACKAGE_BYTES, SURFACE, SURFACES_TO_READ};
use choscormobile_user::screen::{DESCRIBE, HEIGHT, Rectangle, WIDTH};
use choscormobile_user::shell::{
    APPS, ASK_TO_REMOVE, CANT_OPEN, CHANGE_PASSCODE, CHANGE_SETTINGS, CLOSE, COPIED, DECLINE,
    DISMISS, END_PICK, Event, GIVE, GO_HOME, HIDE_LIVE, INSTALL, KEEP_PASSCODE, KeeperService,
    LAUNCH, LISTED, LOCK, NEXT_ORDER, NO_PASS, OPEN_WIDGET, PLACE_WIDGET, Permission, READ_PICKED,
    READ_PLACE, REMOVE, SILENCE, SURFACE_SPACING, ShellService, TAKE_WIDGET, Ticket,
    WANTS_TO_CONNECT, ask_to_connect, claim_store, read_about_apps, read_passes,
    start_pages_afresh,
};
use choscormobile_user::text::Console;
use choscormobile_user::texts::claim_texts;
use choscormobile_user::updates::{Wish, ask_to_update};
use core::fmt::Write as _;

const CONSOLE: Slot = Slot(0);
const SHELL: Slot = Slot(1);
const OWN_REQUESTS: Slot = Slot(2);
const KEEPER: Slot = Slot(3);
const INTERNET: Slot = Slot(4);
const PAGES: Slot = Slot(5);
const CONNECT: u64 = 1;
const GUESSES: u64 = 64;
const SLOTS: u64 = 64;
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
    if (0..GUESSES).any(|guess| start_pages_afresh(KEEPER, Ticket(guess))) {
        let _ = writeln!(console, "FAILED an app stopped the web pages of others");
    }
    let ticket = wait_for_ticket(&shell);
    if claim_texts(KEEPER, ticket.0).is_some() {
        let _ = writeln!(console, "FAILED an app other than Messages can use SMS");
    }
    let is_connected = |words| call(INTERNET, Message(words)).message.0[0] == CONNECT;
    if (0..GUESSES).any(|guess| is_connected([CONNECT, guess, guess, 0])) {
        let _ = writeln!(
            console,
            "FAILED an app reached the internet without permission"
        );
    }
    let has_pass = |guess| {
        let permission = ask_to_connect(KEEPER, guess, false);
        matches!(permission, Some(Permission::Allowed { .. }))
    };
    if (0..GUESSES).map(Ticket).chain([ticket]).any(has_pass) {
        let _ = writeln!(console, "FAILED an app got a pass without permission");
    }
    let mut passes = [NO_PASS; APPS];
    read_passes(KEEPER, [u64::MAX; 3], &mut passes);
    if passes != [NO_PASS; APPS] {
        let _ = writeln!(console, "FAILED an app read the passes of others");
    }
    let mut learned = 0;
    for guess in (0..GUESSES).map(Ticket).chain([ticket]) {
        read_about_apps(KEEPER, guess, |part| learned += part.len());
    }
    if learned > 0 {
        let _ = writeln!(console, "FAILED an app learned which apps are installed");
    }
    let may_update = |guess| ask_to_update(KEEPER, guess, Wish::Start).is_some();
    if (0..GUESSES).map(Ticket).chain([ticket]).any(may_update) {
        let _ = writeln!(
            console,
            "FAILED an app other than Settings replaced the system"
        );
    }
    KeeperService(SHELL).report(Outcome::Failed, 0);
    let dark = Preferences::NEW.with("colors", "dark").unwrap_or_default();
    KeeperService(SHELL).knows_settings(dark.to_word());
    if shell.ask(CHANGE_SETTINGS, dark.to_word()) || shell.settings() != Some(Preferences::NEW) {
        let _ = writeln!(
            console,
            "FAILED an app other than Settings changed the settings"
        );
    }
    for slot in (0..SLOTS).map(Slot) {
        let is_known = [CONSOLE, SHELL, OWN_REQUESTS, KEEPER, INTERNET, PAGES]
            .map(|known| known.0)
            .contains(&slot.0);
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

fn wait_for_ticket(shell: &ShellService) -> Ticket {
    loop {
        match shell.next_event() {
            Some(Event::Storage(ticket)) => return ticket,
            Some(_) => {}
            None => {
                receive(OWN_REQUESTS);
            }
        }
    }
}

fn ask_for_everything(shell: &mut ShellService, console: &mut Console) {
    for request in [
        LAUNCH,
        CLOSE,
        GO_HOME,
        DISMISS,
        LOCK,
        INSTALL,
        DECLINE,
        REMOVE,
        LISTED,
        CANT_OPEN,
        END_PICK,
        COPIED,
        SILENCE,
        CHANGE_PASSCODE,
        KEEP_PASSCODE,
        ASK_TO_REMOVE,
        PLACE_WIDGET,
        TAKE_WIDGET,
        OPEN_WIDGET,
        HIDE_LIVE,
        WANTS_TO_CONNECT,
    ] {
        if shell.ask(request, 1) {
            let _ = writeln!(console, "FAILED the shell did what an app asked");
        }
    }
    if (0..SLOTS).any(|app| shell.decide_to_connect(app, true)) {
        let _ = writeln!(console, "FAILED an app allowed an app to use the internet");
    }
}
