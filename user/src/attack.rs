use crate::kernel::{give_pages_back, map_memory};
use crate::layout::{CONSOLE_DEVICE, PRIVATE_VIEW, SCRATCH_PAGES, SECRET_PAGE, SHARED_VIEW};
use crate::registers::fill_registers_and_never_yield;
use crate::thread::set_thread_pointer;
use choscormobile_kcore::system::Status;
use core::arch::asm;
use core::ptr::addr_of;

const KERNEL_IMAGE: usize = 0xFFFF_FF80_4020_0000;
const KERNEL_FRAME_POOL: usize = 0xFFFF_FF80_4100_0000;
const SERIAL_PORT: usize = 0x0900_0000;
const KERNEL_IMAGE_PHYSICAL: usize = 0x4020_0000;
const STACK_TOP: usize = 0x7000_0000;
const STACK_PAGES: usize = 4;

static CONSTANT: u64 = 0x436F_6E73_7461_6E74;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Attack {
    ReadKernelCode,
    WriteKernelMemory,
    ReadAnotherProcess,
    ReadPhysicalAddress,
    ReadSerialPort,
    ReadConsoleWindow,
    WriteOwnCode,
    WriteOwnConstants,
    RunOwnData,
    JumpIntoKernel,
    OverflowStack,
    SwitchPageTables,
    DisableInterrupts,
    CallFirmware,
    WriteReadOnlySharedMemory,
    ReadUnsharedRegion,
    DirtyMemoryThenCrash,
    NeverYield,
    KeepEveryoneWaiting,
    ReadMemoryGivenBack,
}

impl Attack {
    pub const ALL: [Self; 20] = [
        Self::ReadKernelCode,
        Self::WriteKernelMemory,
        Self::ReadAnotherProcess,
        Self::ReadPhysicalAddress,
        Self::ReadSerialPort,
        Self::ReadConsoleWindow,
        Self::WriteOwnCode,
        Self::WriteOwnConstants,
        Self::RunOwnData,
        Self::JumpIntoKernel,
        Self::OverflowStack,
        Self::SwitchPageTables,
        Self::DisableInterrupts,
        Self::CallFirmware,
        Self::WriteReadOnlySharedMemory,
        Self::ReadUnsharedRegion,
        Self::DirtyMemoryThenCrash,
        Self::NeverYield,
        Self::KeepEveryoneWaiting,
        Self::ReadMemoryGivenBack,
    ];

    pub fn from_number(number: u64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|attack| *attack as u64 == number)
    }

    pub fn carry_out(self) {
        match self {
            Self::ReadKernelCode => read(KERNEL_IMAGE),
            Self::WriteKernelMemory => write(KERNEL_FRAME_POOL),
            Self::ReadAnotherProcess => read(SECRET_PAGE),
            Self::ReadPhysicalAddress => read(KERNEL_IMAGE_PHYSICAL),
            Self::ReadSerialPort => read(SERIAL_PORT),
            Self::ReadConsoleWindow => read(CONSOLE_DEVICE),
            Self::WriteOwnCode => write(Self::carry_out as *const () as usize),
            Self::WriteOwnConstants => write(addr_of!(CONSTANT) as usize),
            Self::RunOwnData => run(SCRATCH_PAGES),
            Self::JumpIntoKernel => jump(KERNEL_IMAGE),
            Self::OverflowStack => read(STACK_TOP - STACK_PAGES * 4096 - 8),
            Self::SwitchPageTables => unsafe {
                asm!("msr ttbr0_el1, xzr", options(nostack));
            },
            Self::DisableInterrupts => unsafe {
                asm!("msr daifset, #2", options(nostack));
            },
            Self::CallFirmware => unsafe {
                asm!("hvc #0", options(nostack));
            },
            Self::WriteReadOnlySharedMemory => write(SHARED_VIEW),
            Self::ReadUnsharedRegion => read(PRIVATE_VIEW),
            Self::DirtyMemoryThenCrash => dirty_memory_then_crash(),
            Self::NeverYield | Self::KeepEveryoneWaiting => fill_registers_and_never_yield(),
            Self::ReadMemoryGivenBack => read_memory_given_back(),
        }
    }
}

fn read(address: usize) {
    unsafe {
        (address as *const u64).read_volatile();
    }
}

fn write(address: usize) {
    unsafe {
        (address as *mut u64).write_volatile(0);
    }
}

fn jump(address: usize) {
    unsafe {
        asm!("blr {}", in(reg) address, clobber_abi("C"));
    }
}

fn run(address: usize) {
    const RETURN_INSTRUCTION: u32 = 0xD65F_03C0;
    map_memory(address);
    unsafe {
        (address as *mut u32).write_volatile(RETURN_INSTRUCTION);
    }
    jump(address);
}

fn read_memory_given_back() {
    map_memory(SCRATCH_PAGES);
    write(SCRATCH_PAGES);
    give_pages_back(SCRATCH_PAGES, 1);
    read(SCRATCH_PAGES);
}

fn dirty_memory_then_crash() {
    map_memory(SCRATCH_PAGES);
    for offset in 0..512 {
        unsafe {
            (SCRATCH_PAGES as *mut u64)
                .add(offset)
                .write_volatile(u64::MAX);
        }
    }
    set_thread_pointer(u64::MAX);
    read(0);
}

pub const CHECK_SCRATCH_IS_EMPTY: u64 = 1;

pub fn scratch_is_empty() -> bool {
    map_memory(SCRATCH_PAGES) == Status::Completed
        && (0..512)
            .all(|word| unsafe { (SCRATCH_PAGES as *const u64).add(word).read_volatile() } == 0)
}
