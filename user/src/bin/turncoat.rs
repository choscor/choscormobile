#![no_std]
#![no_main]

use choscormobile_kcore::system::{Message, Status};
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::dice::Dice;
use choscormobile_user::hostile::{WORDS_PER_PAGE, fill_window, message};
use choscormobile_user::kernel::{
    Slot, call, call_with_right, drop_right, exit, notify, random_words, receive_until, reply,
};
use choscormobile_user::layout::{
    MODEM_PAGE, NET_TO_SEND, STORE_WINDOW, TO_NETWORK, WINDOWS_OF_INTERNET, WINDOWS_OF_PAGES,
};

const REQUESTS: Slot = Slot(0);
const WORDS_TO_REMEMBER: usize = 16;
const SECONDS_OF_PEACE: u64 = 12;
const ATTACKS_BEFORE_THE_END: u64 = 20_000;
const MODEM: (usize, u64) = (MODEM_PAGE, WORDS_PER_PAGE);
const LINES: (usize, u64) = (TO_NETWORK, 8 * WORDS_PER_PAGE);

struct Role {
    services: &'static [Slot],
    serves: &'static [Slot],
    windows: &'static [(usize, u64)],
}

const ROLES: [Role; 5] = [
    Role {
        services: &[],
        serves: &[Slot(1)],
        windows: &[MODEM],
    },
    Role {
        services: &[Slot(1), Slot(2), Slot(3)],
        serves: &[],
        windows: &[MODEM, (STORE_WINDOW, 16 * WORDS_PER_PAGE)],
    },
    Role {
        services: &[Slot(1)],
        serves: &[Slot(2)],
        windows: &[LINES, (NET_TO_SEND, 4 * WORDS_PER_PAGE)],
    },
    Role {
        services: &[Slot(1), Slot(10)],
        serves: &[Slot(2), Slot(3), Slot(4), Slot(5), Slot(6), Slot(7)],
        windows: &[LINES, (WINDOWS_OF_INTERNET, 32 * WORDS_PER_PAGE)],
    },
    Role {
        services: &[],
        serves: &[Slot(1), Slot(2), Slot(3), Slot(4), Slot(5), Slot(6)],
        windows: &[(WINDOWS_OF_PAGES, 198 * WORDS_PER_PAGE)],
    },
];

choscormobile_user::program!(main);

fn main(_: u64) {
    let Some([seed, ..]) = random_words() else {
        exit()
    };
    let role = role();
    let mut dice = Dice::new(seed);
    let mut known = [0; WORDS_TO_REMEMBER];
    let begins_at = SECONDS_OF_PEACE * ticks_per_second();
    while ticks() < begins_at {
        if receive_until(REQUESTS, begins_at).status == Status::Completed {
            reply(Message::default());
        }
    }
    for _ in 0..ATTACKS_BEFORE_THE_END {
        attack(role, &mut dice, &mut known);
    }
}

fn role() -> &'static Role {
    let has = |slot| notify(Slot(slot)) == Status::Completed;
    &ROLES[if has(10) {
        3
    } else if has(6) {
        4
    } else if has(3) {
        1
    } else if has(2) {
        2
    } else {
        0
    }]
}

fn attack(role: &Role, dice: &mut Dice, known: &mut [u64; WORDS_TO_REMEMBER]) {
    if dice.is_one_in(8) {
        let window = dice.pick(role.windows);
        fill_window(dice, known, window);
    }
    if !role.serves.is_empty() && dice.is_one_in(4) {
        notify(dice.pick(role.serves));
    }
    if dice.is_one_in(16) {
        serve(dice, known, 1);
    }
    if role.services.is_empty() {
        serve(dice, known, ticks() + ticks_per_second() / 10_000);
        return;
    }
    let service = dice.pick(role.services);
    let request = message(dice, known);
    let answer = if dice.is_one_in(20) {
        call_with_right(service, request, Slot(dice.below(12)))
    } else {
        call(service, request)
    };
    for word in answer.message.0.into_iter().filter(|word| *word > 1) {
        known[dice.place_below(WORDS_TO_REMEMBER)] = word;
    }
    if let Some(right) = answer.right() {
        call(right, message(dice, known));
        drop_right(right);
    }
}

fn serve(dice: &mut Dice, known: &mut [u64; WORDS_TO_REMEMBER], until: u64) {
    let request = receive_until(REQUESTS, until);
    if request.status != Status::Completed {
        return;
    }
    let [word, ..] = request.message.0;
    known[dice.place_below(WORDS_TO_REMEMBER)] = word;
    if dice.is_one_in(8) {
        return;
    }
    reply(message(dice, known));
}
