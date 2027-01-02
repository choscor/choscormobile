use crate::kernel::{Slot, call};
use crate::shell::Ticket;
use choscormobile_kcore::system::{Message, Status};

pub const PIECE: &[u8] = b"update";

const UPDATE: u64 = 7;
const CLAIM: u64 = 0;
const REPORT: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Look = 0,
    Start = 1,
    Add = 2,
    Finish = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Idle = 0,
    Working = 1,
    Ready = 2,
    Done = 3,
    Refused = 4,
    Failed = 5,
}

impl Wish {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "look" => Self::Look,
            "start" => Self::Start,
            "add" => Self::Add,
            "finish" => Self::Finish,
            _ => return None,
        })
    }

    const fn from_number(number: u64) -> Option<Self> {
        Some(match number {
            0 => Self::Look,
            1 => Self::Start,
            2 => Self::Add,
            3 => Self::Finish,
            _ => return None,
        })
    }
}

impl Progress {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Working => "working",
            Self::Ready => "ready",
            Self::Done => "done",
            Self::Refused => "refused",
            Self::Failed => "failed",
        }
    }

    const fn from_number(number: u64) -> Option<Self> {
        Some(match number {
            0 => Self::Idle,
            1 => Self::Working,
            2 => Self::Ready,
            3 => Self::Done,
            4 => Self::Refused,
            5 => Self::Failed,
            _ => return None,
        })
    }
}

pub fn ask_to_update(keeper: Slot, ticket: Ticket, wish: Wish) -> Option<Progress> {
    let answer = call(keeper, Message([ticket.0, UPDATE, wish as u64, 0]));
    (answer.status == Status::Completed)
        .then_some(answer.message.0)
        .filter(|[is_known, ..]| *is_known == 1)
        .and_then(|[_, progress, ..]| Progress::from_number(progress))
}

pub const fn asked_to_update(message: [u64; 4]) -> Option<(Ticket, Option<Wish>)> {
    let [ticket, kind, wish, _] = message;
    if kind == UPDATE {
        Some((Ticket(ticket), Wish::from_number(wish)))
    } else {
        None
    }
}

pub const fn answer_about_update(progress: Option<Progress>) -> Message {
    match progress {
        Some(progress) => Message([1, progress as u64, 0, 0]),
        None => Message([0; 4]),
    }
}

pub fn claim_update_store(keeper: Slot) -> Option<Slot> {
    let answer = call(keeper, Message([CLAIM, 0, 0, 0]));
    (answer.status == Status::Completed)
        .then(|| answer.right())
        .flatten()
}

pub fn tell_progress(keeper: Slot, progress: Progress) -> Option<Wish> {
    let answer = call(keeper, Message([REPORT, progress as u64, 0, 0]));
    (answer.status == Status::Completed)
        .then(|| Wish::from_number(answer.message.0[0]))
        .flatten()
}

pub const fn told_progress([kind, progress, ..]: [u64; 4]) -> Option<Progress> {
    if kind == REPORT {
        Progress::from_number(progress)
    } else {
        None
    }
}
