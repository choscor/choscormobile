use crate::clock::{ticks, ticks_per_second};
use crate::dice::Dice;
use crate::hostile::{WORDS_PER_PAGE, fill_window, message};
use crate::kernel::{
    Slot, exit, notify, random_words, receive, receive_until, reply, wait_for_notice,
};
use crate::layout::{SCREEN_PIXELS, TOUCH_RECYCLED};
use crate::screen::{HEIGHT, WIDTH};
use choscormobile_kcore::system::Status;

const REQUESTS: Slot = Slot(0);
const OWNER: Slot = Slot(1);
const END_OF_TIME: u64 = u64::MAX;
const SILENT_UNTIL: u64 = 10;
const HOSTILE_UNTIL: u64 = 30;
const ATTACKS_PER_SECOND: u64 = 1_000;
const WORDS_TO_REMEMBER: usize = 16;
const WORDS_OF_THE_SCREEN: u64 = (WIDTH * HEIGHT / 2) as u64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Button,
    Display,
    Disk,
    Touch,
}

impl Target {
    const fn window(self) -> Option<(usize, u64)> {
        match self {
            Self::Button | Self::Disk => None,
            Self::Display => Some((SCREEN_PIXELS, WORDS_OF_THE_SCREEN)),
            Self::Touch => Some((TOUCH_RECYCLED, WORDS_PER_PAGE)),
        }
    }
}

pub fn rebel(target: Target) {
    let seconds = ticks() / ticks_per_second();
    if seconds < SILENT_UNTIL {
        never_answer();
    }
    if seconds < HOSTILE_UNTIL {
        attack(target);
        exit();
    }
}

fn never_answer() -> ! {
    while receive(REQUESTS).status != Status::Completed {}
    loop {
        wait_for_notice(REQUESTS, END_OF_TIME);
    }
}

fn attack(target: Target) {
    let Some([seed, ..]) = random_words() else {
        return;
    };
    let mut dice = Dice::new(seed);
    let mut known = [0; WORDS_TO_REMEMBER];
    while ticks() < HOSTILE_UNTIL * ticks_per_second() {
        if let Some(window) = target.window() {
            fill_window(&mut dice, &known, window);
        }
        if matches!(target, Target::Button | Target::Touch) {
            notify(OWNER);
        }
        let request = receive_until(REQUESTS, ticks() + ticks_per_second() / ATTACKS_PER_SECOND);
        if request.status == Status::Completed {
            known[dice.place_below(WORDS_TO_REMEMBER)] = request.message.0[0];
            let mut answer = message(&mut dice, &known);
            if dice.is_one_in(2) {
                answer.0[0] = dice.below(4);
            }
            reply(answer);
        }
    }
}
