#![no_std]

mod area;
mod compose;
mod guard;
mod light;
mod motion;
mod report;
mod shell;

pub use area::{Area, Edges};
pub use guard::{Attempt, FREE_TRIES, Guard, Key, LONGEST_PASSCODE, Outcome, is_passcode};
pub use light::{Light, WAIT_FOR_TOUCH};
pub use report::Report;
pub use shell::{
    AppId, CONTACTS, Effect, Phase, Request, Shell, Slot, Surface, Touch, Trouble, View,
    WAIT_FOR_ANSWER,
};
