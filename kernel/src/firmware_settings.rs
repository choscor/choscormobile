use crate::board::FIRMWARE_SETTINGS;
use crate::memory::{kernel_register, physical_address};
use choscormobile_settings::{File, Settings};

pub fn find(name: &[u8]) -> Option<File> {
    let settings = unsafe { Settings::new(kernel_register(FIRMWARE_SETTINGS), physical_address) };
    settings.find(name)
}
