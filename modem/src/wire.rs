use choscormobile_sms::line::{Arrival, Kept};
use choscormobile_sms::outbox::Answer;

const SUBMIT: u64 = 1;
const NEXT: u64 = 2;
const ACKNOWLEDGE: u64 = 3;
const NOTHING: u64 = 0;
const ACCEPTED: u64 = 1;
const TRY_LATER: u64 = 2;
const REFUSED: u64 = 3;
const ARRIVED: u64 = 4;

type Words = [u64; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Submit { length: usize },
    Next,
    Acknowledge(Arrival, Kept),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Answered(Answer),
    Arrived { arrival: Arrival, length: usize },
}

impl Request {
    pub fn to_words(self) -> Words {
        match self {
            Self::Submit { length } => [SUBMIT, length as u64, 0],
            Self::Next => [NEXT, 0, 0],
            Self::Acknowledge(Arrival(arrival), outcome) => {
                [ACKNOWLEDGE, arrival.into(), u64::from(outcome == Kept::Yes)]
            }
        }
    }

    pub fn from_words([kind, first, second]: Words) -> Option<Self> {
        Some(match kind {
            SUBMIT => Self::Submit {
                length: usize::try_from(first).ok()?,
            },
            NEXT => Self::Next,
            ACKNOWLEDGE => {
                let outcome = if second == 1 { Kept::Yes } else { Kept::NoRoom };
                Self::Acknowledge(Arrival(u32::try_from(first).ok()?), outcome)
            }
            _ => return None,
        })
    }
}

impl News {
    pub fn to_words(news: Option<Self>) -> Words {
        match news {
            None => [NOTHING, 0, 0],
            Some(Self::Answered(Answer::Accepted { reference })) => [ACCEPTED, reference.into(), 0],
            Some(Self::Answered(Answer::TryLater)) => [TRY_LATER, 0, 0],
            Some(Self::Answered(Answer::Refused)) => [REFUSED, 0, 0],
            Some(Self::Arrived {
                arrival: Arrival(arrival),
                length,
            }) => [ARRIVED, arrival.into(), length as u64],
        }
    }

    pub fn from_words([kind, first, second]: Words) -> Option<Self> {
        Some(match kind {
            ACCEPTED => Self::Answered(Answer::Accepted {
                reference: u8::try_from(first).ok()?,
            }),
            TRY_LATER => Self::Answered(Answer::TryLater),
            REFUSED => Self::Answered(Answer::Refused),
            ARRIVED => Self::Arrived {
                arrival: Arrival(u32::try_from(first).ok()?),
                length: usize::try_from(second).ok()?,
            },
            _ => return None,
        })
    }
}
