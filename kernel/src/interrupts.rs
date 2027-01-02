use crate::board::{
    BUTTON_INTERRUPT, DEVICE_SLOTS, FIRST_DEVICE_INTERRUPT, INTERRUPT_CPU_INTERFACE,
    INTERRUPT_DISTRIBUTOR, INTERRUPTS_OF_CORES, read_register, write_register,
};
use crate::lock::MOST_CORES;
use crate::memory::kernel_register;
use crate::processor::{core_address, finish_writes};
use choscormobile_kcore::interrupts::{call_by_address, name_in_controller};
use core::arch::asm;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const TIMER_INTERRUPT: u32 = 27;
const CALL_FROM_ANOTHER_CORE: u32 = 0;
const INTERRUPTS_OF_ONE_CORE: u32 = 1 << TIMER_INTERRUPT | 1 << CALL_FROM_ANOTHER_CORE;
const FIRST_SPECIAL_NUMBER: u32 = 1020;
const MIDDLE_PRIORITY: u8 = 0xA0;
const ACCEPT_EVERY_PRIORITY: u32 = 0xFF;

const CONTROL: u64 = INTERRUPT_DISTRIBUTOR;
const GROUPS: u64 = INTERRUPT_DISTRIBUTOR + 0x80;
const ENABLE: u64 = INTERRUPT_DISTRIBUTOR + 0x100;
const DISABLE: u64 = INTERRUPT_DISTRIBUTOR + 0x180;
const PRIORITIES: u64 = INTERRUPT_DISTRIBUTOR + 0x400;
const TARGETS: u64 = INTERRUPT_DISTRIBUTOR + 0x800;
const TRIGGERS: u64 = INTERRUPT_DISTRIBUTOR + 0xC00;
const INTERRUPTS_PER_TRIGGER_REGISTER: u32 = 16;

const CALL_CORES: u64 = INTERRUPT_DISTRIBUTOR + 0xF00;
const FIRST_CALLED_CORE_SHIFT: u32 = 16;
const INTERFACE_CONTROL: u64 = INTERRUPT_CPU_INTERFACE;
const INTERFACE_PRIORITY_MASK: u64 = INTERRUPT_CPU_INTERFACE + 0x4;
const INTERFACE_ACKNOWLEDGE: u64 = INTERRUPT_CPU_INTERFACE + 0xC;
const INTERFACE_END: u64 = INTERRUPT_CPU_INTERFACE + 0x10;
const NUMBER_MASK: u32 = 0x3FF;

const ROUTES: u64 = INTERRUPT_DISTRIBUTOR + 0x6000;
const ROUTE_BY_ADDRESS: u32 = 1 << 4;
const ENABLE_OWN_GROUP: u32 = 1 << 1;
const IS_STILL_CHANGING: u32 = 1 << 31;
const BYTES_PER_CORE: u64 = 0x2_0000;
const CORE_KIND: u64 = 0x8;
const CORE_IS_LAST: u32 = 1 << 4;
const CORE_ADDRESS: u64 = 0xC;
const CORE_WAKER: u64 = 0x14;
const CORE_IS_ASLEEP: u32 = 1 << 1;
const CORE_IS_NOT_READY: u32 = 1 << 2;
const OWN_INTERRUPTS: u64 = 0x1_0000;

static IS_NEWER: AtomicBool = AtomicBool::new(false);
static CALLS: [AtomicU64; MOST_CORES] = [const { AtomicU64::new(0) }; MOST_CORES];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interrupt {
    Timer,
    Button,
    Device { slot: usize },
    AnotherCore,
    Unexpected,
}

impl Interrupt {
    const fn from_number(number: u32) -> Self {
        match number {
            TIMER_INTERRUPT => Self::Timer,
            CALL_FROM_ANOTHER_CORE => Self::AnotherCore,
            BUTTON_INTERRUPT => Self::Button,
            FIRST_DEVICE_INTERRUPT.. => {
                let slot = (number - FIRST_DEVICE_INTERRUPT) as usize;
                if slot < DEVICE_SLOTS {
                    Self::Device { slot }
                } else {
                    Self::Unexpected
                }
            }
            _ => Self::Unexpected,
        }
    }
}

fn is_newer() -> bool {
    IS_NEWER.load(Ordering::Relaxed)
}

pub fn start(has_newer_controller: bool) {
    IS_NEWER.store(has_newer_controller, Ordering::Relaxed);
    if has_newer_controller {
        write_register(CONTROL, ROUTE_BY_ADDRESS | ENABLE_OWN_GROUP);
        while read_register(CONTROL) & IS_STILL_CHANGING != 0 {}
    } else {
        write_register(CONTROL, 1);
    }
}

pub fn listen_on_this_core(core: usize) {
    if is_newer() {
        listen_with_newer_controller();
        CALLS[core].store(call_by_address(core_address()), Ordering::Relaxed);
        return;
    }
    for number in [CALL_FROM_ANOTHER_CORE, TIMER_INTERRUPT] {
        write_byte(PRIORITIES + u64::from(number), MIDDLE_PRIORITY);
    }
    write_register(ENABLE, INTERRUPTS_OF_ONE_CORE);
    write_register(INTERFACE_PRIORITY_MASK, ACCEPT_EVERY_PRIORITY);
    write_register(INTERFACE_CONTROL, 1);
    let own_place = read_register(TARGETS) & 0xFF;
    let own_place = if own_place == 0 { 1 } else { own_place };
    let call = own_place << FIRST_CALLED_CORE_SHIFT | CALL_FROM_ANOTHER_CORE;
    CALLS[core].store(u64::from(call), Ordering::Relaxed);
}

fn listen_with_newer_controller() {
    let registers = registers_of_core(core_address());
    let waker = registers + CORE_WAKER;
    write_register(waker, read_register(waker) & !CORE_IS_ASLEEP);
    while read_register(waker) & CORE_IS_NOT_READY != 0 {}
    let own = registers + OWN_INTERRUPTS;
    let same_place = |register: u64| own + (register - INTERRUPT_DISTRIBUTOR);
    write_register(same_place(GROUPS), u32::MAX);
    for number in [CALL_FROM_ANOTHER_CORE, TIMER_INTERRUPT] {
        write_byte(same_place(PRIORITIES) + u64::from(number), MIDDLE_PRIORITY);
    }
    write_register(same_place(ENABLE), INTERRUPTS_OF_ONE_CORE);
    unsafe {
        asm!(
            "mrs {scratch}, S3_0_C12_C12_5",
            "orr {scratch}, {scratch}, #1",
            "msr S3_0_C12_C12_5, {scratch}",
            "isb",
            "msr S3_0_C4_C6_0, {every_priority}",
            "msr S3_0_C12_C12_4, xzr",
            "msr S3_0_C12_C12_7, {enabled}",
            "isb",
            scratch = out(reg) _,
            every_priority = in(reg) u64::from(ACCEPT_EVERY_PRIORITY),
            enabled = in(reg) 1_u64,
            options(nostack),
        );
    }
}

fn registers_of_core(address: u64) -> u64 {
    let wanted = name_in_controller(address);
    let mut registers = INTERRUPTS_OF_CORES;
    for _ in 0..MOST_CORES {
        if read_register(registers + CORE_ADDRESS) == wanted {
            return registers;
        }
        if read_register(registers + CORE_KIND) & CORE_IS_LAST != 0 {
            break;
        }
        registers += BYTES_PER_CORE;
    }
    panic!("the interrupt controller does not know core {address:#x}");
}

pub fn interrupt_core(core: usize) {
    finish_writes();
    let call = CALLS[core].load(Ordering::Relaxed);
    if is_newer() {
        unsafe { asm!("msr S3_0_C12_C11_5, {}", "isb", in(reg) call, options(nostack)) };
    } else {
        let [first, second, third, fourth, ..] = call.to_le_bytes();
        write_register(
            CALL_CORES,
            u32::from_le_bytes([first, second, third, fourth]),
        );
    }
}

pub fn interrupt_every_core() {
    for core in (0..MOST_CORES).filter(|core| CALLS[*core].load(Ordering::Relaxed) != 0) {
        interrupt_core(core);
    }
}

#[expect(clippy::cast_possible_truncation)]
pub fn enable_device(slot: usize) {
    assert!(slot < DEVICE_SLOTS);
    enable(FIRST_DEVICE_INTERRUPT + slot as u32);
}

#[expect(clippy::cast_possible_truncation)]
pub fn disable_device(slot: usize) {
    assert!(slot < DEVICE_SLOTS);
    let number = FIRST_DEVICE_INTERRUPT + slot as u32;
    write_register(DISABLE + u64::from(number / 32) * 4, 1 << (number % 32));
}

pub fn listen_to_device_again(slot: usize) {
    assert!(slot < DEVICE_SLOTS);
    let number = FIRST_DEVICE_INTERRUPT as usize + slot;
    write_register(ENABLE + number as u64 / 32 * 4, 1 << (number % 32));
}

pub fn enable_button() {
    let register = TRIGGERS + u64::from(BUTTON_INTERRUPT / INTERRUPTS_PER_TRIGGER_REGISTER) * 4;
    let happens_once_per_press = 2 << (BUTTON_INTERRUPT % INTERRUPTS_PER_TRIGGER_REGISTER * 2);
    write_register(register, read_register(register) | happens_once_per_press);
    enable(BUTTON_INTERRUPT);
}

fn enable(number: u32) {
    let in_word = |registers: u64| registers + u64::from(number / 32) * 4;
    let bit = 1 << (number % 32);
    write_byte(PRIORITIES + u64::from(number), MIDDLE_PRIORITY);
    if is_newer() {
        let group = in_word(GROUPS);
        write_register(group, read_register(group) | bit);
        let route = kernel_register::<u64>(ROUTES + u64::from(number) * 8);
        unsafe { route.write_volatile(core_address()) };
    } else {
        let [_, _, own_place, ..] = CALLS[0].load(Ordering::Relaxed).to_le_bytes();
        write_byte(TARGETS + u64::from(number), own_place);
    }
    write_register(in_word(ENABLE), bit);
}

fn write_byte(address: u64, value: u8) {
    unsafe { kernel_register::<u8>(address).write_volatile(value) };
}

pub fn handle(action: impl FnOnce(Interrupt)) {
    let acknowledged = acknowledge();
    let number = acknowledged & NUMBER_MASK;
    if number >= FIRST_SPECIAL_NUMBER {
        return action(Interrupt::Unexpected);
    }
    action(Interrupt::from_number(number));
    if is_newer() {
        unsafe {
            asm!("msr S3_0_C12_C12_1, {}", "isb", in(reg) u64::from(acknowledged), options(nostack));
        }
    } else {
        write_register(INTERFACE_END, acknowledged);
    }
}

fn acknowledge() -> u32 {
    if !is_newer() {
        return read_register(INTERFACE_ACKNOWLEDGE);
    }
    let number: u32;
    unsafe {
        asm!("mrs {:x}, S3_0_C12_C12_0", "dsb sy", out(reg) number, options(nostack));
    }
    number
}
