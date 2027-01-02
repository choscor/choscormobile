use crate::kernel::{Slot, call_within};
use choscormobile_kcore::system::{Message, Status};
pub use choscormobile_sound::tone::Tone;

pub const PLAY: u64 = 1;
pub const SILENCE: u64 = 2;
pub const IS_PLAYING: u64 = 3;

const PATIENCE_IN_SECONDS: u64 = 2;

pub struct SpeakerService(pub Slot);

impl SpeakerService {
    pub fn play(&self, tone: Tone) -> Option<bool> {
        self.ask(PLAY, tone.number())
    }

    pub fn silence(&self) -> Option<bool> {
        self.ask(SILENCE, 0)
    }

    pub fn is_playing(&self) -> bool {
        self.ask(IS_PLAYING, 0) == Some(true)
    }

    fn ask(&self, request: u64, tone: u64) -> Option<bool> {
        let request = Message([request, tone, 0, 0]);
        let answer = call_within(PATIENCE_IN_SECONDS, self.0, request);
        let is_done = answer.status == Status::Completed && answer.message.0[0] == 1;
        (answer.status != Status::DeadlinePassed).then_some(is_done)
    }
}
