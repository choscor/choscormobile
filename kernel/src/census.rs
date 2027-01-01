use crate::board::Serial;
use crate::kernel::{Frames, Rights};
use crate::manifest::MANIFEST;
use crate::processor;
use choscormobile_kcore::capability::{Capability, ProcessId};
use core::fmt::Write as _;

pub struct Census {
    ticks_asleep: u64,
}

impl Census {
    pub const NOTHING_COUNTED: Self = Self { ticks_asleep: 0 };

    pub fn sleep(&mut self, sleep: impl FnOnce()) {
        let before = processor::clock_ticks();
        sleep();
        self.ticks_asleep += processor::clock_ticks() - before;
    }

    pub fn write(&self, system: &Rights, frames: &Frames) {
        let busy = processor::ticks_to_ns(processor::clock_ticks() - self.ticks_asleep);
        let _ = write!(Serial, "  [census] busy_us={}", busy / 1000);
        for (index, process) in system.processes.iter().enumerate() {
            let pages = frames.held_by(ProcessId::from_index(index));
            let rights = process.capabilities.iter();
            let rights = rights.filter(|right| **right != Capability::Empty).count();
            let name = MANIFEST[index].name;
            let _ = write!(
                Serial,
                " {name}-{index}.pages={pages} {name}-{index}.rights={rights}"
            );
        }
        let _ = writeln!(Serial);
    }
}
