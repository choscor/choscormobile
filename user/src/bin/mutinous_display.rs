#![no_std]
#![no_main]

use choscormobile_user::drivers::display::drive;
use choscormobile_user::mutiny::{Target, rebel};

choscormobile_user::program!(main);

fn main(argument: u64) {
    rebel(Target::Display);
    drive(argument);
}
