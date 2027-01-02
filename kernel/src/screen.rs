use crate::firmware_settings::find;
use crate::manifest::SCREEN_PIXELS;
use crate::memory::kernel_memory;
use crate::processor::finish_writes;
use choscormobile_kcore::paging::PhysicalPage;
use choscormobile_notice::{Failure, INK, Notice, PAPER, Text};
use core::fmt::Display;
use core::mem::size_of;

pub const WIDTH: u32 = 360;
pub const HEIGHT: u32 = 640;
pub const BYTES: u64 = (WIDTH * HEIGHT * PIXEL_BYTES) as u64;

const PIXELS: usize = (WIDTH * HEIGHT) as usize;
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

pub fn show_pixels_at(pixels: PhysicalPage) -> bool {
    let Some(screen) = find(SCREEN_FILE) else {
        return false;
    };
    screen.write(&mut Configuration {
        address: pixels.address().to_be_bytes(),
        pixel_format: PIXELS_ARE_XRGB.to_be_bytes(),
        flags: [0; 4],
        width: WIDTH.to_be_bytes(),
        height: HEIGHT.to_be_bytes(),
        row_bytes: (WIDTH * PIXEL_BYTES).to_be_bytes(),
    });
    true
}

const fn pixel([red, green, blue]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, red, green, blue])
}

pub fn show_failure(details: &impl Display) -> bool {
    let first = SCREEN_PIXELS.first_page();
    let pixels = kernel_memory::<u32>(first.address());
    let paint = |place: usize, color| {
        assert!(place < PIXELS);
        unsafe { pixels.add(place).write_volatile(pixel(color)) };
    };
    for place in 0..PIXELS {
        paint(place, PAPER);
    }
    let (width, height) = (WIDTH as usize, HEIGHT as usize);
    let text = Text::of(&Failure(details));
    Notice::on_screen(width, height).write(text.bytes(), |x, y| paint(y * width + x, INK));
    finish_writes();
    show_pixels_at(first)
}
