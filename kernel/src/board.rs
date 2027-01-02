use crate::memory::kernel_register;
use crate::processor::finish_writes;
use choscormobile_kcore::paging::{PAGE_SIZE, PhysicalPage};
use core::arch::asm;
use core::fmt;
use core::sync::atomic::{AtomicBool, Ordering};

pub const KERNEL_HAS_OWN_TABLES: bool = cfg!(feature = "hide");

pub const SERIAL_PORT: PhysicalPage = device_page(0x0900_0000);
pub const BUTTONS: PhysicalPage = device_page(0x0903_0000);
pub const DEVICE_PAGES: [PhysicalPage; 9] = [
    SERIAL_PORT,
    device_page(REAL_TIME_CLOCK),
    device_page(INTERRUPT_DISTRIBUTOR),
    device_page(INTERRUPT_CPU_INTERFACE),
    device_page(FIRMWARE_SETTINGS),
    device_page(FIRST_DEVICE_SLOT),
    device_page(FIRST_DEVICE_SLOT + PAGE_SIZE),
    device_page(FIRST_DEVICE_SLOT + 2 * PAGE_SIZE),
    device_page(FIRST_DEVICE_SLOT + 3 * PAGE_SIZE),
];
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

const INTERRUPT_DISTRIBUTOR: u64 = 0x0800_0000;
const DISTRIBUTOR_CONTROL: u64 = INTERRUPT_DISTRIBUTOR;
const DISTRIBUTOR_ENABLE: u64 = INTERRUPT_DISTRIBUTOR + 0x100;
const DISTRIBUTOR_TARGETS: u64 = INTERRUPT_DISTRIBUTOR + 0x800;
const DISTRIBUTOR_TRIGGERS: u64 = INTERRUPT_DISTRIBUTOR + 0xC00;
const INTERRUPTS_PER_TRIGGER_REGISTER: u32 = 16;
const FIRST_PROCESSOR_ONLY: u8 = 1;
const INTERRUPT_CPU_INTERFACE: u64 = 0x0801_0000;
const CPU_CONTROL: u64 = INTERRUPT_CPU_INTERFACE;
const CPU_PRIORITY_MASK: u64 = INTERRUPT_CPU_INTERFACE + 0x4;
const CPU_ACKNOWLEDGE: u64 = INTERRUPT_CPU_INTERFACE + 0xC;
const CPU_END_OF_INTERRUPT: u64 = INTERRUPT_CPU_INTERFACE + 0x10;
const ACCEPT_EVERY_PRIORITY: u32 = 0xFF;
const INTERRUPT_NUMBER_MASK: u32 = 0x3FF;
const TIMER_INTERRUPT: u32 = 30;
const BUTTON_INTERRUPT: u32 = 39;
const FIRST_DEVICE_INTERRUPT: u32 = 48;

const DISTRIBUTOR_CALL_CORES: u64 = INTERRUPT_DISTRIBUTOR + 0xF00;
const FIRST_CALLED_CORE_SHIFT: usize = 16;
const CALL_FROM_ANOTHER_CORE: u32 = 0;

const PSCI_SYSTEM_OFF: u64 = 0x8400_0008;
const PSCI_START_CORE: u64 = 0xC400_0003;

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

pub fn remember_starting_level(level: u64) {
    FIRMWARE_IS_ABOVE_HYPERVISOR.store(level == 2, Ordering::Relaxed);
}

pub fn enable_interrupts_of_this_core() {
    let wanted = 1 << TIMER_INTERRUPT | 1 << CALL_FROM_ANOTHER_CORE;
    write_register(DISTRIBUTOR_ENABLE, wanted);
    write_register(DISTRIBUTOR_CONTROL, 1);
    write_register(CPU_PRIORITY_MASK, ACCEPT_EVERY_PRIORITY);
    write_register(CPU_CONTROL, 1);
}

pub fn interrupt_core(core: usize) {
    finish_writes();
    write_register(
        DISTRIBUTOR_CALL_CORES,
        1 << (FIRST_CALLED_CORE_SHIFT + core),
    );
}

#[expect(clippy::cast_possible_truncation)]
pub fn enable_device_interrupt(slot: usize) {
    assert!(slot < DEVICE_SLOTS);
    enable_interrupt(FIRST_DEVICE_INTERRUPT + slot as u32);
}

pub fn enable_button_interrupt() {
    let register =
        DISTRIBUTOR_TRIGGERS + u64::from(BUTTON_INTERRUPT / INTERRUPTS_PER_TRIGGER_REGISTER) * 4;
    let happens_once_per_press = 2 << (BUTTON_INTERRUPT % INTERRUPTS_PER_TRIGGER_REGISTER * 2);
    write_register(register, read_register(register) | happens_once_per_press);
    enable_interrupt(BUTTON_INTERRUPT);
}

fn enable_interrupt(number: u32) {
    let target = kernel_register::<u8>(DISTRIBUTOR_TARGETS + u64::from(number));
    unsafe { target.write_volatile(FIRST_PROCESSOR_ONLY) };
    let enable = DISTRIBUTOR_ENABLE + u64::from(number / 32) * 4;
    write_register(enable, 1 << (number % 32));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interrupt {
    Timer,
    Button,
    Device { slot: usize },
    AnotherCore,
    Unexpected,
}

pub fn handle_interrupt(action: impl FnOnce(Interrupt)) {
    let acknowledged = read_register(CPU_ACKNOWLEDGE);
    let number = acknowledged & INTERRUPT_NUMBER_MASK;
    action(match number.checked_sub(FIRST_DEVICE_INTERRUPT) {
        _ if number == TIMER_INTERRUPT => Interrupt::Timer,
        _ if number == CALL_FROM_ANOTHER_CORE => Interrupt::AnotherCore,
        _ if number == BUTTON_INTERRUPT => Interrupt::Button,
        Some(slot) if (slot as usize) < DEVICE_SLOTS => Interrupt::Device {
            slot: slot as usize,
        },
        _ => Interrupt::Unexpected,
    });
    write_register(CPU_END_OF_INTERRUPT, acknowledged);
}

pub fn start_core(core: usize, entry: u64, stack_top: u64) -> bool {
    finish_writes();
    ask_firmware(PSCI_START_CORE, [core as u64, entry, stack_top]) == 0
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
    loop {
        unsafe { asm!("wfe", options(nomem, nostack)) };
    }
}
