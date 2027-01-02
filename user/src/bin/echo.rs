#![no_std]
#![no_main]

use choscormobile_kcore::system::Message;
use choscormobile_user::clock::{ticks, ticks_per_second};
use choscormobile_user::echo::{
    ANSWER_LATE, COUNT_OF_SPINS, OPEN_SESSION, READ_SHARED_WORD, REPORT_ARGUMENT, REPORT_BADGE,
    SPIN_FOREVER,
};
use choscormobile_user::kernel::{
    Slot, create_send_right, drop_right, exit, receive, reply, reply_and_receive,
    reply_with_right_and_receive, wait_for_notice,
};
use choscormobile_user::layout::{SHARED_VIEW, SHARED_VIEW_BYTES};

const REQUESTS: Slot = Slot(0);

choscormobile_user::program!(main);

fn main(argument: u64) {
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
            Message([REPORT_ARGUMENT, ..]) => {
                reply_and_receive(REQUESTS, Message([argument, 0, 0, 0]))
            }
            Message([ANSWER_LATE, ..]) => {
                let status = wait_for_notice(REQUESTS, ticks() + ticks_per_second() / 50);
                reply_and_receive(REQUESTS, Message([status as u64, 0, 0, 0]))
            }
            Message([SPIN_FOREVER, ..]) => spin_forever(),
            message => reply_and_receive(REQUESTS, message),
        };
    }
}

fn spin_forever() -> ! {
    reply(Message::default());
    for count in 1_u64..=u64::MAX {
        unsafe { (COUNT_OF_SPINS as *mut u64).write_volatile(count) };
        core::hint::spin_loop();
    }
    exit()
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
