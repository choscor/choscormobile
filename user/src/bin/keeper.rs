#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_shell::Outcome;
use choscormobile_user::kernel::{
    Received, Slot, drop_right, is_stopped, receive, reply, reply_with_right, restart,
};
use choscormobile_user::layout::STORE_WINDOW;
use choscormobile_user::shell::{APPS, KeeperService, Order, STORE_WINDOWS_IN_USE, Ticket};
use choscormobile_user::store::{Answer, StoreService};
use choscormobile_user::text::Console;
use core::fmt::Write as _;

const WAKES: Slot = Slot(0);
const SHELL: Slot = Slot(1);
const STORE: Slot = Slot(2);
const STORE_SUPERVISION: Slot = Slot(3);
const CONSOLE: Slot = Slot(4);

choscormobile_user::program!(main);

type Tickets = [Option<(Ticket, u8)>; APPS];

fn main(_: u64) {
    let shell = KeeperService(SHELL);
    let mut store = StoreService::new(STORE, STORE_WINDOW);
    let _ = store.lock();
    report(&shell, &store, state(&store));
    let mut tickets: Tickets = [None; APPS];
    loop {
        while let Some(order) = shell.next_order() {
            carry_out(order, &shell, &mut store, &mut tickets);
        }
        let request = receive(WAKES);
        match request.status {
            Status::Completed => answer(&request, &store, &mut tickets),
            Status::Denied => return,
            _ => {}
        }
    }
}

fn answer(request: &Received, store: &StoreService, tickets: &mut Tickets) {
    let right = claimed(request, tickets)
        .and_then(|(slot, app)| store.grant(u32::from(app) + 1, slot).ok());
    let Some(right) = right else {
        reply(Message::default());
        return;
    };
    reply_with_right(Message::default(), right);
    drop_right(right);
}

fn claimed(request: &Received, tickets: &mut Tickets) -> Option<(u8, u8)> {
    let slot = u8::try_from(request.badge.checked_sub(1)?).ok()?;
    let place = tickets.get_mut(usize::from(slot))?;
    let (_, app) = place.take_if(|(ticket, _)| ticket.0 == request.message.0[0])?;
    Some((slot, app))
}

fn carry_out(order: Order, shell: &KeeperService, store: &mut StoreService, tickets: &mut Tickets) {
    match order {
        Order::Create(passcode) => {
            let outcome = opened(store.create(passcode.bytes()));
            report(shell, store, outcome);
        }
        Order::Unlock(passcode) => {
            let outcome = opened(store.unlock(passcode.bytes()));
            report(shell, store, outcome);
        }
        Order::Lock => {
            let _ = store.lock();
        }
        Order::Check => report(shell, store, state(store)),
        Order::Grant { slot, app, ticket } => {
            if let Some(place) = tickets.get_mut(usize::from(slot)) {
                *place = Some((ticket, app));
                shell.is_ready(slot, ticket);
            }
        }
    }
}

fn report(shell: &KeeperService, store: &StoreService, outcome: Outcome) {
    let wrong_tries = store
        .wrong_tries()
        .map_or(u8::MAX, |wrong| u8::try_from(wrong).unwrap_or(u8::MAX));
    shell.report(outcome, wrong_tries);
}

fn opened(answer: Result<(), Answer>) -> Outcome {
    match answer {
        Ok(()) => Outcome::Opened,
        Err(Answer::WrongPasscode) => Outcome::Wrong,
        Err(problem) => outcome(problem),
    }
}

fn state(store: &StoreService) -> Outcome {
    let answer = match store.state() {
        Err(Answer::NoReply) if is_stopped(STORE_SUPERVISION) => {
            restart(STORE_SUPERVISION, STORE_WINDOWS_IN_USE);
            store.state()
        }
        answer => answer,
    };
    answer.map_or_else(outcome, |()| Outcome::Opened)
}

fn outcome(problem: Answer) -> Outcome {
    match problem {
        Answer::NoStore => Outcome::Missing,
        Answer::Locked | Answer::AlreadyExists => Outcome::Closed,
        problem => {
            let _ = writeln!(Console(CONSOLE), "the storage does not open: {problem:?}");
            Outcome::Failed
        }
    }
}
