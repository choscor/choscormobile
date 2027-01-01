#![no_std]
#![no_main]

use choscormobile_kcore::system::Message;
use choscormobile_user::attack::Attack;
use choscormobile_user::kernel::{Slot, receive, reply, reply_and_receive};

const ORDERS: Slot = Slot(0);

choscormobile_user::program!(main);

fn main(argument: u64) {
    let Some(attack) = Attack::from_number(argument) else {
        return;
    };
    receive(ORDERS);
    reply(Message::default());
    attack.carry_out();
    receive(ORDERS);
    loop {
        reply_and_receive(ORDERS, Message::default());
    }
}
