use crate::clock::{ticks, ticks_per_second};
use choscormobile_kcore::abi::KernelCall;
use choscormobile_kcore::system::{Message, ReceivedRight, Status};
use core::arch::asm;

const NO_DEADLINE: u64 = 0;

#[derive(Clone, Copy)]
pub struct Slot(pub u64);

#[derive(Clone, Copy)]
pub struct Received {
    pub status: Status,
    pub badge: u64,
    pub message: Message,
    pub right: ReceivedRight,
}

impl Received {
    pub fn right(&self) -> Option<Slot> {
        match self.right {
            ReceivedRight::InSlot(slot) => Some(Slot(u64::from(slot))),
            ReceivedRight::Nothing | ReceivedRight::NoFreeSlot => None,
        }
    }
}

pub fn call(endpoint: Slot, message: Message) -> Received {
    enter_kernel(KernelCall::Call as u64, endpoint.0, message)
}

pub fn call_within(seconds: u64, endpoint: Slot, message: Message) -> Received {
    call_until(ticks() + seconds * ticks_per_second(), endpoint, message)
}

pub fn call_until(deadline: u64, endpoint: Slot, message: Message) -> Received {
    enter(KernelCall::Call as u64, endpoint.0, message, 0, deadline)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoAnswer;

pub fn ask_within(seconds: u64, endpoint: Slot, message: Message) -> Result<Message, NoAnswer> {
    let answer = call_within(seconds, endpoint, message);
    if answer.status == Status::Completed {
        Ok(answer.message)
    } else {
        Err(NoAnswer)
    }
}

pub fn call_or_exit(seconds: u64, endpoint: Slot, message: Message) -> Received {
    let answer = call_within(seconds, endpoint, message);
    if answer.status == Status::DeadlinePassed {
        exit();
    }
    answer
}

pub fn receive(endpoint: Slot) -> Received {
    enter_kernel(KernelCall::Receive as u64, endpoint.0, Message::default())
}

pub fn receive_until(endpoint: Slot, deadline: u64) -> Received {
    enter(
        KernelCall::Receive as u64,
        endpoint.0,
        Message::default(),
        0,
        deadline,
    )
}

pub fn reply_and_receive(endpoint: Slot, message: Message) -> Received {
    enter_kernel(KernelCall::ReplyAndReceive as u64, endpoint.0, message)
}

pub fn reply(message: Message) -> Status {
    enter_kernel(KernelCall::Reply as u64, 0, message).status
}

pub fn reply_with_right(message: Message, right: Slot) -> Status {
    let number = KernelCall::Reply as u64;
    enter(number, 0, message, right.0 + 1, NO_DEADLINE).status
}

pub fn notify(endpoint: Slot) -> Status {
    enter_kernel(KernelCall::Notify as u64, endpoint.0, Message::default()).status
}

pub fn unix_time_ns() -> u64 {
    enter_kernel(KernelCall::UnixTime as u64, 0, Message::default())
        .message
        .0[0]
}

pub fn random_words() -> Option<[u64; 4]> {
    let answer = enter_kernel(KernelCall::Random as u64, 0, Message::default());
    (answer.status == Status::Completed).then_some(answer.message.0)
}

pub fn yield_now() {
    enter_kernel(KernelCall::Yield as u64, 0, Message::default());
}

pub fn map_memory(address: usize) -> Status {
    map_pages(address, 1).0
}

pub fn map_pages(address: usize, pages: u64) -> (Status, u64) {
    let message = Message([pages, 0, 0, 0]);
    let answer = enter_kernel(KernelCall::MapMemory as u64, address as u64, message);
    (answer.status, answer.message.0[0])
}

pub fn give_pages_back(address: usize, pages: u64) -> (Status, u64) {
    let message = Message([pages, 0, 0, 0]);
    let answer = enter_kernel(KernelCall::GiveMemoryBack as u64, address as u64, message);
    (answer.status, answer.message.0[0])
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

pub fn call_with_right(endpoint: Slot, message: Message, right: Slot) -> Received {
    enter(
        KernelCall::Call as u64,
        endpoint.0,
        message,
        right.0 + 1,
        NO_DEADLINE,
    )
}

pub fn reply_with_right_and_receive(endpoint: Slot, message: Message, right: Slot) -> Received {
    let number = KernelCall::ReplyAndReceive as u64;
    enter(number, endpoint.0, message, right.0 + 1, NO_DEADLINE)
}

pub fn create_send_right(endpoint: Slot, badge: u64) -> Option<Slot> {
    let message = Message([badge, 0, 0, 0]);
    enter_kernel(KernelCall::CreateSendRight as u64, endpoint.0, message).right()
}

pub fn drop_right(right: Slot) -> Status {
    enter_kernel(KernelCall::DropRight as u64, right.0, Message::default()).status
}

pub fn wait_for_stop(process: Slot) -> Status {
    enter_kernel(
        KernelCall::WaitForStop as u64,
        process.0,
        Message::default(),
    )
    .status
}

pub fn restart(process: Slot, argument: u64) -> Status {
    let message = Message([argument, 0, 0, 0]);
    enter_kernel(KernelCall::Restart as u64, process.0, message).status
}

pub fn freeze(process: Slot) -> Status {
    enter_kernel(KernelCall::Freeze as u64, process.0, Message::default()).status
}

pub fn thaw(process: Slot) -> Status {
    enter_kernel(KernelCall::Thaw as u64, process.0, Message::default()).status
}

pub fn stop(process: Slot) -> Status {
    enter_kernel(KernelCall::Stop as u64, process.0, Message::default()).status
}

pub fn is_stopped(process: Slot) -> bool {
    let answer = enter_kernel(KernelCall::IsStopped as u64, process.0, Message::default());
    answer.status == Status::Completed
}

pub fn wait_for_notice(endpoint: Slot, deadline: u64) -> Status {
    let number = KernelCall::WaitForNotice as u64;
    enter(number, endpoint.0, Message::default(), 0, deadline).status
}

pub fn start_device() -> Status {
    enter_kernel(KernelCall::StartDevice as u64, 0, Message::default()).status
}

pub fn enter_kernel(number: u64, first: u64, message: Message) -> Received {
    enter(number, first, message, 0, NO_DEADLINE)
}

pub fn enter(number: u64, first: u64, message: Message, attached: u64, deadline: u64) -> Received {
    let [mut word0, mut word1, mut word2, mut word3] = message.0;
    let status: u64;
    let badge: u64;
    let right: u64;
    unsafe {
        asm!(
            "svc #0",
            in("x8") number,
            inlateout("x0") first => status,
            inlateout("x1") word0 => badge,
            inlateout("x2") word1 => word0,
            inlateout("x3") word2 => word1,
            inlateout("x4") word3 => word2,
            inlateout("x5") attached => word3,
            inlateout("x6") deadline => right,
            options(nostack),
        );
    }
    Received {
        status: Status::from_number(status).unwrap_or(Status::UnknownCall),
        badge,
        message: Message([word0, word1, word2, word3]),
        right: ReceivedRight::from_number(right),
    }
}
