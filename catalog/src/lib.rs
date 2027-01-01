#![no_std]

extern crate alloc;

mod catalog;
mod name;

pub use catalog::{App, Catalog, FIRST_INSTALLED, MOST_INSTALLED, Offer, Refusal};
pub use name::{LONGEST_NAME, is_name, looks_like};
