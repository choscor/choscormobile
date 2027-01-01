#![no_std]
#![no_main]

use choscormobile_kcore::system::Message;
use choscormobile_user::echo::{OPEN_SESSION, REPORT_BADGE};
use choscormobile_user::kernel::{
    Slot, create_send_right, drop_right, receive, reply_and_receive, reply_with_right_and_receive,
};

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
            message => reply_and_receive(REQUESTS, message),
        };
    }
}

fn open_session(badge: u64) -> choscormobile_user::kernel::Received {
    let Some(session) = create_send_right(REQUESTS, badge) else {
        return reply_and_receive(REQUESTS, Message::default());
    };
    let next = reply_with_right_and_receive(REQUESTS, Message::default(), session);
    drop_right(session);
    next
}
