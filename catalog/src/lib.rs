#![no_std]

extern crate alloc;

mod board;
mod catalog;
mod change;
mod file_name;
mod live;
mod name;

pub use board::{Board, MOST_PLACED};
pub use catalog::{App, Catalog, FIRST_INSTALLED, MOST_INSTALLED, Offer, Placed, Refusal, Spot};
pub use change::{Shelf, Stopped};
pub use file_name::{LONGEST_FILE_NAME, free_file_name, is_file_name};
pub use live::{Live, MOST_LIVE_APPS, MOST_LIVE_SET_BYTES};
pub use name::{LONGEST_NAME, is_name, looks_like};
