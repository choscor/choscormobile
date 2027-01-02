#![no_std]
#![no_main]

use choscormobile_kcore::device_tree::{HEADER_BYTES, memory, taken_memory, total_size};
use choscormobile_settings::Settings;
use choscormobile_startup::counter::{OneWayBits, least_age, raise};
use choscormobile_startup::place::place_for;
use choscormobile_startup::{BYTES_BEFORE_SYSTEM, MAKER_BYTES, Maker, Refusal, trusted};
use core::alloc::{GlobalAlloc, Layout};
use core::arch::{asm, global_asm};
use core::ops::Range;
use core::panic::PanicInfo;
use core::ptr::addr_of;
use core::{ptr, slice};

global_asm!(include_str!("boot.s"));

const USUAL_DESCRIPTION: usize = 0x4000_0000;
const MOST_DESCRIPTION_BYTES: usize = BYTES_BEFORE_KERNEL - BYTES_BEFORE_SYSTEM;
const BYTES_BEFORE_KERNEL: usize = 2 << 20;
const MOST_SYSTEM_BYTES: usize = 6 << 20;
const MEMORY_OF_SYSTEM: u64 = 232 << 20;
const ALIGNMENT: u64 = 2 << 20;
const SETTINGS: usize = 0x0902_0000;
const SERIAL_DATA: usize = 0x0900_0000;
const SERIAL_FLAGS: usize = 0x0900_0018;
const SERIAL_TRANSMIT_FULL: u32 = 1 << 5;
const SYSTEM_FILE: &[u8] = b"opt/choscormobile/system";
const TRUSTED_MAKER: &[u8; MAKER_BYTES] = include_bytes!(concat!(env!("OUT_DIR"), "/maker"));
const EL2: u64 = 2 << 2;
const PSCI_SYSTEM_OFF: u64 = 0x8400_0008;

const COUNTER: usize = 0x0400_0000;
const PROGRAM_WORD: u32 = 0x0040_0040;
const READ_WORDS: u32 = 0x00FF_00FF;
const IS_DONE: u32 = 0x0080_0080;

unsafe extern "C" {
    static __loader_start: u8;
    static __loader_end: u8;
}

struct Flash;

impl Flash {
    const fn word(number: usize) -> *mut u32 {
        ptr::with_exposed_provenance_mut(COUNTER + number * size_of::<u32>())
    }
}

impl OneWayBits for Flash {
    fn read(&self, word: usize) -> u32 {
        unsafe { Self::word(word).read_volatile() }
    }

    fn clear(&mut self, word: usize, kept: u32) {
        let place = Self::word(word);
        unsafe {
            place.write_volatile(PROGRAM_WORD);
            place.write_volatile(kept);
            while place.read_volatile() & IS_DONE != IS_DONE {}
            place.write_volatile(READ_WORDS);
        }
    }
}

struct NoHeap;

unsafe impl GlobalAlloc for NoHeap {
    unsafe fn alloc(&self, _: Layout) -> *mut u8 {
        ptr::null_mut()
    }

    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}

#[global_allocator]
static HEAP: NoHeap = NoHeap;

#[unsafe(no_mangle)]
extern "C" fn choose_system(description: usize) -> usize {
    let description = if description == 0 {
        USUAL_DESCRIPTION
    } else {
        description
    };
    match load(description) {
        Ok(start) => {
            say("the system is signed by its maker\n");
            start
        }
        Err(Problem::NoDescription) => refuse("the phone does not say what memory it has"),
        Err(Problem::NoRoom) => refuse("there is no room for the system"),
        Err(Problem::Missing) => refuse("there is no system"),
        Err(Problem::TooLarge) => refuse("the system is too large"),
        Err(Problem::Refused(Refusal::Unsigned)) => refuse("the system is not signed"),
        Err(Problem::Refused(Refusal::Changed)) => {
            refuse("the system was changed, or someone else signed it")
        }
        Err(Problem::Refused(Refusal::Outdated)) => {
            refuse("the system is older than one that ran here")
        }
        Err(Problem::CounterFull) => refuse("the counter can't hold the age of the system"),
    }
}

enum Problem {
    NoDescription,
    NoRoom,
    Missing,
    TooLarge,
    Refused(Refusal),
    CounterFull,
}

fn description_at(start: usize) -> Option<&'static [u8]> {
    let start = ptr::with_exposed_provenance(start);
    let header = unsafe { slice::from_raw_parts(start, HEADER_BYTES) };
    let length = total_size(header).filter(|length| *length <= MOST_DESCRIPTION_BYTES)?;
    Some(unsafe { slice::from_raw_parts(start, length) })
}

fn choose_place(description: &'static [u8]) -> Option<usize> {
    let loader = addr_of!(__loader_start) as u64..addr_of!(__loader_end) as u64;
    let given = description.as_ptr_range();
    let given = given.start as u64..given.end as u64;
    let room = |taken: [Range<u64>; 2]| {
        let taken = taken_memory(description).chain(taken);
        place_for(MEMORY_OF_SYSTEM, ALIGNMENT, memory(description), &taken)
    };
    let can_be_filled = |place: &u64| {
        let filled = *place..*place + (BYTES_BEFORE_KERNEL + MOST_SYSTEM_BYTES) as u64;
        let is_apart = |other: &Range<u64>| other.end <= filled.start || filled.end <= other.start;
        is_apart(&loader) && (given.start == *place || is_apart(&given))
    };
    let place = room([0..0, 0..0])
        .filter(can_be_filled)
        .or_else(|| room([loader.clone(), given.clone()]))?;
    usize::try_from(place).ok()
}

fn load(description: usize) -> Result<usize, Problem> {
    let description = description_at(description).ok_or(Problem::NoDescription)?;
    let place = choose_place(description).ok_or(Problem::NoRoom)?;
    let registers = ptr::with_exposed_provenance_mut(SETTINGS);
    let settings = unsafe { Settings::new(registers, |pointer| pointer as u64) };
    let file = settings.find(SYSTEM_FILE).ok_or(Problem::Missing)?;
    let size = usize::try_from(file.size()).map_err(|_| Problem::TooLarge)?;
    if size > MOST_SYSTEM_BYTES + BYTES_BEFORE_SYSTEM {
        return Err(Problem::TooLarge);
    }
    let start = place + BYTES_BEFORE_KERNEL;
    let image_start = start - BYTES_BEFORE_SYSTEM;
    let image = unsafe {
        file.read_into(image_start as u64);
        slice::from_raw_parts(ptr::with_exposed_provenance(image_start), size)
    };
    let maker = Maker::from_bytes(TRUSTED_MAKER);
    let system = trusted(image, &maker, least_age(&Flash)).map_err(Problem::Refused)?;
    if !raise(&mut Flash, system.age) {
        return Err(Problem::CounterFull);
    }
    move_description(description, place);
    Ok(start)
}

fn move_description(description: &'static [u8], place: usize) {
    let (start, length) = (description.as_ptr().expose_provenance(), description.len());
    if start == place {
        return;
    }
    unsafe {
        let given = ptr::with_exposed_provenance_mut::<u8>(start);
        given.copy_to(ptr::with_exposed_provenance_mut(place), length);
        given.write_bytes(0, length);
    }
}

fn say(text: &str) {
    write("  [loader] ");
    write(text);
}

fn write(text: &str) {
    let flags = ptr::with_exposed_provenance::<u32>(SERIAL_FLAGS);
    let data = ptr::with_exposed_provenance_mut::<u32>(SERIAL_DATA);
    for byte in text.bytes() {
        unsafe {
            while flags.read_volatile() & SERIAL_TRANSMIT_FULL != 0 {}
            data.write_volatile(u32::from(byte));
        }
    }
}

fn refuse(problem: &str) -> ! {
    say(problem);
    write(", so nothing was started\n");
    power_off()
}

fn power_off() -> ! {
    let level: u64;
    unsafe {
        asm!("mrs {}, CurrentEL", out(reg) level, options(nomem, nostack));
        if level == EL2 {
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

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    refuse("the loader failed")
}
