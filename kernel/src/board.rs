use crate::lock::MOST_CORES;
use crate::memory::kernel_register;
use crate::processor::finish_writes;
use choscormobile_kcore::paging::{PAGE_SIZE, PhysicalPage};
use core::arch::asm;
use core::fmt;
use core::sync::atomic::{AtomicBool, Ordering};

pub const KERNEL_HAS_OWN_TABLES: bool = cfg!(feature = "hide");

pub const SERIAL_PORT: PhysicalPage = device_page(0x0900_0000);
pub const BUTTONS: PhysicalPage = device_page(0x0903_0000);
pub const DEVICE_MEMORY: [(u64, u64); 7] = [
    (INTERRUPT_DISTRIBUTOR, BYTES_OF_DISTRIBUTOR),
    (INTERRUPT_CPU_INTERFACE, PAGE_SIZE),
    (INTERRUPTS_OF_CORES, BYTES_OF_INTERRUPTS_OF_CORES),
    (SERIAL_PORT.address(), PAGE_SIZE),
    (REAL_TIME_CLOCK, PAGE_SIZE),
    (FIRMWARE_SETTINGS, PAGE_SIZE),
    (FIRST_DEVICE_SLOT, 4 * PAGE_SIZE),
];
pub const FLASH: u64 = 0x0400_0000;
pub const DEVICE_TREE: u64 = 0x4000_0000;
pub const MOST_DEVICE_TREE_BYTES: usize = 0x20_0000;
pub const FRAME_POOL_START: u64 = 0x4100_0000;
pub const FRAME_POOL_FRAMES: usize = 49_152;
pub const FRAME_POOL_END: u64 = FRAME_POOL_START + FRAME_POOL_FRAMES as u64 * PAGE_SIZE;
pub const SHARED_MEMORY_START: u64 = FRAME_POOL_END;
pub const SHARED_MEMORY_PAGES: u64 = 6144;
pub const SHARED_MEMORY_END: u64 = SHARED_MEMORY_START + SHARED_MEMORY_PAGES * PAGE_SIZE;

pub const FIRST_DEVICE_SLOT: u64 = 0x0A00_0000;
pub const DEVICE_SLOT_BYTES: u64 = 0x200;
pub const DEVICE_SLOTS: usize = 32;
pub const FIRMWARE_SETTINGS: u64 = 0x0902_0000;

const REAL_TIME_CLOCK: u64 = 0x0901_0000;

const SERIAL_DATA: u64 = 0x0900_0000;
const SERIAL_FLAGS: u64 = 0x0900_0018;
const SERIAL_TRANSMIT_FULL: u32 = 1 << 5;

pub const INTERRUPT_DISTRIBUTOR: u64 = 0x0800_0000;
pub const INTERRUPT_CPU_INTERFACE: u64 = 0x0801_0000;
pub const INTERRUPTS_OF_CORES: u64 = 0x080A_0000;
const BYTES_OF_DISTRIBUTOR: u64 = 0x1_0000;
const BYTES_OF_INTERRUPTS_OF_CORES: u64 = MOST_CORES as u64 * 0x2_0000;
pub const BUTTON_INTERRUPT: u32 = 39;
pub const FIRST_DEVICE_INTERRUPT: u32 = 48;

const PSCI_SYSTEM_OFF: u64 = 0x8400_0008;
const PSCI_STOP_THIS_CORE: u64 = 0x8400_0002;
const PSCI_START_CORE: u64 = 0xC400_0003;

static FIRMWARE_IS_ABOVE_HYPERVISOR: AtomicBool = AtomicBool::new(false);

const fn device_page(address: u64) -> PhysicalPage {
    match PhysicalPage::new(address) {
        Some(page) => page,
        None => panic!("a device page is not page-aligned"),
    }
}

pub fn read_register(address: u64) -> u32 {
    unsafe { kernel_register::<u32>(address).read_volatile() }
}

pub fn write_register(address: u64, value: u32) {
    unsafe { kernel_register::<u32>(address).write_volatile(value) }
}

pub fn unix_seconds() -> u32 {
    read_register(REAL_TIME_CLOCK)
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

pub fn remember_firmware_call(is_above_hypervisor: bool) {
    FIRMWARE_IS_ABOVE_HYPERVISOR.store(is_above_hypervisor, Ordering::Relaxed);
}

pub fn start_core(address: u64, entry: u64, stack_top: u64) -> bool {
    finish_writes();
    ask_firmware(PSCI_START_CORE, [address, entry, stack_top]) == 0
}

pub fn stop_this_core() -> ! {
    ask_firmware(PSCI_STOP_THIS_CORE, [0; 3]);
    rest_forever()
}

fn ask_firmware(request: u64, details: [u64; 3]) -> u64 {
    let [first, second, third] = details;
    let answer;
    unsafe {
        if FIRMWARE_IS_ABOVE_HYPERVISOR.load(Ordering::Relaxed) {
            asm!("smc #0", inout("x0") request => answer, inout("x1") first => _,
                 inout("x2") second => _, inout("x3") third => _, options(nostack));
        } else {
            asm!("hvc #0", inout("x0") request => answer, inout("x1") first => _,
                 inout("x2") second => _, inout("x3") third => _, options(nostack));
        }
    }
    answer
}

pub fn power_off() -> ! {
    ask_firmware(PSCI_SYSTEM_OFF, [0; 3]);
    rest_forever()
}

fn rest_forever() -> ! {
    loop {
        unsafe { asm!("wfe", options(nomem, nostack)) };
    }
}
