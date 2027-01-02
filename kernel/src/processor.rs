use crate::board::KERNEL_HAS_OWN_TABLES;
use choscormobile_kcore::capability::ProcessId;
use choscormobile_kcore::guessing::{Identity, Protection};
use choscormobile_kcore::paging::PhysicalPage;
use core::arch::asm;

pub const EXCEPTION_CLASS_SHIFT: u32 = 26;
pub const CLASS_KERNEL_CALL: u64 = 0x15;
pub const CLASS_INSTRUCTION_ACCESS: u64 = 0x20;
pub const CLASS_DATA_ACCESS: u64 = 0x24;
const FAULT_KIND: u64 = 0x3C;
const FORBIDDEN: u64 = 0x0C;
const SCTLR_WRITABLE_MEANS_NEVER_EXECUTE: u64 = 1 << 19;
const SCTLR_KEEP_USER_ACCESS_ON_ENTRY: u64 = 1 << 23;
const USER_MAY_READ_CLOCK: u64 = 1 << 1;
const FLOATING_POINT_ALLOWED: u64 = 0b11 << 20;
const DEBUG_CHANNEL_TRAPPED: u64 = 1 << 12;
const TIMER_ENABLED: u64 = 1;
const TIME_SLICES_PER_SECOND: u64 = 100;
const ADDRESS_SPACE_SHIFT: u32 = 48;
const CACHE_LINE: usize = 16;
const CORE_ADDRESS_MASK: u64 = 0xFF_00FF_FFFF;
const CORE_NUMBER: usize = 0xFF;
const HISTORY_ROUNDS_SHIFT: u32 = 8;

const TCR_NUMBER_FROM_KERNEL_TABLES: u64 = 1 << 22;
#[cfg(feature = "hide")]
const TRANSLATION_FAILED: u64 = 1;

unsafe extern "C" {
    #[cfg(feature = "hide")]
    fn look_with_tables(address: *const u8, tables: u64) -> u64;
    static exception_vectors: u8;
    static exception_vectors_that_replace_history: u8;
    static exception_vectors_that_clear_history: u8;
}

pub fn exception_level() -> u64 {
    let current_el: u64;
    unsafe { asm!("mrs {}, CurrentEL", out(reg) current_el, options(nomem, nostack)) };
    (current_el >> 2) & 0b11
}

pub fn remember_core(number: usize) {
    assert!(number <= CORE_NUMBER);
    unsafe { asm!("msr tpidr_el1, {}", in(reg) number, options(nomem, nostack)) };
}

pub fn this_core() -> usize {
    let remembered: usize;
    unsafe { asm!("mrs {}, tpidr_el1", out(reg) remembered, options(nomem, nostack)) };
    remembered & CORE_NUMBER
}

pub fn identity() -> Identity {
    let (main, features, memory_features, instructions);
    unsafe {
        asm!(
            "mrs {}, midr_el1",
            "mrs {}, id_aa64pfr0_el1",
            "mrs {}, id_aa64mmfr1_el1",
            "mrs {}, id_aa64isar2_el1",
            out(reg) main,
            out(reg) features,
            out(reg) memory_features,
            out(reg) instructions,
            options(nomem, nostack),
        );
    }
    Identity {
        main,
        features,
        memory_features,
        instructions,
    }
}

pub fn protect_from_history_of_users(protection: Protection) {
    let (vectors, rounds) = match protection {
        Protection::NotNeeded => (&raw const exception_vectors, 0),
        Protection::ReplaceHistory { rounds } => (
            &raw const exception_vectors_that_replace_history,
            usize::from(rounds),
        ),
        Protection::ClearHistory => (&raw const exception_vectors_that_clear_history, 0),
    };
    let remembered = this_core() | rounds << HISTORY_ROUNDS_SHIFT;
    unsafe {
        asm!(
            "msr tpidr_el1, {remembered}",
            "msr vbar_el1, {vectors}",
            "isb",
            remembered = in(reg) remembered,
            vectors = in(reg) vectors,
            options(nostack),
        );
    }
}

pub fn at_most(value: u64, most: u64) -> u64 {
    let bounded;
    unsafe {
        asm!(
            "cmp {value}, {most}",
            "csel {bounded}, {value}, {most}, ls",
            "hint #20",
            value = in(reg) value,
            most = in(reg) most,
            bounded = lateout(reg) bounded,
            options(pure, nomem, nostack),
        );
    }
    bounded
}

pub fn core_address() -> u64 {
    let affinity: u64;
    unsafe { asm!("mrs {}, mpidr_el1", out(reg) affinity, options(nomem, nostack)) };
    affinity & CORE_ADDRESS_MASK
}

pub fn finish_writes() {
    unsafe { asm!("dsb ish", options(nostack)) };
}

pub fn clock_ticks() -> u64 {
    let ticks: u64;
    unsafe { asm!("isb", "mrs {}, cntvct_el0", out(reg) ticks, options(nostack)) };
    ticks
}

fn ticks_per_second() -> u64 {
    let frequency: u64;
    unsafe { asm!("mrs {}, cntfrq_el0", out(reg) frequency, options(nomem, nostack)) };
    frequency
}

pub fn ticks_to_ns(ticks: u64) -> u64 {
    let ns = u128::from(ticks) * 1_000_000_000 / u128::from(ticks_per_second().max(1));
    u64::try_from(ns).unwrap_or(u64::MAX)
}

pub fn ticks_in(milliseconds: u64) -> u64 {
    ticks_per_second() / 1000 * milliseconds
}

pub fn wait(milliseconds: u64) {
    let end = clock_ticks() + ticks_in(milliseconds);
    while clock_ticks() < end {
        core::hint::spin_loop();
    }
}

pub fn end_of_time_slice() -> u64 {
    clock_ticks() + ticks_per_second() / TIME_SLICES_PER_SECOND
}

pub fn interrupt_at(ticks: u64) {
    unsafe {
        asm!(
            "msr cntv_cval_el0, {ticks}",
            "msr cntv_ctl_el0, {enabled}",
            "isb",
            ticks = in(reg) ticks,
            enabled = in(reg) TIMER_ENABLED,
            options(nostack),
        );
    }
}

pub fn sleep_until_interrupt() {
    unsafe { asm!("dsb sy", "wfi", options(nostack)) };
}

pub fn allow_users_to_read_the_clock() {
    unsafe {
        asm!("msr cntkctl_el1, {}", "isb", in(reg) USER_MAY_READ_CLOCK, options(nostack));
    }
}

pub fn allow_floating_point() {
    unsafe {
        asm!("msr cpacr_el1, {}", "isb", in(reg) FLOATING_POINT_ALLOWED, options(nostack));
    }
}

pub fn close_side_doors() {
    unsafe {
        asm!(
            "msr mdscr_el1, {debug}",
            "msr pmuserenr_el0, xzr",
            "msr tpidrro_el0, xzr",
            "isb",
            debug = in(reg) DEBUG_CHANNEL_TRAPPED,
            options(nostack),
        );
    }
}

pub fn use_kernel_tables(root: PhysicalPage, empty_user_root: PhysicalPage) {
    unsafe {
        asm!(
            "dsb ish",
            "msr ttbr1_el1, {kernel}",
            "msr ttbr0_el1, {user}",
            "isb",
            "tlbi vmalle1",
            "dsb nsh",
            "isb",
            kernel = in(reg) root.address(),
            user = in(reg) empty_user_root.address(),
            options(nostack),
        );
    }
}

pub fn harden() {
    let mut control: u64;
    unsafe { asm!("mrs {}, sctlr_el1", out(reg) control, options(nomem, nostack)) };
    control |= SCTLR_WRITABLE_MEANS_NEVER_EXECUTE;
    if can_block_kernel_access_to_user_memory() {
        control &= !SCTLR_KEEP_USER_ACCESS_ON_ENTRY;
    }
    unsafe {
        asm!(
            "msr sctlr_el1, {}",
            "isb",
            "tlbi vmalle1",
            "dsb nsh",
            "isb",
            in(reg) control,
            options(nostack),
        );
    }
}

pub fn can_block_kernel_access_to_user_memory() -> bool {
    let features: u64;
    unsafe { asm!("mrs {}, id_aa64mmfr1_el1", out(reg) features, options(nomem, nostack)) };
    (features >> 20) & 0xF != 0
}

const fn address_space_number(process: ProcessId) -> u64 {
    (process.0 as u64 + 1) << ADDRESS_SPACE_SHIFT
}

pub const fn tables_outside(process: ProcessId, root: PhysicalPage) -> u64 {
    root.address() | address_space_number(process)
}

pub fn count_translations_by_kernel_tables() {
    unsafe {
        asm!(
            "mrs {control}, tcr_el1",
            "orr {control}, {control}, {number_from_kernel_tables}",
            "msr tcr_el1, {control}",
            "isb",
            "tlbi vmalle1",
            "dsb nsh",
            "isb",
            control = out(reg) _,
            number_from_kernel_tables = in(reg) TCR_NUMBER_FROM_KERNEL_TABLES,
            options(nostack),
        );
    }
}

#[cfg(feature = "hide")]
pub fn is_visible_with(tables: PhysicalPage, address: *const u8) -> bool {
    unsafe { look_with_tables(address, tables.address()) & TRANSLATION_FAILED == 0 }
}

pub fn use_user_tables(process: ProcessId, root: PhysicalPage) {
    let number = if KERNEL_HAS_OWN_TABLES {
        0
    } else {
        address_space_number(process)
    };
    let value = root.address() | number;
    unsafe { asm!("dsb ishst", "msr ttbr0_el1, {}", "isb", in(reg) value, options(nostack)) };
}

pub fn leave_user_tables(empty_root: PhysicalPage) {
    unsafe {
        asm!("msr ttbr0_el1, {}", "isb", in(reg) empty_root.address(), options(nostack));
    }
}

pub fn forget_user_tables(process: ProcessId, empty_root: PhysicalPage) {
    unsafe {
        asm!(
            "msr ttbr0_el1, {empty}",
            "isb",
            empty = in(reg) empty_root.address(),
            options(nostack),
        );
    }
    forget_addresses_of(process);
}

pub fn forget_addresses_of(process: ProcessId) {
    unsafe {
        asm!(
            "dsb ishst",
            "tlbi aside1is, {space}",
            "dsb ish",
            "isb",
            space = in(reg) address_space_number(process),
            options(nostack),
        );
    }
    if KERNEL_HAS_OWN_TABLES {
        unsafe { asm!("tlbi aside1is, xzr", "dsb ish", "isb", options(nostack)) };
    }
}

pub fn publish_page_table_change() {
    unsafe { asm!("dsb ishst", "isb", options(nostack)) };
}

pub fn publish_code(start: *const u8, length: usize) {
    for offset in (0..length).step_by(CACHE_LINE) {
        unsafe {
            asm!("dc cvau, {}", in(reg) start.wrapping_add(offset), options(nostack));
        }
    }
    unsafe { asm!("dsb ish", "ic ialluis", "dsb ish", "isb", options(nostack)) };
}

pub fn exception_cause() -> u64 {
    let syndrome: u64;
    unsafe { asm!("mrs {}, esr_el1", out(reg) syndrome, options(nomem, nostack)) };
    syndrome
}

pub const fn was_only_forbidden(cause: u64) -> bool {
    matches!(
        cause >> EXCEPTION_CLASS_SHIFT,
        CLASS_DATA_ACCESS | CLASS_INSTRUCTION_ACCESS
    ) && cause & FAULT_KIND == FORBIDDEN
}

pub fn fault_address() -> u64 {
    let address: u64;
    unsafe { asm!("mrs {}, far_el1", out(reg) address, options(nomem, nostack)) };
    address
}
