use crate::kernel::{NoAnswer, Slot, ask_within};
use choscormobile_kcore::system::Message;

pub const TAKE_PRESSES: u64 = 1;
const PATIENCE_IN_SECONDS: u64 = 3;

pub struct ButtonService(pub Slot);

impl ButtonService {
    pub fn take_presses(&self) -> Result<u64, NoAnswer> {
        let request = Message([TAKE_PRESSES, 0, 0, 0]);
        ask_within(PATIENCE_IN_SECONDS, self.0, request).map(|answer| answer.0[0])
    }
}
