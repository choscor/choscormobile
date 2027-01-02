#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_user::dice::Dice;
use choscormobile_user::hostile::{WORDS_PER_PAGE, fill_window, message};
use choscormobile_user::kernel::{
    Received, Slot, call, call_with_right, drop_right, exit, random_words, receive, receive_until,
    reply,
};
use choscormobile_user::layout::{STORE_WINDOW, WINDOW_OF_INTERNET, WINDOW_OF_PAGES};
use choscormobile_user::shared::Shared;
use choscormobile_user::shell::{
    CLOSE, Event, GO_HOME, MAKE_ROOM, Permission, ShellService, Ticket, ask_to_connect,
    asked_to_connect,
};
use choscormobile_user::text::Console;
use core::fmt::Write as _;

const CONSOLE: Slot = Slot(0);
const SHELL: Slot = Slot(1);
const OWN_REQUESTS: Slot = Slot(2);
const KEEPER: Slot = Slot(3);
const INTERNET: Slot = Slot(4);
const PAGES: Slot = Slot(5);
const WORDS_TO_REMEMBER: usize = 32;
const PLACE_OF_TICKET: usize = WORDS_TO_REMEMBER - 1;
const PLACE_OF_PASS: usize = PLACE_OF_TICKET - 1;
const NO_SUCH_HOST: &[u8] = b"a.invalid";
const SERVICES: usize = 6;
const FIRST_CLAIMED: usize = 4;
const REQUESTS_BETWEEN_REPORTS: u64 = 10_000;
const REQUESTS_BETWEEN_PASSES: u64 = 500;
const WINDOWS: [(usize, u64); 3] = [
    (STORE_WINDOW, 16 * WORDS_PER_PAGE),
    (WINDOW_OF_INTERNET, 4 * WORDS_PER_PAGE),
    (WINDOW_OF_PAGES, 33 * WORDS_PER_PAGE),
];

choscormobile_user::program!(main);

struct Raider {
    dice: Dice,
    known: [u64; WORDS_TO_REMEMBER],
    services: [Option<Slot>; SERVICES],
    answered: [u64; SERVICES],
}

fn main(_: u64) {
    let mut console = Console(CONSOLE);
    let Some([seed, ..]) = random_words() else {
        exit()
    };
    let _ = writeln!(console, "raider {seed} is open");
    let mut raider = Raider {
        dice: Dice::new(seed),
        known: [0; WORDS_TO_REMEMBER],
        services: [
            Some(SHELL),
            Some(KEEPER),
            Some(INTERNET),
            Some(PAGES),
            None,
            None,
        ],
        answered: [0; SERVICES],
    };
    while !raider.was_touched() {
        receive(OWN_REQUESTS);
    }
    let _ = writeln!(console, "raider {seed} attacks");
    raider.ask_for_internet(true);
    for number in 1..=u64::MAX {
        raider.attack(number);
        if number.is_multiple_of(REQUESTS_BETWEEN_REPORTS) {
            let answered = raider.answered;
            let _ = writeln!(console, "raider {seed} sent {number}, answers {answered:?}");
        }
    }
}

impl Raider {
    fn was_touched(&mut self) -> bool {
        while let Some(event) = self.take_event() {
            if let Event::Touch(_) = event {
                return true;
            }
        }
        false
    }

    fn take_event(&mut self) -> Option<Event> {
        let event = ShellService(SHELL).next_event();
        if let Some(Event::Storage(ticket)) = event {
            self.known[PLACE_OF_TICKET] = ticket.0;
        }
        event
    }

    fn ask_for_internet(&mut self, asks_person: bool) {
        let ticket = Ticket(self.known[PLACE_OF_TICKET]);
        let permission = ask_to_connect(KEEPER, ticket, asks_person);
        self.keep_pass(permission);
    }

    fn keep_pass(&mut self, permission: Option<Permission>) {
        if let Some(Permission::Allowed { pass }) = permission {
            if self.known[PLACE_OF_PASS] == 0 {
                let _ = writeln!(Console(CONSOLE), "a raider may use the internet");
            }
            self.known[PLACE_OF_PASS] = pass;
        }
    }

    fn attack(&mut self, number: u64) {
        if number.is_multiple_of(8) {
            self.take_event();
        }
        if self.known[PLACE_OF_PASS] == 0 && number.is_multiple_of(REQUESTS_BETWEEN_PASSES) {
            self.ask_for_internet(false);
        }
        if self.dice.is_one_in(16) {
            fill_windows(&mut self.dice, &self.known);
        }
        if self.dice.is_one_in(64) && receive_until(OWN_REQUESTS, 1).status == Status::Completed {
            reply(message(&mut self.dice, &self.known));
        }
        let place = self.dice.place_below(SERVICES);
        let Some(service) = self.services[place] else {
            return;
        };
        let mut request = message(&mut self.dice, &self.known);
        if service.0 == SHELL.0 && [CLOSE, GO_HOME, MAKE_ROOM].contains(&request.0[0]) {
            return;
        }
        if service.0 == KEEPER.0 && !self.dice.is_one_in(4) {
            request.0[0] = self.known[PLACE_OF_TICKET];
        }
        let asks_for_pass = service.0 == KEEPER.0 && asked_to_connect(request.0).is_some();
        if asks_for_pass && !self.dice.is_one_in(50) {
            return;
        }
        if service.0 == INTERNET.0 && !self.dice.is_one_in(4) {
            request.0[3] = self.known[PLACE_OF_PASS];
        }
        let answer = if self.dice.is_one_in(40) {
            call_with_right(service, request, Slot(self.dice.below(8)))
        } else {
            call(service, request)
        };
        if asks_for_pass {
            self.keep_pass(Permission::from_message(answer.message));
        }
        self.learn(place, &answer);
    }

    fn learn(&mut self, place: usize, answer: &Received) {
        let right = answer.right();
        if right.is_some() || answer.message != Message::default() {
            self.answered[place] += 1;
        }
        for word in answer.message.0.into_iter().filter(|word| *word > 1) {
            let place = self.dice.place_below(PLACE_OF_PASS);
            self.known[place] = word;
        }
        if let Some(right) = right {
            let place = FIRST_CLAIMED + self.dice.place_below(SERVICES - FIRST_CLAIMED);
            if let Some(old) = self.services[place].replace(right) {
                drop_right(old);
            }
        }
    }
}

fn fill_windows(dice: &mut Dice, known: &[u64]) {
    if dice.is_one_in(4) {
        Shared::new(WINDOW_OF_INTERNET, NO_SUCH_HOST.len()).store(0, NO_SUCH_HOST);
    } else {
        let window = dice.pick(&WINDOWS);
        fill_window(dice, known, window);
    }
}
