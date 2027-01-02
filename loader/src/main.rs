#![no_std]
#![no_main]

use choscormobile_kcore::device_tree::{HEADER_BYTES, memory, taken_memory, total_size};
use choscormobile_slots::Slot;
use choscormobile_slots::counter::{MOST_AGE, least_age, raise};
use choscormobile_slots::flash::Flash;
use choscormobile_slots::layout::{BYTES_OF_SLOT, COUNTER, marks_of, system_in};
use choscormobile_slots::marks::{Marks, count_try};
use choscormobile_slots::order::{Copy, order_to_try};
use choscormobile_slots::running::Running;
use choscormobile_startup::install::MOST_SYSTEM_BYTES;
use choscormobile_startup::place::place_for;
use choscormobile_startup::{BYTES_BEFORE_SYSTEM, Claim, MAKER_BYTES, Maker, Refusal, trusted};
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
const MEMORY_OF_SYSTEM: u64 = 232 << 20;
const ALIGNMENT: u64 = 2 << 20;
const SERIAL_DATA: usize = 0x0900_0000;
const SERIAL_FLAGS: usize = 0x0900_0018;
const SERIAL_TRANSMIT_FULL: u32 = 1 << 5;
const TRUSTED_MAKER: &[u8; MAKER_BYTES] = include_bytes!(concat!(env!("OUT_DIR"), "/maker"));
const EL2: u64 = 2 << 2;
const PSCI_SYSTEM_OFF: u64 = 0x8400_0008;

const FLASH: usize = 0x0400_0000;

unsafe extern "C" {
    static __loader_start: u8;
    static __loader_end: u8;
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

#[repr(C)]
struct Choice {
    start: usize,
    running: u64,
}

#[unsafe(no_mangle)]
extern "C" fn choose_system(description: usize) -> Choice {
    let description = if description == 0 {
        USUAL_DESCRIPTION
    } else {
        description
    };
    let Some(description) = description_at(description) else {
        refuse("the phone does not say what memory it has")
    };
    let Some(place) = choose_place(description) else {
        refuse("there is no room for the system")
    };
    flash_at(0).make_readable();
    for slot in order_to_try(Slot::EVERY.map(copy_in)) {
        let problem = match load(slot, place) {
            Ok((running, works)) => {
                say_about(slot, "is signed by its maker");
                write(if works { "\n" } else { ", and is on trial\n" });
                move_description(description, place);
                return Choice {
                    start: place + BYTES_BEFORE_KERNEL,
                    running: running.to_word(),
                };
            }
            Err(Problem::Missing) => "is empty",
            Err(Problem::TooLarge) => "is too large",
            Err(Problem::Refused(Refusal::Unsigned)) => "is not signed",
            Err(Problem::Refused(Refusal::Changed)) => "was changed, or someone else signed it",
            Err(Problem::Refused(Refusal::Outdated)) => "is older than one that worked here",
            Err(Problem::CounterFull) => "has an age that the counter can't hold",
        };
        say_about(slot, problem);
        write("\n");
    }
    refuse("no copy of the system can be used")
}

enum Problem {
    Missing,
    TooLarge,
    Refused(Refusal),
    CounterFull,
}

const fn flash_at(offset: usize) -> Flash {
    unsafe { Flash::at(FLASH + offset) }
}

fn system_at(slot: Slot, length: usize) -> &'static [u8] {
    assert!(length <= BYTES_OF_SLOT);
    let start = ptr::with_exposed_provenance(FLASH + system_in(slot));
    unsafe { slice::from_raw_parts(start, length) }
}

fn copy_in(slot: Slot) -> Option<Copy> {
    let claim = Claim::read(system_at(slot, BYTES_BEFORE_SYSTEM))?;
    Some(Copy {
        version: claim.version,
        marks: Marks::read(&flash_at(marks_of(slot))),
    })
}

fn load(slot: Slot, place: usize) -> Result<(Running, bool), Problem> {
    let claim = Claim::read(system_at(slot, BYTES_BEFORE_SYSTEM)).ok_or(Problem::Missing)?;
    let length = usize::try_from(claim.image_bytes())
        .ok()
        .filter(|length| *length <= BYTES_BEFORE_SYSTEM + MOST_SYSTEM_BYTES)
        .ok_or(Problem::TooLarge)?;
    let image = unsafe {
        let start = place + BYTES_BEFORE_KERNEL - BYTES_BEFORE_SYSTEM;
        let copy = ptr::with_exposed_provenance_mut::<u8>(start);
        copy.copy_from_nonoverlapping(system_at(slot, length).as_ptr(), length);
        slice::from_raw_parts(copy, length)
    };
    let mut counter = flash_at(COUNTER);
    let maker = Maker::from_bytes(TRUSTED_MAKER);
    let system = trusted(image, &maker, least_age(&counter)).map_err(Problem::Refused)?;
    let mut marks = flash_at(marks_of(slot));
    let Marks { works, .. } = Marks::read(&marks);
    let age = u16::try_from(system.age)
        .ok()
        .filter(|_| system.age <= MOST_AGE)
        .ok_or(Problem::CounterFull)?;
    if works && !raise(&mut counter, system.age) {
        return Err(Problem::CounterFull);
    }
    if !works {
        count_try(&mut marks);
    }
    let running = Running {
        slot,
        age,
        version: system.version,
    };
    Ok((running, works))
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

fn say_about(slot: Slot, text: &str) {
    say(match slot {
        Slot::First => "copy 1 of the system ",
        Slot::Second => "copy 2 of the system ",
    });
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
