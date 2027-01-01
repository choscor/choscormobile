use core::arch::asm;

pub fn thread_pointer() -> u64 {
    let value: u64;
    unsafe { asm!("mrs {}, tpidr_el0", out(reg) value, options(nomem, nostack)) };
    value
}

pub fn set_thread_pointer(value: u64) {
    unsafe { asm!("msr tpidr_el0, {}", in(reg) value, options(nomem, nostack)) };
}
