//! Everything specific to QEMU's `virt` board. A real phone needs its own version.

use core::arch::asm;
use core::fmt;

/// Data register of the board's PL011 serial port.
const UART_DATA: *mut u32 = 0x0900_0000 as *mut u32;
/// Flag register of the same port.
const UART_FLAGS: *const u32 = 0x0900_0018 as *const u32;
/// Flag bit: the transmit queue is full.
const UART_TX_FULL: u32 = 1 << 5;

/// PSCI function number for SYSTEM_OFF (Arm DEN 0022).
const PSCI_SYSTEM_OFF: u64 = 0x8400_0008;

/// The serial port, which the emulator shows in your terminal.
pub struct Serial;

impl Serial {
    fn write_byte(&mut self, byte: u8) {
        // SAFETY: both addresses are PL011 registers on this board, aligned, and
        // not memory that Rust manages.
        unsafe {
            while UART_FLAGS.read_volatile() & UART_TX_FULL != 0 {}
            UART_DATA.write_volatile(u32::from(byte));
        }
    }
}

impl fmt::Write for Serial {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for byte in text.bytes() {
            if byte == b'\n' {
                self.write_byte(b'\r');
            }
            self.write_byte(byte);
        }
        Ok(())
    }
}

/// Turn the machine off, which also ends the emulator.
pub fn power_off() -> ! {
    // SAFETY: a PSCI call to the emulator's firmware. SYSTEM_OFF does not return
    // on success. The registers the calling convention lets it change are listed.
    unsafe {
        asm!("hvc #0", inout("x0") PSCI_SYSTEM_OFF => _,
             out("x1") _, out("x2") _, out("x3") _, options(nostack));
    }
    loop {
        // SAFETY: waits for an event; touches no memory.
        unsafe { asm!("wfe", options(nomem, nostack)) };
    }
}
