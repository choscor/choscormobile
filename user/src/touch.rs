use crate::kernel::{NoAnswer, Slot, ask_within, call};
use choscormobile_kcore::system::{Message, Status};
pub use choscormobile_touch::fingers::{Phase, Touch};

pub const IS_PRESENT: u64 = 0;
pub const NEXT: u64 = 1;
const PATIENCE_IN_SECONDS: u64 = 3;

#[derive(Clone, Copy)]
pub struct TimedTouch {
    pub touch: Touch,
    pub milliseconds: u64,
}

impl TimedTouch {
    pub fn to_message(self) -> Message {
        let Touch {
            finger,
            phase,
            x,
            y,
        } = self.touch;
        Message([
            phase as u64,
            u64::from(finger),
            u64::from(x) << 32 | u64::from(y),
            self.milliseconds,
        ])
    }

    pub(crate) fn from_message(message: Message) -> Option<Self> {
        let [phase, finger, position, milliseconds] = message.0;
        let phase = [Phase::Down, Phase::Move, Phase::Up, Phase::Cancel]
            .into_iter()
            .find(|known| *known as u64 == phase)?;
        Some(Self {
            touch: Touch {
                finger: u8::try_from(finger).ok()?,
                phase,
                x: u32::try_from(position >> 32).ok()?,
                y: u32::try_from(position & 0xFFFF_FFFF).ok()?,
            },
            milliseconds,
        })
    }
}

pub struct TouchService(pub Slot);

impl TouchService {
    pub fn is_present(&self) -> bool {
        let answer = call(self.0, Message([IS_PRESENT, 0, 0, 0]));
        answer.status == Status::Completed && answer.message.0[0] == 1
    }

    pub fn next_touch(&self) -> Result<Option<TimedTouch>, NoAnswer> {
        ask_within(PATIENCE_IN_SECONDS, self.0, Message([NEXT, 0, 0, 0]))
            .map(TimedTouch::from_message)
    }
}
