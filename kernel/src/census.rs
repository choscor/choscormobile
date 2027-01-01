use crate::kernel::{Frames, Rights};
use crate::lock::MOST_CORES;
use crate::log::Log;
use crate::manifest::MANIFEST;
use crate::processor;
use choscormobile_kcore::capability::{Capability, ProcessId};
use core::fmt::Write as _;

pub struct Census {
    ticks_asleep: [u64; MOST_CORES],
    asleep_since: [Option<u64>; MOST_CORES],
}

impl Census {
    pub const NOTHING_COUNTED: Self = Self {
        ticks_asleep: [0; MOST_CORES],
        asleep_since: [None; MOST_CORES],
    };

    pub fn sleep(&mut self, core: usize) {
        self.asleep_since[core] = Some(processor::clock_ticks());
    }

    pub fn wake(&mut self, core: usize) {
        if let Some(since) = self.asleep_since[core].take() {
            self.ticks_asleep[core] += processor::clock_ticks() - since;
        }
    }

    fn ticks_busy(&self, core: usize) -> u64 {
        let now = processor::clock_ticks();
        let asleep = self.asleep_since[core].map_or(0, |since| now - since);
        now - self.ticks_asleep[core] - asleep
    }

    pub fn write(&self, system: &Rights, frames: &Frames, cores: usize, log: &mut Log) {
        let busy = (0..cores).map(|core| self.ticks_busy(core)).sum();
        let busy = processor::ticks_to_ns(busy);
        let _ = write!(log, "  [census] busy_us={}", busy / 1000);
        for (index, process) in system.processes.iter().enumerate() {
            let pages = frames.held_by(ProcessId::from_index(index));
            let rights = process.capabilities.iter();
            let rights = rights.filter(|right| **right != Capability::Empty).count();
            let name = MANIFEST[index].name;
            let _ = write!(
                log,
                " {name}-{index}.pages={pages} {name}-{index}.rights={rights}"
            );
        }
        let _ = writeln!(log);
    }
}
