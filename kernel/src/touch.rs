use crate::board::{self, DEVICE_SLOT_BYTES, DEVICE_SLOTS, FIRST_DEVICE_SLOT};
use crate::manifest::{TOUCH_DESCRIPTORS, TOUCH_EVENTS, TOUCH_RECYCLED};
use crate::memory::kernel_register;
use choscormobile_touch::layout::{
    AVAILABLE_INDEX_OFFSET, AVAILABLE_RING_OFFSET, EVENT_BYTES, EVENTS, EVENTS_OFFSET,
};
use core::arch::asm;
use core::mem::size_of;
use core::sync::atomic::{AtomicUsize, Ordering};

const MAGIC: u64 = 0x000;
const VERSION: u64 = 0x004;
const KIND: u64 = 0x008;
const DRIVER_FEATURES: u64 = 0x020;
const DRIVER_FEATURES_HALF: u64 = 0x024;
const QUEUE: u64 = 0x030;
const QUEUE_MOST_ENTRIES: u64 = 0x034;
const QUEUE_ENTRIES: u64 = 0x038;
const QUEUE_READY: u64 = 0x044;
const QUEUE_NOTIFY: u64 = 0x050;
const INTERRUPT_STATUS: u64 = 0x060;
const INTERRUPT_ACKNOWLEDGE: u64 = 0x064;
const STATUS: u64 = 0x070;
const DESCRIPTORS_ADDRESS: u64 = 0x080;
const AVAILABLE_ADDRESS: u64 = 0x090;
const USED_ADDRESS: u64 = 0x0A0;

const VIRTIO_MAGIC: u32 = 0x7472_6976;
const MODERN_VERSION: u32 = 2;
const INPUT_KIND: u32 = 18;
const MODERN_INTERFACE: u32 = 1;
const ACKNOWLEDGED: u32 = 1;
const DRIVER_PRESENT: u32 = 1 << 1;
const DRIVER_READY: u32 = 1 << 2;
const FEATURES_AGREED: u32 = 1 << 3;
const DEVICE_WRITES: u64 = 2;
const DESCRIPTOR_BYTES: usize = 16;
const EVENT_QUEUE: u32 = 0;
const NO_DEVICE: usize = usize::MAX;

static SLOT: AtomicUsize = AtomicUsize::new(NO_DEVICE);

const _: () = assert!(EVENTS.is_power_of_two());

fn register(slot: usize, offset: u64) -> *mut u32 {
    assert!(slot < DEVICE_SLOTS);
    kernel_register(FIRST_DEVICE_SLOT + slot as u64 * DEVICE_SLOT_BYTES + offset)
}

fn read(slot: usize, offset: u64) -> u32 {
    unsafe { register(slot, offset).read_volatile() }
}

fn write(slot: usize, offset: u64, value: u32) {
    unsafe { register(slot, offset).write_volatile(value) };
}

#[expect(clippy::cast_possible_truncation)]
fn write_address(slot: usize, offset: u64, address: u64) {
    write(slot, offset, address as u32);
    write(slot, offset + 4, (address >> 32) as u32);
}

fn is_touch(slot: usize) -> bool {
    read(slot, MAGIC) == VIRTIO_MAGIC
        && read(slot, VERSION) == MODERN_VERSION
        && read(slot, KIND) == INPUT_KIND
}

pub fn start() {
    let Some(slot) = (0..DEVICE_SLOTS).find(|slot| is_touch(*slot)) else {
        return;
    };
    write(slot, STATUS, 0);
    write(slot, STATUS, ACKNOWLEDGED | DRIVER_PRESENT);
    write(slot, DRIVER_FEATURES_HALF, 0);
    write(slot, DRIVER_FEATURES, 0);
    write(slot, DRIVER_FEATURES_HALF, 1);
    write(slot, DRIVER_FEATURES, MODERN_INTERFACE);
    let agreed = ACKNOWLEDGED | DRIVER_PRESENT | FEATURES_AGREED;
    write(slot, STATUS, agreed);
    write(slot, QUEUE, EVENT_QUEUE);
    let entries = u32::from(EVENTS);
    if read(slot, STATUS) != agreed || read(slot, QUEUE_MOST_ENTRIES) < entries {
        write(slot, STATUS, 0);
        return;
    }
    offer_every_buffer();
    write(slot, QUEUE_ENTRIES, entries);
    let used = TOUCH_EVENTS.first_page().address();
    write_address(
        slot,
        DESCRIPTORS_ADDRESS,
        TOUCH_DESCRIPTORS.first_page().address(),
    );
    write_address(
        slot,
        AVAILABLE_ADDRESS,
        TOUCH_RECYCLED.first_page().address(),
    );
    write_address(slot, USED_ADDRESS, used);
    write(slot, QUEUE_READY, 1);
    write(slot, STATUS, agreed | DRIVER_READY);
    write(slot, QUEUE_NOTIFY, EVENT_QUEUE);
    SLOT.store(slot, Ordering::Relaxed);
    board::enable_device_interrupt(slot);
}

fn offer_every_buffer() {
    let descriptors = TOUCH_DESCRIPTORS.first_page().address();
    let available = TOUCH_RECYCLED.first_page().address();
    let events = TOUCH_EVENTS.first_page().address() + EVENTS_OFFSET as u64;
    for event in 0..EVENTS {
        let number = usize::from(event);
        let descriptor = descriptors + (number * DESCRIPTOR_BYTES) as u64;
        let entry = available + (AVAILABLE_RING_OFFSET + number * size_of::<u16>()) as u64;
        store(descriptor, events + (number * EVENT_BYTES) as u64);
        store(descriptor + 8, EVENT_BYTES as u64 | DEVICE_WRITES << 32);
        store(entry, event);
    }
    wait_for_memory();
    store(available + AVAILABLE_INDEX_OFFSET as u64, EVENTS);
    wait_for_memory();
}

fn store<Value>(physical: u64, value: Value) {
    unsafe { kernel_register::<Value>(physical).write_volatile(value) };
}

fn wait_for_memory() {
    unsafe { asm!("dsb sy", options(nostack)) };
}

pub fn take_interrupt(slot: usize) -> bool {
    let is_running = slot < DEVICE_SLOTS && SLOT.load(Ordering::Relaxed) == slot;
    if is_running {
        write(slot, INTERRUPT_ACKNOWLEDGE, read(slot, INTERRUPT_STATUS));
        write(slot, QUEUE_NOTIFY, EVENT_QUEUE);
    }
    is_running
}

pub fn is_running() -> bool {
    SLOT.load(Ordering::Relaxed) != NO_DEVICE
}
