#![no_std]
#![no_main]

use choscormobile_user::drivers::button::drive;
use choscormobile_user::mutiny::{Target, rebel};

choscormobile_user::program!(main);

fn main(argument: u64) {
    rebel(Target::Button);
    drive(argument);
}
