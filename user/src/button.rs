use crate::kernel::{Slot, call};
use choscormobile_kcore::system::{Message, Status};

pub const TAKE_PRESSES: u64 = 0;

pub struct ButtonService(pub Slot);

impl ButtonService {
    pub fn take_presses(&self) -> u64 {
        let answer = call(self.0, Message([TAKE_PRESSES, 0, 0, 0]));
        match answer.status {
            Status::Completed => answer.message.0[0],
            _ => 0,
        }
    }
}
