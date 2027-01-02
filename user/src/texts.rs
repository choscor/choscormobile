use crate::kernel::{Slot, call};
use choscormobile_kcore::system::{Message, Status};

pub const CLIENT: u64 = 1;
pub const SENDING: usize = 0;
pub const ARRIVING: usize = 2048;
pub const MOST_MODEM_OCTETS: usize = 256;
const STORE: u64 = 0;
const TEXTS: u64 = 1;
const MODEM_IS_SILENT: u64 = 2;

pub fn claim_texts_store(keeper: Slot) -> Option<Slot> {
    claim(keeper, [STORE; 4])
}

pub fn claim_texts(keeper: Slot, ticket: u64) -> Option<Slot> {
    claim(keeper, [ticket, TEXTS, 0, 0])
}

pub const fn wants_texts([_, wanted, ..]: [u64; 4]) -> bool {
    wanted == TEXTS
}

pub fn report_silent_modem(keeper: Slot) {
    call(keeper, Message([0, MODEM_IS_SILENT, 0, 0]));
}

pub const fn says_modem_is_silent([_, kind, ..]: [u64; 4]) -> bool {
    kind == MODEM_IS_SILENT
}

fn claim(keeper: Slot, words: [u64; 4]) -> Option<Slot> {
    let answer = call(keeper, Message(words));
    (answer.status == Status::Completed)
        .then(|| answer.right())
        .flatten()
}
