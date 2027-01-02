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
    Notify = 12,
    Random = 13,
    WaitForNotice = 14,
    Stop = 15,
    IsStopped = 16,
    StartDevice = 17,
    UnixTime = 18,
    GiveMemoryBack = 19,
    Freeze = 20,
    Thaw = 21,
}

impl KernelCall {
    pub const ALL: [Self; 22] = [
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
        Self::Notify,
        Self::Random,
        Self::WaitForNotice,
        Self::Stop,
        Self::IsStopped,
        Self::StartDevice,
        Self::UnixTime,
        Self::GiveMemoryBack,
        Self::Freeze,
        Self::Thaw,
    ];

    pub fn from_number(number: u64) -> Option<Self> {
        Self::ALL.into_iter().find(|call| *call as u64 == number)
    }
}
