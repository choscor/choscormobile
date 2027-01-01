#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum KernelCall {
    Call = 0,
    Receive = 1,
    Reply = 2,
    ReplyAndReceive = 3,
    Yield = 4,
    Exit = 5,
    MapMemory = 6,
    PowerOff = 7,
    CreateSendRight = 8,
    DropRight = 9,
    WaitForStop = 10,
    Restart = 11,
}

impl KernelCall {
    pub const ALL: [Self; 12] = [
        Self::Call,
        Self::Receive,
        Self::Reply,
        Self::ReplyAndReceive,
        Self::Yield,
        Self::Exit,
        Self::MapMemory,
        Self::PowerOff,
        Self::CreateSendRight,
        Self::DropRight,
        Self::WaitForStop,
        Self::Restart,
    ];

    pub fn from_number(number: u64) -> Option<Self> {
        Self::ALL.into_iter().find(|call| *call as u64 == number)
    }
}
