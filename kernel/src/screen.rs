use crate::firmware_settings::File;
use choscormobile_kcore::paging::PhysicalPage;
use core::mem::size_of;

pub const WIDTH: u32 = 360;
pub const HEIGHT: u32 = 640;
pub const BYTES: u64 = (WIDTH * HEIGHT * PIXEL_BYTES) as u64;

const PIXEL_BYTES: u32 = 4;
const PIXELS_ARE_XRGB: u32 = 0x3432_5258;
const SCREEN_FILE: &[u8] = b"etc/ramfb";

#[repr(C)]
struct Configuration {
    address: [u8; 8],
    pixel_format: [u8; 4],
    flags: [u8; 4],
    width: [u8; 4],
    height: [u8; 4],
    row_bytes: [u8; 4],
}

const _: () = assert!(size_of::<Configuration>() == 28);

pub fn show_pixels_at(pixels: PhysicalPage) {
    let Some(screen) = File::find(SCREEN_FILE) else {
        return;
    };
    screen.write(&mut Configuration {
        address: pixels.address().to_be_bytes(),
        pixel_format: PIXELS_ARE_XRGB.to_be_bytes(),
        flags: [0; 4],
        width: WIDTH.to_be_bytes(),
        height: HEIGHT.to_be_bytes(),
        row_bytes: (WIDTH * PIXEL_BYTES).to_be_bytes(),
    });
}
