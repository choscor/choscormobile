#![no_std]

pub const WINDOW_BYTES: usize = 64 * 1024;

pub const OPEN_WORDS: usize = 17;
pub const MOST_DEPOSITED_BYTES: usize = 1024;

const MANAGES: u64 = 1 << 63;
const DEPOSITS: u64 = 1 << 62;
const WINDOW_SHIFT: u32 = 32;
const WINDOW_MASK: u64 = 0xFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Client {
    pub app: u32,
    pub window: u8,
    pub manages: bool,
    pub deposits: bool,
}

impl Client {
    pub const fn to_badge(self) -> u64 {
        let manages = if self.manages { MANAGES } else { 0 };
        let deposits = if self.deposits { DEPOSITS } else { 0 };
        manages | deposits | (self.window as u64) << WINDOW_SHIFT | self.app as u64
    }

    pub const fn from_badge(badge: u64) -> Self {
        Self {
            app: (badge & 0xFFFF_FFFF) as u32,
            window: (badge >> WINDOW_SHIFT & WINDOW_MASK) as u8,
            manages: badge & MANAGES != 0,
            deposits: badge & DEPOSITS != 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Operation {
    State = 1,
    Read = 2,
    Start = 3,
    Append = 4,
    Finish = 5,
    Remove = 6,
    List = 7,
    Deposit = 8,
    ReadDeposit = 9,
    ClearDeposits = 10,
    Create = 16,
    Unlock = 17,
    Lock = 18,
    ChangePasscode = 19,
    RemoveApp = 20,
    Erase = 21,
    Grant = 22,
    WrongTries = 23,
    OpenWord = 24,
    KeepOpenWord = 25,
    Space = 26,
    Used = 27,
}

impl Operation {
    pub const ALL: [Self; 22] = [
        Self::State,
        Self::Read,
        Self::Start,
        Self::Append,
        Self::Finish,
        Self::Remove,
        Self::List,
        Self::Deposit,
        Self::ReadDeposit,
        Self::ClearDeposits,
        Self::Create,
        Self::Unlock,
        Self::Lock,
        Self::ChangePasscode,
        Self::RemoveApp,
        Self::Erase,
        Self::Grant,
        Self::WrongTries,
        Self::OpenWord,
        Self::KeepOpenWord,
        Self::Space,
        Self::Used,
    ];

    pub fn from_number(number: u64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|operation| *operation as u64 == number)
    }

    pub const fn needs_right_to_deposit(self) -> bool {
        matches!(
            self,
            Self::Deposit | Self::ReadDeposit | Self::ClearDeposits
        )
    }

    pub const fn needs_manager(self) -> bool {
        self as u64 >= Self::Create as u64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Answer {
    Done = 1,
    DiskFailed = 2,
    Damaged = 3,
    NotFound = 4,
    DiskFull = 5,
    AppFull = 6,
    BadName = 7,
    WrongPasscode = 8,
    NoStore = 9,
    NewerFormat = 10,
    DiskTooSmall = 11,
    OutOfMemory = 12,
    Locked = 13,
    NotAllowed = 14,
    BadRequest = 15,
    AlreadyExists = 16,
    NoReply = 17,
}

impl Answer {
    pub const ALL: [Self; 17] = [
        Self::Done,
        Self::DiskFailed,
        Self::Damaged,
        Self::NotFound,
        Self::DiskFull,
        Self::AppFull,
        Self::BadName,
        Self::WrongPasscode,
        Self::NoStore,
        Self::NewerFormat,
        Self::DiskTooSmall,
        Self::OutOfMemory,
        Self::Locked,
        Self::NotAllowed,
        Self::BadRequest,
        Self::AlreadyExists,
        Self::NoReply,
    ];

    pub fn from_number(number: u64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|answer| *answer as u64 == number)
    }
}
