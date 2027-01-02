use crate::board::{DEVICE_TREE, MOST_DEVICE_TREE_BYTES};
use crate::lock::MOST_CORES;
use crate::memory::kernel_address;
use crate::processor;
use choscormobile_kcore::device_tree::{
    HEADER_BYTES, core_addresses, find_property, has_part, total_size,
};
use core::slice;

pub struct Description {
    pub has_newer_interrupts: bool,
    pub firmware_is_above_hypervisor: bool,
    pub other_cores: [Option<u64>; MOST_CORES - 1],
}

pub fn description() -> Option<&'static mut [u8]> {
    let start = kernel_address(DEVICE_TREE);
    let header = unsafe { slice::from_raw_parts(start, HEADER_BYTES) };
    let length = total_size(header).filter(|length| *length <= MOST_DEVICE_TREE_BYTES)?;
    Some(unsafe { slice::from_raw_parts_mut(start, length) })
}

impl Description {
    pub fn read(starting_level: u64) -> Self {
        let tree = description().map_or(&[][..], |tree| tree);
        let own = processor::core_address();
        let mut others = core_addresses(tree).filter(|address| *address != own);
        let method = find_property(tree, b"psci", b"method").map(|place| &tree[place]);
        Self {
            has_newer_interrupts: has_part(tree, b"arm,gic-v3"),
            firmware_is_above_hypervisor: method
                .map_or(starting_level == 2, |method| method == b"smc\0"),
            other_cores: [(); MOST_CORES - 1].map(|()| others.next()),
        }
    }
}
