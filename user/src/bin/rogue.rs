#![no_std]
#![no_main]

use choscormobile_kcore::system::Status;
use choscormobile_netcard::layout::SEND_LENGTHS;
use choscormobile_sound::layout::SAMPLE_PAGES;
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::dice::Dice;
use choscormobile_user::hostile::{WORDS_PER_PAGE, fill_window, message};
use choscormobile_user::kernel::{
    Slot, exit, notify, random_words, receive, receive_until, reply, start_device, wait_for_notice,
};
use choscormobile_user::layout::{NET_REQUESTS, SOUND_SAMPLES};

const REQUESTS: Slot = Slot(0);
const NETWORK: Slot = Slot(1);
const END_OF_TIME: u64 = u64::MAX;
const SECONDS_OF_SILENCE: u64 = 12;
const ATTACKS_BEFORE_THE_END: u64 = 20_000;
const ATTACKS_PER_LOOK_OF_THE_DEVICE: u64 = 4;
const WORDS_TO_REMEMBER: usize = 16;
const LENGTHS_OF_PACKETS: (usize, u64) = (NET_REQUESTS + SEND_LENGTHS, WORDS_PER_PAGE / 2);
const SAMPLES: (usize, u64) = (SOUND_SAMPLES, SAMPLE_PAGES as u64 * WORDS_PER_PAGE);

choscormobile_user::program!(main);

fn main(_: u64) {
    if ticks() < SECONDS_OF_SILENCE * ticks_per_second() {
        never_answer();
    }
    let Some([seed, ..]) = random_words() else {
        exit()
    };
    let mut dice = Dice::new(seed);
    let drives_network = notify(NETWORK) == Status::Completed;
    let window = if drives_network {
        LENGTHS_OF_PACKETS
    } else {
        SAMPLES
    };
    let mut known = [0; WORDS_TO_REMEMBER];
    for _ in 0..ATTACKS_BEFORE_THE_END {
        fill_window(&mut dice, &known, window);
        if dice.is_one_in(ATTACKS_PER_LOOK_OF_THE_DEVICE) {
            start_device();
        }
        if dice.is_one_in(4) {
            notify(NETWORK);
        }
        answer(&mut dice, &mut known);
    }
}

fn never_answer() -> ! {
    while receive(REQUESTS).status != Status::Completed {}
    loop {
        wait_for_notice(REQUESTS, END_OF_TIME);
    }
}

fn answer(dice: &mut Dice, known: &mut [u64; WORDS_TO_REMEMBER]) {
    let request = receive_until(REQUESTS, 1);
    if request.status != Status::Completed {
        return;
    }
    let [word, ..] = request.message.0;
    known[dice.place_below(WORDS_TO_REMEMBER)] = word;
    let mut answer = message(dice, known);
    if dice.is_one_in(2) {
        answer.0[0] = 1;
    }
    if !dice.is_one_in(8) {
        reply(answer);
    }
}
