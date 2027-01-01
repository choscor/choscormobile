use crate::clock::{ticks, ticks_per_second};
use core::arch::global_asm;

const INTERRUPTIONS_PER_SECOND: u64 = 20;

global_asm!(include_str!("registers.s"));

unsafe extern "C" {
    fn hold_registers_until(ticks: u64) -> u64;
    fn fill_registers_and_loop() -> !;
}

pub fn registers_survive_interruption() -> bool {
    let end = ticks() + ticks_per_second() / INTERRUPTIONS_PER_SECOND;
    unsafe { hold_registers_until(end) == 1 }
}

pub fn fill_registers_and_never_yield() -> ! {
    unsafe { fill_registers_and_loop() }
}
