use crate::board::{DEVICE_SLOT_BYTES, DEVICE_SLOTS, FIRST_DEVICE_SLOT};
use crate::interrupts;
use crate::memory::{kernel_memory, kernel_register};
use core::arch::asm;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const MAGIC: u64 = 0x000;
const VERSION: u64 = 0x004;
const KIND: u64 = 0x008;
const DEVICE_FEATURES: u64 = 0x010;
const DEVICE_FEATURES_HALF: u64 = 0x014;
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
const SETTINGS: u64 = 0x100;

const VIRTIO_MAGIC: u32 = 0x7472_6976;
const MODERN_VERSION: u32 = 2;
const MODERN_INTERFACE: u32 = 1;
const ACKNOWLEDGED: u32 = 1;
const DRIVER_PRESENT: u32 = 1 << 1;
const DRIVER_READY: u32 = 1 << 2;
const FEATURES_AGREED: u32 = 1 << 3;
const NO_DEVICE: usize = usize::MAX;

const DESCRIPTOR_BYTES: u64 = 16;
const HAS_NEXT: u64 = 1;
const DEVICE_WRITES: u64 = 2;

#[derive(Clone, Copy)]
pub enum Kind {
    Network = 1,
    Disk = 2,
    Input = 18,
    Sound = 25,
}

#[derive(Clone, Copy)]
pub enum Direction {
    DeviceReads,
    DeviceWrites,
}

pub struct Queue {
    pub entries: u16,
    pub descriptors: u64,
    pub available: u64,
    pub used: u64,
}

impl Queue {
    pub fn describe(
        &self,
        number: u16,
        buffer: u64,
        bytes: usize,
        direction: Direction,
        next: Option<u16>,
    ) {
        assert!(number < self.entries && next.is_none_or(|next| next < self.entries));
        let writes = match direction {
            Direction::DeviceReads => 0,
            Direction::DeviceWrites => DEVICE_WRITES,
        };
        let flags = writes | if next.is_some() { HAS_NEXT } else { 0 };
        let descriptor = self.descriptors + u64::from(number) * DESCRIPTOR_BYTES;
        store(descriptor, buffer);
        store(
            descriptor + 8,
            bytes as u64 | flags << 32 | u64::from(next.unwrap_or(0)) << 48,
        );
    }
}

pub struct Device {
    slot: AtomicUsize,
    is_muted: AtomicBool,
}

impl Device {
    pub const fn absent() -> Self {
        Self {
            slot: AtomicUsize::new(NO_DEVICE),
            is_muted: AtomicBool::new(false),
        }
    }

    fn slot(&self) -> Option<usize> {
        Some(self.slot.load(Ordering::Relaxed)).filter(|slot| *slot != NO_DEVICE)
    }

    pub fn start(&self, kind: Kind, features: u32, queues: &[(u32, &Queue)]) -> bool {
        let Some(slot) = (0..DEVICE_SLOTS).find(|slot| is_present(*slot, kind)) else {
            return false;
        };
        reset(slot);
        write(slot, STATUS, ACKNOWLEDGED | DRIVER_PRESENT);
        write(slot, DEVICE_FEATURES_HALF, 0);
        let offers_every_feature = read(slot, DEVICE_FEATURES) & features == features;
        write(slot, DRIVER_FEATURES_HALF, 0);
        write(slot, DRIVER_FEATURES, features);
        write(slot, DRIVER_FEATURES_HALF, 1);
        write(slot, DRIVER_FEATURES, MODERN_INTERFACE);
        let agreed = ACKNOWLEDGED | DRIVER_PRESENT | FEATURES_AGREED;
        write(slot, STATUS, agreed);
        let is_ready = offers_every_feature
            && read(slot, STATUS) == agreed
            && queues.iter().all(|queue| offer(slot, queue));
        if !is_ready {
            reset(slot);
            return false;
        }
        write(slot, STATUS, agreed | DRIVER_READY);
        self.slot.store(slot, Ordering::Relaxed);
        self.is_muted.store(false, Ordering::Relaxed);
        interrupts::enable_device(slot);
        true
    }

    pub fn stop(&self) {
        if let Some(slot) = self.slot() {
            interrupts::disable_device(slot);
            reset(slot);
            self.slot.store(NO_DEVICE, Ordering::Relaxed);
        }
    }

    pub fn look_at_queue(&self, number: u32) -> bool {
        let Some(slot) = self.slot() else {
            return false;
        };
        wait_for_memory();
        write(slot, QUEUE_NOTIFY, number);
        true
    }

    pub fn take_interrupt(&self, slot: usize) -> bool {
        let is_ours = self.slot() == Some(slot);
        if is_ours {
            write(slot, INTERRUPT_ACKNOWLEDGE, read(slot, INTERRUPT_STATUS));
            interrupts::disable_device(slot);
            self.is_muted.store(true, Ordering::Relaxed);
        }
        is_ours
    }

    pub fn listen_again(&self) {
        if self.is_muted.swap(false, Ordering::Relaxed)
            && let Some(slot) = self.slot()
        {
            interrupts::listen_to_device_again(slot);
        }
    }

    pub fn first_setting(&self) -> u64 {
        self.slot().map_or(0, |slot| {
            u64::from(read(slot, SETTINGS)) | u64::from(read(slot, SETTINGS + 4)) << 32
        })
    }
}

fn offer(slot: usize, (number, queue): &(u32, &Queue)) -> bool {
    write(slot, QUEUE, *number);
    let entries = u32::from(queue.entries);
    if read(slot, QUEUE_MOST_ENTRIES) < entries {
        return false;
    }
    write(slot, QUEUE_ENTRIES, entries);
    write_address(slot, DESCRIPTORS_ADDRESS, queue.descriptors);
    write_address(slot, AVAILABLE_ADDRESS, queue.available);
    write_address(slot, USED_ADDRESS, queue.used);
    wait_for_memory();
    write(slot, QUEUE_READY, 1);
    true
}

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

fn is_present(slot: usize, kind: Kind) -> bool {
    read(slot, MAGIC) == VIRTIO_MAGIC
        && read(slot, VERSION) == MODERN_VERSION
        && read(slot, KIND) == kind as u32
}

fn reset(slot: usize) {
    write(slot, STATUS, 0);
    while read(slot, STATUS) != 0 {
        core::hint::spin_loop();
    }
}

pub fn store<Value>(physical: u64, value: Value) {
    unsafe { kernel_memory::<Value>(physical).write_volatile(value) };
}

pub fn load<Value: Copy>(physical: u64) -> Value {
    unsafe { kernel_memory::<Value>(physical).read_volatile() }
}

pub fn wait_for_memory() {
    unsafe { asm!("dsb sy", options(nostack)) };
}
