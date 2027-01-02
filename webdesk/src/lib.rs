#![no_std]
#![expect(clippy::float_arithmetic)]

extern crate alloc;

mod client;
mod counter;
mod desk;
mod wire;

pub use client::{Client, Finished, Line};
pub use counter::{Counter, Window};
pub use desk::{Desk, MOST_UNPACKED, Order, Reply};
pub use wire::{FRESH, Request, WINDOW_BYTES, Words};
