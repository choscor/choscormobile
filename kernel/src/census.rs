use crate::kernel::{Memory, Rights};
use crate::lock::MOST_CORES;
use crate::log::Log;
use crate::manifest::{MANIFEST, PROCESSES};
use crate::processor;
use choscormobile_kcore::capability::{Capability, ProcessId};
use core::fmt::Write as _;

#[derive(Clone, Copy)]
struct Work {
    ticks_on_slow: u64,
    ticks_on_fast: u64,
    latest_core: usize,
    moves: u64,
}

pub struct Census {
    work: [Work; PROCESSES],
    ticks_asleep: [u64; MOST_CORES],
    asleep_since: [Option<u64>; MOST_CORES],
}

impl Census {
    pub const NOTHING_COUNTED: Self = Self {
        work: [Work {
            ticks_on_slow: 0,
            ticks_on_fast: 0,
            latest_core: 0,
            moves: 0,
        }; PROCESSES],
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

    pub fn charge(&mut self, process: ProcessId, ran_for: u64, core: usize, is_slow: bool) {
        let work = &mut self.work[process.index()];
        if is_slow {
            work.ticks_on_slow += ran_for;
        } else {
            work.ticks_on_fast += ran_for;
        }
        work.moves += u64::from(work.latest_core != core);
        work.latest_core = core;
    }

    fn ticks_busy(&self, core: usize) -> u64 {
        let now = processor::clock_ticks();
        let asleep = self.asleep_since[core].map_or(0, |since| now - since);
        now - self.ticks_asleep[core] - asleep
    }

    pub fn write(&self, system: &Rights, memory: &Memory, cores: usize, log: &mut Log) {
        let busy = (0..cores).map(|core| self.ticks_busy(core)).sum();
        let busy = processor::ticks_to_ns(busy);
        let _ = write!(log, "  [census] busy_us={}", busy / 1000);
        for (index, process) in system.processes.iter().enumerate() {
            let pages = memory.frames().held_by(ProcessId::from_index(index));
            let rights = process.capabilities.iter();
            let rights = rights.filter(|right| **right != Capability::Empty).count();
            let name = MANIFEST[index].name;
            let _ = write!(
                log,
                " {name}-{index}.pages={pages} {name}-{index}.rights={rights}"
            );
            let work = &self.work[index];
            let [slow, fast] = [work.ticks_on_slow, work.ticks_on_fast]
                .map(|ticks| processor::ticks_to_ns(ticks) / 1000);
            let moves = work.moves;
            let _ = write!(
                log,
                " {name}-{index}.slow_us={slow} {name}-{index}.fast_us={fast} {name}-{index}.moves={moves}"
            );
        }
        let _ = writeln!(log);
    }
}
