#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod address;
mod answer;
mod chunks;
mod fetch;
mod question;
mod trackers;

pub use address::{Address, Refused};
pub use answer::{
    Answer, Damage, MOST_BODY_BYTES, MOST_BROWSED_BYTES, MOST_FIELDS, MOST_HEAD_BYTES, Reader,
};
pub use fetch::{Fetch, MOST_MOVES, Next, Problem};
pub use question::{MOST_QUESTION_BYTES, Method, Question, Unfit};
pub use trackers::{is_tracker, without_codes};
