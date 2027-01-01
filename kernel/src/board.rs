use crate::memory::kernel_register;
use choscormobile_kcore::paging::{PAGE_SIZE, PhysicalPage};
use core::arch::asm;
use core::fmt;
use core::sync::atomic::{AtomicBool, Ordering};

pub const SERIAL_PORT: PhysicalPage = device_page(0x0900_0000);
pub const DEVICE_PAGES: [PhysicalPage; 3] = [
    SERIAL_PORT,
    device_page(INTERRUPT_DISTRIBUTOR),
    device_page(INTERRUPT_CPU_INTERFACE),
];
pub const FRAME_POOL_START: u64 = 0x4100_0000;
pub const FRAME_POOL_FRAMES: usize = 16384;
pub const FRAME_POOL_END: u64 = FRAME_POOL_START + FRAME_POOL_FRAMES as u64 * PAGE_SIZE;

const SERIAL_DATA: u64 = 0x0900_0000;
const SERIAL_FLAGS: u64 = 0x0900_0018;
const SERIAL_TRANSMIT_FULL: u32 = 1 << 5;

const INTERRUPT_DISTRIBUTOR: u64 = 0x0800_0000;
const DISTRIBUTOR_CONTROL: u64 = INTERRUPT_DISTRIBUTOR;
const DISTRIBUTOR_ENABLE: u64 = INTERRUPT_DISTRIBUTOR + 0x100;
const INTERRUPT_CPU_INTERFACE: u64 = 0x0801_0000;
const CPU_CONTROL: u64 = INTERRUPT_CPU_INTERFACE;
const CPU_PRIORITY_MASK: u64 = INTERRUPT_CPU_INTERFACE + 0x4;
const CPU_ACKNOWLEDGE: u64 = INTERRUPT_CPU_INTERFACE + 0xC;
const CPU_END_OF_INTERRUPT: u64 = INTERRUPT_CPU_INTERFACE + 0x10;
const ACCEPT_EVERY_PRIORITY: u32 = 0xFF;
const INTERRUPT_NUMBER_MASK: u32 = 0x3FF;
const TIMER_INTERRUPT: u32 = 30;

const PSCI_SYSTEM_OFF: u64 = 0x8400_0008;

static FIRMWARE_IS_ABOVE_HYPERVISOR: AtomicBool = AtomicBool::new(false);

const fn device_page(address: u64) -> PhysicalPage {
    match PhysicalPage::new(address) {
        Some(page) => page,
        None => panic!("a device page is not page-aligned"),
    }
}

fn read_register(address: u64) -> u32 {
    unsafe { kernel_register::<u32>(address).read_volatile() }
}

fn write_register(address: u64, value: u32) {
    unsafe { kernel_register::<u32>(address).write_volatile(value) }
}

pub struct Serial;

impl Serial {
    fn write_byte(byte: u8) {
        while read_register(SERIAL_FLAGS) & SERIAL_TRANSMIT_FULL != 0 {}
        write_register(SERIAL_DATA, u32::from(byte));
    }
}

impl fmt::Write for Serial {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for byte in text.bytes() {
            if byte == b'\n' {
                Self::write_byte(b'\r');
            }
            Self::write_byte(byte);
        }
        Ok(())
    }
}

pub fn remember_starting_level(level: u64) {
    FIRMWARE_IS_ABOVE_HYPERVISOR.store(level == 2, Ordering::Relaxed);
}

pub fn enable_timer_interrupt() {
    write_register(DISTRIBUTOR_ENABLE, 1 << TIMER_INTERRUPT);
    write_register(DISTRIBUTOR_CONTROL, 1);
    write_register(CPU_PRIORITY_MASK, ACCEPT_EVERY_PRIORITY);
    write_register(CPU_CONTROL, 1);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interrupt {
    Timer,
    Unexpected,
}

pub fn handle_interrupt(action: impl FnOnce(Interrupt)) {
    let acknowledged = read_register(CPU_ACKNOWLEDGE);
    action(if acknowledged & INTERRUPT_NUMBER_MASK == TIMER_INTERRUPT {
        Interrupt::Timer
    } else {
        Interrupt::Unexpected
    });
    write_register(CPU_END_OF_INTERRUPT, acknowledged);
}

pub fn power_off() -> ! {
    unsafe {
        if FIRMWARE_IS_ABOVE_HYPERVISOR.load(Ordering::Relaxed) {
            asm!("smc #0", inout("x0") PSCI_SYSTEM_OFF => _,
                 out("x1") _, out("x2") _, out("x3") _, options(nostack));
        } else {
            asm!("hvc #0", inout("x0") PSCI_SYSTEM_OFF => _,
                 out("x1") _, out("x2") _, out("x3") _, options(nostack));
        }
    }
    loop {
        unsafe { asm!("wfe", options(nomem, nostack)) };
    }
}
