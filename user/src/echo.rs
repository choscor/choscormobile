use crate::layout::SPARE_VIEW;

pub const OPEN_SESSION: u64 = 0x4F50_454E;
pub const REPORT_BADGE: u64 = 0x4241_4447;
pub const READ_SHARED_WORD: u64 = 0x5245_4144;
pub const REPORT_ARGUMENT: u64 = 0x4152_4755;
pub const ANSWER_LATE: u64 = 0x4C41_5445;
pub const COUNT_OF_SPINS: usize = SPARE_VIEW + 8;
pub const SPIN_FOREVER: u64 = 0x5350_494E;
