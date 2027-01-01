use crate::disk::DiskError;
use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    Disk,
    Damaged,
    NotFound,
    DiskFull,
    AppFull,
    BadName,
    WrongPasscode,
    NoStore,
    NewerFormat,
    DiskTooSmall,
    OutOfMemory,
    MustReopen,
}

impl From<DiskError> for StoreError {
    fn from(_: DiskError) -> Self {
        Self::Disk
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Disk => "the disk did not answer a request",
            Self::Damaged => "the stored data was changed or damaged",
            Self::NotFound => "there is no such file",
            Self::DiskFull => "the disk is full",
            Self::AppFull => "the app used all the storage it may use",
            Self::BadName => "a file name has 1 to 64 bytes",
            Self::WrongPasscode => "the passcode is wrong",
            Self::NoStore => "the disk holds no store",
            Self::NewerFormat => "a newer system wrote this store",
            Self::DiskTooSmall => "the disk is too small for a store",
            Self::OutOfMemory => "there is not enough memory",
            Self::MustReopen => "the store must be opened again after a disk error",
        })
    }
}
