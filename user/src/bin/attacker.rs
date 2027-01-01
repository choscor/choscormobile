#![no_std]
#![no_main]

use choscormobile_kcore::system::Message;
use choscormobile_user::attack::{Attack, CHECK_SCRATCH_IS_EMPTY, scratch_is_empty};
use choscormobile_user::kernel::{Slot, receive, reply, reply_and_receive};

const ORDERS: Slot = Slot(0);

choscormobile_user::program!(main);

fn main(argument: u64) {
    let Some(attack) = Attack::from_number(argument) else {
        return;
    };
    let order = receive(ORDERS).message;
    if order.0[0] == CHECK_SCRATCH_IS_EMPTY {
        let empty = u64::from(scratch_is_empty());
        reply(Message([empty, 0, 0, 0]));
    } else {
        reply(Message::default());
        attack.carry_out();
    }
    receive(ORDERS);
    loop {
        reply_and_receive(ORDERS, Message::default());
    }
}
