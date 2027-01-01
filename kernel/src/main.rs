#![no_std]
#![no_main]

mod board;

use core::arch::{asm, global_asm};
use core::fmt::Write as _;
use core::panic::PanicInfo;
use core::ptr::{addr_of, addr_of_mut};

global_asm!(include_str!("boot.s"));

const _RELINK_WHEN_LAYOUT_CHANGES: &str = include_str!("../link.ld");

unsafe extern "C" {
    static __image_start: u8;
    static __bss_start: u8;
    static __image_end: u8;
}

const DATA_PATTERN: u64 = 0x43_48_4f_53_43_4f_52_21;
static mut DATA_PROBE: u64 = DATA_PATTERN;
static mut BSS_PROBE: u64 = 0;

#[unsafe(no_mangle)]
extern "C" fn kernel_main(start_ticks: u64) -> ! {
    let mut out = board::Serial;
    let image_start = addr_of!(__image_start) as usize;
    let loaded_bytes = addr_of!(__bss_start) as usize - image_start;
    let memory_bytes = addr_of!(__image_end) as usize - image_start;

    let _ = writeln!(out, "\nChoscorMobile: hello from Rust on bare-metal ARM64");
    let _ = writeln!(out, "  privilege level : EL{}", exception_level());
    let _ = writeln!(
        out,
        "  image in memory : {} KiB",
        memory_bytes.div_ceil(1024)
    );

    check_memory();
    let _ = writeln!(out, "  memory check    : passed");

    let boot_ns = ticks_to_ns(timer_ticks() - start_ticks);

    let _ = writeln!(out, "METRIC boot_ns {boot_ns}");
    let _ = writeln!(out, "METRIC loaded_bytes {loaded_bytes}");
    let _ = writeln!(out, "METRIC memory_bytes {memory_bytes}");

    let _ = writeln!(out, "BOOT OK");
    board::power_off()
}

fn check_memory() {
    unsafe {
        assert!(
            addr_of!(DATA_PROBE).read_volatile() == DATA_PATTERN,
            ".data not loaded"
        );
        assert!(addr_of!(BSS_PROBE).read_volatile() == 0, ".bss not cleared");
        addr_of_mut!(BSS_PROBE).write_volatile(!DATA_PATTERN);
        assert!(
            addr_of!(BSS_PROBE).read_volatile() == !DATA_PATTERN,
            "RAM not writable"
        );
    }
}

fn exception_level() -> u64 {
    let current_el: u64;
    unsafe { asm!("mrs {}, CurrentEL", out(reg) current_el, options(nomem, nostack)) };
    (current_el >> 2) & 0b11
}

fn timer_ticks() -> u64 {
    let ticks: u64;
    unsafe { asm!("isb", "mrs {}, cntvct_el0", out(reg) ticks, options(nostack)) };
    ticks
}

fn ticks_to_ns(ticks: u64) -> u64 {
    let ticks_per_second: u64;
    unsafe { asm!("mrs {}, cntfrq_el0", out(reg) ticks_per_second, options(nomem, nostack)) };
    let nanoseconds = u128::from(ticks) * 1_000_000_000 / u128::from(ticks_per_second);
    u64::try_from(nanoseconds).unwrap_or(u64::MAX)
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    let _ = writeln!(board::Serial, "\nKERNEL PANIC: {info}");
    board::power_off()
}
