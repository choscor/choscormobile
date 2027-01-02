#![no_std]
#![no_main]

mod board;
#[cfg(feature = "census")]
mod census;
mod delivery;
mod disk;
mod firmware_settings;
mod interrupts;
mod kernel;
mod lock;
mod log;
mod manifest;
mod memory;
mod netcard;
mod phone;
mod processor;
mod programs;
mod screen;
mod seed;
mod sound;
mod systems;
mod touch;
mod vectors;
mod virtio;

use board::KERNEL_HAS_OWN_TABLES;
use choscormobile_kcore::capability::ProcessId;
use choscormobile_kcore::guessing::{Protection, protection_for};
use choscormobile_notice::SECONDS_TO_READ_A_FAILURE;
use core::arch::global_asm;
use core::fmt::Write as _;
use core::panic::PanicInfo;
use core::ptr::addr_of_mut;
use core::sync::atomic::{AtomicBool, Ordering};
use kernel::{Context, Kernel, Memory};
use lock::{Guard, Locked, MOST_CORES};
use phone::Description;

global_asm!(include_str!("boot.s"));
global_asm!(include_str!("copy.s"));
global_asm!(
    ".equ KERNEL_HAS_OWN_TABLES, {own_tables}",
    ".equ TABLE_OUTSIDE, {table_outside}",
    include_str!("exceptions.s"),
    own_tables = const KERNEL_HAS_OWN_TABLES as u32,
    table_outside = const memory::TABLE_OUTSIDE,
);

const SYNCHRONOUS: u64 = 0;
const INTERRUPT: u64 = 1;

static HAS_FAILED: AtomicBool = AtomicBool::new(false);

static mut MEMORY: Memory = Memory::new();
static KERNEL: Locked<Kernel> = Locked::new(Kernel::new(unsafe { &mut *addr_of_mut!(MEMORY) }));

unsafe extern "C" {
    static _start_other_core: u8;
    fn enter_first_process(context: *const Context, stack_top: u64) -> !;
}

fn enter_kernel(core: usize) -> Guard<'static, Kernel> {
    let mut kernel = KERNEL.lock(core);
    let waited = kernel.waited;
    kernel.enter(core, waited);
    kernel
}

fn run_a_process(
    mut kernel: Guard<'static, Kernel>,
    context: &mut Context,
    mut preferred: Option<ProcessId>,
) {
    let core = processor::this_core();
    while !kernel.resume(context, preferred.take()) {
        drop(kernel);
        processor::sleep_until_interrupt();
        kernel = enter_kernel(core);
        kernel.handle_interrupt_while_idle();
    }
}

fn prepare_core(number: usize, protection: Protection) {
    processor::remember_core(number);
    processor::protect_from_history_of_users(protection);
    processor::use_kernel_tables(memory::kernel_root(), memory::empty_user_root());
    processor::harden();
    if KERNEL_HAS_OWN_TABLES {
        processor::count_translations_by_kernel_tables();
    }
    processor::allow_floating_point();
    processor::close_side_doors();
    processor::allow_users_to_read_the_clock();
}

fn start_running(core: usize, mut kernel: Guard<'static, Kernel>) -> ! {
    interrupts::listen_on_this_core(core);
    kernel.start_core();
    let mut context = Context::EMPTY;
    run_a_process(kernel, &mut context, None);
    unsafe { enter_first_process(&raw const context, memory::stack_top(core)) }
}

fn start_other_cores(addresses: &[Option<u64>]) -> usize {
    let entry = memory::physical_address(&raw const _start_other_core);
    let cores = (1..MOST_CORES).zip(addresses.iter().flatten());
    cores
        .filter(|(core, address)| board::start_core(**address, entry, memory::stack_top(*core)))
        .count()
}

#[unsafe(no_mangle)]
extern "C" fn kernel_main(
    start_ticks: u64,
    starting_level: u64,
    moved_by: u64,
    running_slot: u64,
) -> ! {
    systems::remember_running(running_slot);
    memory::remember_move(moved_by);
    board::remember_firmware_call(starting_level == 2);
    memory::build_kernel_tables();
    let protection = protection_for(processor::identity(), KERNEL_HAS_OWN_TABLES);
    prepare_core(0, protection.expect(
        "apps could learn what the kernel knows on this processor, and the kernel can't prevent it",
    ));
    let phone = Description::read(starting_level);
    board::remember_firmware_call(phone.firmware_is_above_hypervisor);
    interrupts::start(phone.has_newer_interrupts);
    interrupts::listen_on_this_core(0);
    #[cfg(feature = "hide")]
    memory::assert_processes_cannot_see_the_kernel();

    let mut kernel = enter_kernel(0);
    kernel.set_slow_cores(phone.slow_cores);
    kernel.set_randomness(seed::take());
    kernel.read_real_time();
    kernel.start_every_process();
    let boot_ns = processor::ticks_to_ns(processor::clock_ticks() - start_ticks);

    let mut out = board::Serial;
    let level = processor::exception_level();
    let _ = writeln!(out, "\nChoscorMobile kernel");
    let _ = writeln!(
        out,
        "  privilege level : EL{level}, started at EL{starting_level}"
    );
    let _ = writeln!(out, "  memory : from {:#x}", memory::start());
    let _ = writeln!(out, "METRIC boot_ns {boot_ns}");
    let _ = writeln!(out, "METRIC loaded_bytes {}", memory::image_bytes_loaded());
    let _ = writeln!(
        out,
        "METRIC memory_bytes {}",
        memory::image_bytes_in_memory()
    );
    interrupts::enable_button();
    let cores = 1 + start_other_cores(&phone.other_cores);
    let slow = phone.slow_cores.iter().filter(|slow| **slow).count();
    let _ = writeln!(out, "  cores : {cores}, slow : {slow}");
    start_running(0, kernel)
}

#[unsafe(no_mangle)]
extern "C" fn other_core_main(own_stack_top: u64) -> ! {
    let core = (1..MOST_CORES).find(|core| memory::stack_top(*core) == own_stack_top);
    let core = core.expect("a core starts with a stack of its own");
    let Some(protection) = protection_for(processor::identity(), KERNEL_HAS_OWN_TABLES) else {
        board::stop_this_core()
    };
    prepare_core(core, protection);
    start_running(core, enter_kernel(core))
}

#[unsafe(no_mangle)]
extern "C" fn handle_user_exception(context: &mut Context, reason: u64) {
    let mut kernel = enter_kernel(processor::this_core());
    let preferred = match reason {
        SYNCHRONOUS => kernel.handle_synchronous(context),
        INTERRUPT => kernel.handle_interrupt(),
        _ => panic!("unexpected exception from a process"),
    };
    run_a_process(kernel, context, preferred);
}

#[unsafe(no_mangle)]
extern "C" fn handle_kernel_fault(cause: u64, instruction: u64, address: u64) -> ! {
    panic!("kernel fault: cause {cause:#x} at {instruction:#x}, address {address:#x}");
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    let _ = writeln!(board::Serial, "\nKERNEL PANIC: {info}");
    if !HAS_FAILED.swap(true, Ordering::Relaxed) {
        interrupts::interrupt_every_core();
        if screen::show_failure(info) {
            processor::wait(SECONDS_TO_READ_A_FAILURE * 1000);
        }
    }
    board::power_off()
}
