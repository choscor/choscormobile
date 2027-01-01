use core::arch::asm;
use core::fmt;

const UART_DATA: *mut u32 = 0x0900_0000 as *mut u32;
const UART_FLAGS: *const u32 = 0x0900_0018 as *const u32;
const UART_TX_FULL: u32 = 1 << 5;

const PSCI_SYSTEM_OFF: u64 = 0x8400_0008;

pub struct Serial;

impl Serial {
    fn write_byte(&mut self, byte: u8) {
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

pub fn power_off() -> ! {
    unsafe {
        asm!("hvc #0", inout("x0") PSCI_SYSTEM_OFF => _,
             out("x1") _, out("x2") _, out("x3") _, options(nostack));
    }
    loop {
        unsafe { asm!("wfe", options(nomem, nostack)) };
    }
}
