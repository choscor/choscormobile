use crate::board::FIRMWARE_SETTINGS;
use crate::memory::{kernel_register, physical_address};
use choscormobile_kcore::paging::PhysicalPage;
use core::arch::asm;
use core::mem::size_of;
use core::ptr::from_mut;

const TRANSFER_REGISTER_OFFSET: u64 = 0x10;
const FILE_LIST: u16 = 0x19;
const MOST_FILES: u32 = 256;

const TRANSFER_FAILED: u32 = 1;
const READ: u32 = 1 << 1;
const SELECT: u32 = 1 << 3;
const WRITE: u32 = 1 << 4;

#[repr(C, align(16))]
struct Transfer {
    control: [u8; 4],
    length: [u8; 4],
    address: [u8; 8],
}

#[repr(C)]
struct Listed {
    size: [u8; 4],
    selector: [u8; 2],
    reserved: [u8; 2],
    name: [u8; 56],
}

const _: () = assert!(size_of::<Listed>() == 64);

pub struct File {
    selector: u16,
    size: u32,
}

impl File {
    pub fn find(name: &[u8]) -> Option<Self> {
        let mut count = [0_u8; 4];
        transfer_value(select(FILE_LIST) | READ, &mut count);
        (0..u32::from_be_bytes(count).min(MOST_FILES)).find_map(|_| {
            let mut listed = Listed {
                size: [0; 4],
                selector: [0; 2],
                reserved: [0; 2],
                name: [0; 56],
            };
            transfer_value(READ, &mut listed);
            let after_name = listed.name.strip_prefix(name)?;
            (after_name.first() == Some(&0)).then(|| Self {
                selector: u16::from_be_bytes(listed.selector),
                size: u32::from_be_bytes(listed.size),
            })
        })
    }

    pub const fn size(&self) -> u32 {
        self.size
    }

    pub fn write<Contents>(&self, contents: &mut Contents) {
        transfer_value(select(self.selector) | WRITE, contents);
    }

    pub fn read_into(&self, first_page: PhysicalPage) {
        transfer(
            select(self.selector) | READ,
            first_page.address(),
            self.size,
        );
    }
}

fn select(selector: u16) -> u32 {
    u32::from(selector) << 16 | SELECT
}

fn transfer_value<Contents>(control: u32, contents: &mut Contents) {
    let length = u32::try_from(size_of::<Contents>()).expect("the contents are small");
    transfer(control, physical_address(from_mut(contents).cast()), length);
}

fn transfer(control: u32, address: u64, length: u32) {
    let mut request = Transfer {
        control: control.to_be_bytes(),
        length: length.to_be_bytes(),
        address: address.to_be_bytes(),
    };
    let request = from_mut(&mut request);
    let register = kernel_register::<u64>(FIRMWARE_SETTINGS + TRANSFER_REGISTER_OFFSET);
    let status = unsafe {
        asm!("dsb sy", options(nostack));
        register.write_volatile(physical_address(request.cast()).to_be());
        loop {
            asm!("dsb sy", options(nostack));
            let status = u32::from_be_bytes((&raw const (*request).control).read_volatile());
            if status & !TRANSFER_FAILED == 0 {
                break status;
            }
        }
    };
    assert!(status == 0, "the emulator refused a transfer");
}
