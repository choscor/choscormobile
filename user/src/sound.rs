use crate::kernel::{Slot, call};
use choscormobile_kcore::system::{Message, Status};
pub use choscormobile_sound::tone::Tone;

pub const PLAY: u64 = 1;
pub const SILENCE: u64 = 2;
pub const IS_PLAYING: u64 = 3;

pub struct SpeakerService(pub Slot);

impl SpeakerService {
    pub fn play(&self, tone: Tone) -> bool {
        self.ask(PLAY, tone.number())
    }

    pub fn silence(&self) {
        self.ask(SILENCE, 0);
    }

    pub fn is_playing(&self) -> bool {
        self.ask(IS_PLAYING, 0)
    }

    fn ask(&self, request: u64, tone: u64) -> bool {
        let answer = call(self.0, Message([request, tone, 0, 0]));
        answer.status == Status::Completed && answer.message.0[0] == 1
    }
}
