use core::arch::asm;

use crate::kernel::unix_time_ns;

pub const VIETNAM_ZONE_MINUTES: i32 = 7 * 60;
const NANOSECONDS_PER_MINUTE: u64 = 60 * 1_000_000_000;
const MINUTES_PER_DAY: u64 = 24 * 60;

pub fn minute_of_day() -> u16 {
    let here =
        unix_time_ns() / NANOSECONDS_PER_MINUTE + u64::from(VIETNAM_ZONE_MINUTES.unsigned_abs());
    u16::try_from(here % MINUTES_PER_DAY).unwrap_or(0)
}

pub fn ticks() -> u64 {
    let ticks: u64;
    unsafe { asm!("isb", "mrs {}, cntvct_el0", out(reg) ticks, options(nostack)) };
    ticks
}

pub fn ticks_per_second() -> u64 {
    let frequency: u64;
    unsafe { asm!("mrs {}, cntfrq_el0", out(reg) frequency, options(nomem, nostack)) };
    frequency
}

pub fn ticks_to_ns(ticks: u64) -> u64 {
    let ns = u128::from(ticks) * 1_000_000_000 / u128::from(ticks_per_second().max(1));
    u64::try_from(ns).unwrap_or(u64::MAX)
}
