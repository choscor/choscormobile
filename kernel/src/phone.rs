use crate::board::{DEVICE_TREE, MOST_DEVICE_TREE_BYTES};
use crate::lock::MOST_CORES;
use crate::memory::planned_memory;
use crate::processor;
use choscormobile_kcore::cores::slow_cores;
use choscormobile_kcore::device_tree::{
    HEADER_BYTES, core_addresses, core_capacity, find_property, has_part, total_size,
};
use core::slice;

pub struct Description {
    pub has_newer_interrupts: bool,
    pub firmware_is_above_hypervisor: bool,
    pub other_cores: [Option<u64>; MOST_CORES - 1],
    pub slow_cores: [bool; MOST_CORES],
}

pub fn description() -> Option<&'static mut [u8]> {
    let start = planned_memory(DEVICE_TREE);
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
        let other_cores = [(); MOST_CORES - 1].map(|()| others.next());
        let mut capacities = [None; MOST_CORES];
        capacities[0] = core_capacity(tree, own);
        for (capacity, address) in capacities[1..].iter_mut().zip(other_cores) {
            *capacity = address.and_then(|address| core_capacity(tree, address));
        }
        Self {
            has_newer_interrupts: has_part(tree, b"arm,gic-v3"),
            firmware_is_above_hypervisor: method
                .map_or(starting_level == 2, |method| method == b"smc\0"),
            other_cores,
            slow_cores: slow_cores(&capacities),
        }
    }
}
