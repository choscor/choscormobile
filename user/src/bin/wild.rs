#![no_std]
#![no_main]

use choscormobile_kcore::abi::KernelCall;
use choscormobile_kcore::system::Message;
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::dice::Dice;
use choscormobile_user::kernel::enter;
use choscormobile_user::layout::MEMORY_BROKE;
use choscormobile_user::pages::KnownPages;

const SLOTS_IN_USE: u64 = 12;
const SLOTS_AND_BEYOND: u64 = 80;
const ADDRESSES: [u64; 12] = [
    0,
    1,
    0x40_0000,
    0x4020_0000,
    0x5000_0000,
    0x5000_1000,
    0x5FFF_F000,
    0x6FFF_F000,
    0x3F_FFFF_F000,
    0x40_0000_0000,
    0xFFFF_FF80_4020_0000,
    u64::MAX,
];

choscormobile_user::program!(main);

fn main(argument: u64) {
    let mut dice = Dice::new(argument);
    let mut pages = KnownPages::NONE;
    loop {
        if dice.is_one_in(10) && !pages.try_something(&mut dice) {
            unsafe { (MEMORY_BROKE as *mut u64).write_volatile(0) };
        }
        if dice.is_one_in(200) {
            touch_memory(&mut dice);
        }
        if dice.is_one_in(100) {
            stay_busy(&mut dice);
        }
        let number = call_number(&mut dice);
        let first = first_argument(&mut dice, number);
        let message = Message([(); 4].map(|()| word(&mut dice)));
        let is_call = number == KernelCall::Call as u64;
        let attached = if dice.is_one_in(if is_call { 10 } else { 2 }) {
            slot(&mut dice) + 1
        } else {
            0
        };
        let deadline = deadline(&mut dice);
        enter(number, first, message, attached, deadline);
    }
}

fn call_number(dice: &mut Dice) -> u64 {
    if dice.is_one_in(50) {
        return dice.word();
    }
    let number = dice.pick(&KernelCall::ALL);
    if number == KernelCall::Exit && !dice.is_one_in(20) {
        KernelCall::Call as u64
    } else {
        number as u64
    }
}

fn first_argument(dice: &mut Dice, number: u64) -> u64 {
    if [KernelCall::MapMemory, KernelCall::GiveMemoryBack]
        .map(|call| call as u64)
        .contains(&number)
    {
        dice.pick(&ADDRESSES)
    } else {
        slot(dice)
    }
}

const fn slot(dice: &mut Dice) -> u64 {
    match dice.below(20) {
        0 => dice.word(),
        1 | 2 => dice.below(SLOTS_AND_BEYOND),
        _ => dice.below(SLOTS_IN_USE),
    }
}

fn word(dice: &mut Dice) -> u64 {
    match dice.below(8) {
        0 => dice.word(),
        1 => dice.pick(&ADDRESSES),
        2 => u64::MAX,
        _ => dice.below(8),
    }
}

fn deadline(dice: &mut Dice) -> u64 {
    match dice.below(10) {
        0 => 0,
        1 => dice.word(),
        2 => dice.below(8),
        _ => ticks() + dice.below(ticks_per_second() / 2000),
    }
}

fn touch_memory(dice: &mut Dice) {
    let address = dice.pick(&ADDRESSES) as *mut u64;
    unsafe {
        if dice.is_one_in(2) {
            address.write_volatile(0);
        } else {
            address.read_volatile();
        }
    }
}

fn stay_busy(dice: &mut Dice) {
    let end = ticks() + dice.below(ticks_per_second() / 100);
    while ticks() < end {
        core::hint::spin_loop();
    }
}
