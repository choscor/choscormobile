use choscormobile_kcore::abi::KernelCall;
use choscormobile_kcore::system::{Message, Status};
use core::arch::asm;

#[derive(Clone, Copy)]
pub struct Slot(pub u64);

#[derive(Clone, Copy)]
pub struct Received {
    pub status: Status,
    pub badge: u64,
    pub message: Message,
}

pub fn call(endpoint: Slot, message: Message) -> Received {
    enter_kernel(KernelCall::Call as u64, endpoint.0, message)
}

pub fn receive(endpoint: Slot) -> Received {
    enter_kernel(KernelCall::Receive as u64, endpoint.0, Message::default())
}

pub fn reply_and_receive(endpoint: Slot, message: Message) -> Received {
    enter_kernel(KernelCall::ReplyAndReceive as u64, endpoint.0, message)
}

pub fn reply(message: Message) -> Status {
    enter_kernel(KernelCall::Reply as u64, 0, message).status
}

pub fn yield_now() {
    enter_kernel(KernelCall::Yield as u64, 0, Message::default());
}

pub fn map_memory(address: usize) -> Status {
    enter_kernel(
        KernelCall::MapMemory as u64,
        address as u64,
        Message::default(),
    )
    .status
}

pub fn power_off(authority: Slot, every_check_passed: bool) -> Status {
    let message = Message([u64::from(every_check_passed), 0, 0, 0]);
    enter_kernel(KernelCall::PowerOff as u64, authority.0, message).status
}

pub fn exit() -> ! {
    loop {
        enter_kernel(KernelCall::Exit as u64, 0, Message::default());
    }
}

pub fn enter_kernel(number: u64, first: u64, message: Message) -> Received {
    let [mut word0, mut word1, mut word2, mut word3] = message.0;
    let status: u64;
    let badge: u64;
    unsafe {
        asm!(
            "svc #0",
            in("x8") number,
            inlateout("x0") first => status,
            inlateout("x1") word0 => badge,
            inlateout("x2") word1 => word0,
            inlateout("x3") word2 => word1,
            inlateout("x4") word3 => word2,
            lateout("x5") word3,
            options(nostack),
        );
    }
    Received {
        status: Status::from_number(status).unwrap_or(Status::UnknownCall),
        badge,
        message: Message([word0, word1, word2, word3]),
    }
}
