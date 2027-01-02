#![no_std]
#![expect(clippy::float_arithmetic)]

extern crate alloc;

mod address;
mod client;
mod counter;
mod desk;
mod wire;

pub use address::answer_at_home;
pub use client::{Client, Finished, Line};
pub use counter::{Counter, Window};
pub use desk::{Desk, MOST_UNPACKED, Moment, Order, Reply};
pub use wire::{FRESH, Request, WINDOW_BYTES, Words};
