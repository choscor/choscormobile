pub const PAGE_BYTES: usize = 4096;
pub const PAGE_SIZE: u64 = PAGE_BYTES as u64;
pub const ENTRIES_PER_TABLE: usize = 512;
pub const BLOCK_SIZE: u64 = PAGE_SIZE * ENTRIES_PER_TABLE as u64;
pub const ADDRESS_BITS: u32 = 39;
pub const USER_START: u64 = 0x1_0000;
pub const USER_END: u64 = 1 << (ADDRESS_BITS - 1);
pub const KERNEL_START: u64 = !((1 << ADDRESS_BITS) - 1);
pub const MEMORY_ATTRIBUTES: u64 = 0xFF_04;

const LEVELS: u32 = 3;
const BLOCK_LEVEL: u32 = LEVELS - 1;
const PHYSICAL_ADDRESS_MASK: u64 = 0x0000_FFFF_FFFF_F000;
const KIND: u64 = 0b11;
const VALID_TABLE_OR_PAGE: u64 = 0b11;
const VALID_BLOCK: u64 = 0b01;
const ATTRIBUTE_DEVICE: u64 = 0 << 2;
const ATTRIBUTE_NORMAL: u64 = 1 << 2;
const USER_ACCESSIBLE: u64 = 1 << 6;
const WRITE_PROTECTED: u64 = 1 << 7;
const INNER_SHAREABLE: u64 = 0b11 << 8;
const ACCESSED: u64 = 1 << 10;
const NOT_GLOBAL: u64 = 1 << 11;
const KERNEL_MAY_NOT_EXECUTE: u64 = 1 << 53;
const USER_MAY_NOT_EXECUTE: u64 = 1 << 54;
const NEVER_EXECUTE: u64 = KERNEL_MAY_NOT_EXECUTE | USER_MAY_NOT_EXECUTE;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PhysicalPage(u64);

impl PhysicalPage {
    pub const fn new(address: u64) -> Option<Self> {
        if address & !PHYSICAL_ADDRESS_MASK == 0 {
            Some(Self(address))
        } else {
            None
        }
    }

    pub const fn address(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UserPage(u64);

impl UserPage {
    pub const fn new(address: u64) -> Option<Self> {
        if address.is_multiple_of(PAGE_SIZE) && address >= USER_START && address < USER_END {
            Some(Self(address))
        } else {
            None
        }
    }

    pub const fn address(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KernelPage(u64);

impl KernelPage {
    pub const fn new(address: u64) -> Option<Self> {
        if address.is_multiple_of(PAGE_SIZE) && address >= KERNEL_START {
            Some(Self(address))
        } else {
            None
        }
    }

    pub const fn address(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KernelBlock {
    address: u64,
    target: u64,
}

impl KernelBlock {
    pub const fn new(address: u64, target: PhysicalPage) -> Option<Self> {
        if address.is_multiple_of(BLOCK_SIZE)
            && address >= KERNEL_START
            && target.0.is_multiple_of(BLOCK_SIZE)
        {
            Some(Self {
                address,
                target: target.0,
            })
        } else {
            None
        }
    }

    pub const fn address(self) -> u64 {
        self.address
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UserAccess {
    Execute,
    ReadOnly,
    ReadWrite,
    Device,
}

impl UserAccess {
    pub const ALL: [Self; 4] = [Self::Execute, Self::ReadOnly, Self::ReadWrite, Self::Device];

    pub const fn descriptor(self, target: PhysicalPage) -> Descriptor {
        Descriptor(target.0 | self.bits() | VALID_TABLE_OR_PAGE)
    }

    const fn bits(self) -> u64 {
        let shared = USER_ACCESSIBLE | ACCESSED | NOT_GLOBAL | KERNEL_MAY_NOT_EXECUTE;
        shared
            | match self {
                Self::Execute => ATTRIBUTE_NORMAL | INNER_SHAREABLE | WRITE_PROTECTED,
                Self::ReadOnly => {
                    ATTRIBUTE_NORMAL | INNER_SHAREABLE | WRITE_PROTECTED | USER_MAY_NOT_EXECUTE
                }
                Self::ReadWrite => ATTRIBUTE_NORMAL | INNER_SHAREABLE | USER_MAY_NOT_EXECUTE,
                Self::Device => ATTRIBUTE_DEVICE | USER_MAY_NOT_EXECUTE,
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KernelAccess {
    Execute,
    ReadOnly,
    ReadWrite,
    Device,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Visibility {
    InEveryTable,
    OnlyInKernelTables,
}

impl Visibility {
    const fn bits(self) -> u64 {
        match self {
            Self::InEveryTable => 0,
            Self::OnlyInKernelTables => NOT_GLOBAL,
        }
    }
}

impl KernelAccess {
    pub const ALL: [Self; 4] = [Self::Execute, Self::ReadOnly, Self::ReadWrite, Self::Device];

    pub const fn descriptor(self, target: PhysicalPage, visibility: Visibility) -> Descriptor {
        Descriptor(target.0 | self.bits() | visibility.bits() | VALID_TABLE_OR_PAGE)
    }

    const fn bits(self) -> u64 {
        ACCESSED
            | match self {
                Self::Execute => {
                    ATTRIBUTE_NORMAL | INNER_SHAREABLE | WRITE_PROTECTED | USER_MAY_NOT_EXECUTE
                }
                Self::ReadOnly => {
                    ATTRIBUTE_NORMAL | INNER_SHAREABLE | WRITE_PROTECTED | NEVER_EXECUTE
                }
                Self::ReadWrite => ATTRIBUTE_NORMAL | INNER_SHAREABLE | NEVER_EXECUTE,
                Self::Device => ATTRIBUTE_DEVICE | NEVER_EXECUTE,
            }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Descriptor(pub u64);

impl Descriptor {
    pub const fn is_valid(self) -> bool {
        self.0 & 1 == 1
    }

    pub const fn target(self) -> PhysicalPage {
        PhysicalPage(self.0 & PHYSICAL_ADDRESS_MASK)
    }

    pub const fn user_may_access(self) -> bool {
        self.is_valid() && self.0 & USER_ACCESSIBLE != 0
    }

    pub const fn anyone_may_write(self) -> bool {
        self.is_valid() && self.0 & WRITE_PROTECTED == 0
    }

    pub const fn user_may_execute(self) -> bool {
        self.user_may_access() && self.0 & USER_MAY_NOT_EXECUTE == 0
    }

    pub const fn is_kept_for_every_table(self) -> bool {
        self.is_valid() && self.0 & NOT_GLOBAL == 0
    }

    pub const fn kernel_may_execute(self) -> bool {
        self.is_valid() && self.0 & KERNEL_MAY_NOT_EXECUTE == 0
    }

    const fn is_block(self) -> bool {
        self.0 & KIND == VALID_BLOCK
    }

    const fn page_in_block(self, address: u64) -> Self {
        Self(self.0 | KIND | (address % BLOCK_SIZE) & PHYSICAL_ADDRESS_MASK)
    }

    const fn to_table(table: PhysicalPage) -> Self {
        Self(table.0 | VALID_TABLE_OR_PAGE)
    }
}

pub trait TableMemory {
    fn read(&self, table: PhysicalPage, index: usize) -> Descriptor;
    fn write(&mut self, table: PhysicalPage, index: usize, descriptor: Descriptor);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapError<AllocationError> {
    AlreadyMapped,
    NoTable(AllocationError),
}

pub fn map_user<Memory: TableMemory, AllocationError>(
    memory: &mut Memory,
    root: PhysicalPage,
    page: UserPage,
    target: PhysicalPage,
    access: UserAccess,
    zeroed_table: impl FnMut(&mut Memory) -> Result<PhysicalPage, AllocationError>,
) -> Result<(), MapError<AllocationError>> {
    map(
        memory,
        root,
        page.0,
        LEVELS,
        access.descriptor(target),
        zeroed_table,
    )
}

pub fn map_kernel_block<Memory: TableMemory, AllocationError>(
    memory: &mut Memory,
    root: PhysicalPage,
    block: KernelBlock,
    (access, visibility): (KernelAccess, Visibility),
    zeroed_table: impl FnMut(&mut Memory) -> Result<PhysicalPage, AllocationError>,
) -> Result<(), MapError<AllocationError>> {
    map(
        memory,
        root,
        block.address,
        BLOCK_LEVEL,
        Descriptor(block.target | access.bits() | visibility.bits() | VALID_BLOCK),
        zeroed_table,
    )
}

pub fn map_kernel<Memory: TableMemory, AllocationError>(
    memory: &mut Memory,
    root: PhysicalPage,
    page: KernelPage,
    target: PhysicalPage,
    (access, visibility): (KernelAccess, Visibility),
    zeroed_table: impl FnMut(&mut Memory) -> Result<PhysicalPage, AllocationError>,
) -> Result<(), MapError<AllocationError>> {
    map(
        memory,
        root,
        page.0,
        LEVELS,
        access.descriptor(target, visibility),
        zeroed_table,
    )
}

pub fn lookup(memory: &impl TableMemory, root: PhysicalPage, address: u64) -> Option<Descriptor> {
    let mut table = root;
    for level in 1..LEVELS {
        let descriptor = memory.read(table, index_at(level, address));
        if !descriptor.is_valid() {
            return None;
        }
        if level == BLOCK_LEVEL && descriptor.is_block() {
            return Some(descriptor.page_in_block(address));
        }
        table = descriptor.target();
    }
    let descriptor = memory.read(table, index_at(LEVELS, address));
    descriptor.is_valid().then_some(descriptor)
}

pub fn unmap_user(
    memory: &mut impl TableMemory,
    root: PhysicalPage,
    page: UserPage,
) -> Option<Descriptor> {
    let mut table = root;
    for level in 1..LEVELS {
        let descriptor = memory.read(table, index_at(level, page.0));
        if !descriptor.is_valid() || descriptor.is_block() {
            return None;
        }
        table = descriptor.target();
    }
    let index = index_at(LEVELS, page.0);
    let removed = memory.read(table, index);
    if !removed.is_valid() {
        return None;
    }
    memory.write(table, index, Descriptor::default());
    Some(removed)
}

fn map<Memory: TableMemory, AllocationError>(
    memory: &mut Memory,
    root: PhysicalPage,
    address: u64,
    last_level: u32,
    last: Descriptor,
    mut zeroed_table: impl FnMut(&mut Memory) -> Result<PhysicalPage, AllocationError>,
) -> Result<(), MapError<AllocationError>> {
    let mut table = root;
    for level in 1..last_level {
        let index = index_at(level, address);
        let existing = memory.read(table, index);
        if existing.is_block() {
            return Err(MapError::AlreadyMapped);
        }
        table = if existing.is_valid() {
            existing.target()
        } else {
            let created = zeroed_table(memory).map_err(MapError::NoTable)?;
            memory.write(table, index, Descriptor::to_table(created));
            created
        };
    }
    let index = index_at(last_level, address);
    if memory.read(table, index).is_valid() {
        return Err(MapError::AlreadyMapped);
    }
    memory.write(table, index, last);
    Ok(())
}

#[expect(clippy::cast_possible_truncation)]
pub const fn index_at(level: u32, address: u64) -> usize {
    let shift = 12 + 9 * (LEVELS - level);
    ((address >> shift) % ENTRIES_PER_TABLE as u64) as usize
}
