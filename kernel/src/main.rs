#![no_std]
#![no_main]

mod board;
#[cfg(feature = "census")]
mod census;
mod delivery;
mod disk;
mod firmware_settings;
mod kernel;
mod manifest;
mod memory;
mod processor;
mod programs;
mod screen;
mod seed;
mod sound;
mod touch;
mod vectors;
mod virtio;

use core::arch::global_asm;
use core::fmt::Write as _;
use core::panic::PanicInfo;
use core::ptr::addr_of_mut;
use kernel::{Context, Frames, Kernel};

global_asm!(include_str!("boot.s"));
global_asm!(include_str!("copy.s"));
global_asm!(include_str!("exceptions.s"));

const SYNCHRONOUS: u64 = 0;
const INTERRUPT: u64 = 1;

static mut FRAMES: Frames = Frames::new();
static mut KERNEL: Kernel = Kernel::new(unsafe { &mut *addr_of_mut!(FRAMES) });

unsafe extern "C" {
    fn enter_first_process(context: *const Context) -> !;
}

fn the_kernel() -> &'static mut Kernel {
    unsafe { &mut *addr_of_mut!(KERNEL) }
}

#[unsafe(no_mangle)]
extern "C" fn kernel_main(start_ticks: u64, starting_level: u64) -> ! {
    board::remember_starting_level(starting_level);
    let tables = memory::build_kernel_tables();
    processor::use_kernel_tables(tables.kernel_root, tables.empty_user_root);
    processor::harden();
    processor::allow_floating_point();
    processor::close_side_doors();
    processor::allow_users_to_read_the_clock();

    let kernel = the_kernel();
    kernel.set_empty_user_root(tables.empty_user_root);
    kernel.set_randomness(seed::take());
    kernel.read_real_time();
    kernel.start_every_process();
    let first = kernel.first_context();
    let boot_ns = processor::ticks_to_ns(processor::clock_ticks() - start_ticks);

    let mut out = board::Serial;
    let level = processor::exception_level();
    let _ = writeln!(out, "\nChoscorMobile kernel");
    let _ = writeln!(
        out,
        "  privilege level : EL{level}, started at EL{starting_level}"
    );
    let _ = writeln!(out, "METRIC boot_ns {boot_ns}");
    let _ = writeln!(out, "METRIC loaded_bytes {}", memory::image_bytes_loaded());
    let _ = writeln!(
        out,
        "METRIC memory_bytes {}",
        memory::image_bytes_in_memory()
    );

    board::enable_timer_interrupt();
    board::enable_button_interrupt();
    touch::start();
    processor::interrupt_at(processor::end_of_time_slice());
    unsafe { enter_first_process(&raw const first) }
}

#[unsafe(no_mangle)]
extern "C" fn handle_user_exception(context: &mut Context, reason: u64) {
    match reason {
        SYNCHRONOUS => the_kernel().handle_synchronous(context),
        INTERRUPT => the_kernel().handle_interrupt(context),
        _ => panic!("unexpected exception from a process"),
    }
}

#[unsafe(no_mangle)]
extern "C" fn handle_kernel_fault(cause: u64, instruction: u64, address: u64) -> ! {
    panic!("kernel fault: cause {cause:#x} at {instruction:#x}, address {address:#x}");
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    let _ = writeln!(board::Serial, "\nKERNEL PANIC: {info}");
    board::power_off()
}
