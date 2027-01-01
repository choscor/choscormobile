use crate::board::FIRMWARE_SETTINGS;
use crate::memory::{kernel_register, physical_address};
use choscormobile_kcore::paging::PhysicalPage;
use core::arch::asm;
use core::mem::size_of;
use core::ptr::from_mut;

pub const WIDTH: u32 = 360;
pub const HEIGHT: u32 = 640;
pub const BYTES: u64 = (WIDTH * HEIGHT * PIXEL_BYTES) as u64;

const PIXEL_BYTES: u32 = 4;
const PIXELS_ARE_XRGB: u32 = 0x3432_5258;
const TRANSFER_REGISTER_OFFSET: u64 = 0x10;
const FILE_LIST: u16 = 0x19;
const SCREEN_FILE: &[u8] = b"etc/ramfb\0";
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
struct File {
    size: [u8; 4],
    selector: [u8; 2],
    reserved: [u8; 2],
    name: [u8; 56],
}

#[repr(C)]
struct Configuration {
    address: [u8; 8],
    pixel_format: [u8; 4],
    flags: [u8; 4],
    width: [u8; 4],
    height: [u8; 4],
    row_bytes: [u8; 4],
}

const _: () = assert!(size_of::<File>() == 64 && size_of::<Configuration>() == 28);

pub fn show_pixels_at(pixels: PhysicalPage) {
    let Some(selector) = find_screen() else {
        return;
    };
    let mut configuration = Configuration {
        address: pixels.address().to_be_bytes(),
        pixel_format: PIXELS_ARE_XRGB.to_be_bytes(),
        flags: [0; 4],
        width: WIDTH.to_be_bytes(),
        height: HEIGHT.to_be_bytes(),
        row_bytes: (WIDTH * PIXEL_BYTES).to_be_bytes(),
    };
    transfer(select(selector) | WRITE, &mut configuration);
}

fn find_screen() -> Option<u16> {
    let mut count = [0_u8; 4];
    transfer(select(FILE_LIST) | READ, &mut count);
    (0..u32::from_be_bytes(count).min(MOST_FILES)).find_map(|_| {
        let mut file = File {
            size: [0; 4],
            selector: [0; 2],
            reserved: [0; 2],
            name: [0; 56],
        };
        transfer(READ, &mut file);
        file.name
            .starts_with(SCREEN_FILE)
            .then(|| u16::from_be_bytes(file.selector))
    })
}

fn select(selector: u16) -> u32 {
    u32::from(selector) << 16 | SELECT
}

fn transfer<Contents>(control: u32, contents: &mut Contents) {
    let length = u32::try_from(size_of::<Contents>()).expect("the contents are small");
    let mut request = Transfer {
        control: control.to_be_bytes(),
        length: length.to_be_bytes(),
        address: physical_address(from_mut(contents).cast()).to_be_bytes(),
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
    assert!(status == 0, "the emulator refused a screen setting");
}
