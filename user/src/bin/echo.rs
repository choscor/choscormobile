#![no_std]
#![no_main]

use choscormobile_kcore::system::Message;
use choscormobile_user::echo::{OPEN_SESSION, READ_SHARED_WORD, REPORT_BADGE};
use choscormobile_user::kernel::{
    Slot, create_send_right, drop_right, receive, reply_and_receive, reply_with_right_and_receive,
};
use choscormobile_user::layout::{SHARED_VIEW, SHARED_VIEW_BYTES};

const REQUESTS: Slot = Slot(0);

choscormobile_user::program!(main);

fn main(_: u64) {
    let mut request = receive(REQUESTS);
    loop {
        request = match request.message {
            Message([OPEN_SESSION, badge, ..]) => open_session(badge),
            Message([REPORT_BADGE, ..]) => {
                reply_and_receive(REQUESTS, Message([request.badge, 0, 0, 0]))
            }
            Message([READ_SHARED_WORD, offset, ..]) => {
                reply_and_receive(REQUESTS, Message([shared_word(offset), 0, 0, 0]))
            }
            message => reply_and_receive(REQUESTS, message),
        };
    }
}

fn shared_word(offset: u64) -> u64 {
    let last = SHARED_VIEW_BYTES - 8;
    let offset = usize::try_from(offset).map_or(last, |offset| offset.min(last) & !7);
    unsafe { ((SHARED_VIEW + offset) as *const u64).read_volatile() }
}

fn open_session(badge: u64) -> choscormobile_user::kernel::Received {
    let Some(session) = create_send_right(REQUESTS, badge) else {
        return reply_and_receive(REQUESTS, Message::default());
    };
    let next = reply_with_right_and_receive(REQUESTS, Message::default(), session);
    drop_right(session);
    next
}
