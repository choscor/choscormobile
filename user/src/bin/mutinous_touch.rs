#![no_std]
#![no_main]

use choscormobile_user::drivers::touch::drive;
use choscormobile_user::mutiny::{Target, rebel};

choscormobile_user::program!(main);

fn main(argument: u64) {
    rebel(Target::Touch);
    drive(argument);
}
