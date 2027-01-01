use crate::capability::ProcessId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WaitQueue<const CAPACITY: usize> {
    waiting: [Option<ProcessId>; CAPACITY],
}

impl<const CAPACITY: usize> WaitQueue<CAPACITY> {
    pub const EMPTY: Self = Self {
        waiting: [None; CAPACITY],
    };

    pub fn is_empty(&self) -> bool {
        self.waiting.first().is_none_or(Option::is_none)
    }

    pub fn iter(&self) -> impl Iterator<Item = ProcessId> + '_ {
        self.waiting.iter().filter_map(|entry| *entry)
    }

    pub fn count_of(&self, process: ProcessId) -> usize {
        self.iter().filter(|waiting| *waiting == process).count()
    }

    pub fn has_no_gaps(&self) -> bool {
        self.waiting
            .windows(2)
            .all(|pair| pair[0].is_some() || pair[1].is_none())
    }

    #[must_use]
    pub fn push_last(&mut self, process: ProcessId) -> bool {
        for entry in &mut self.waiting {
            if entry.is_none() {
                *entry = Some(process);
                return true;
            }
        }
        false
    }

    pub fn pop_first(&mut self) -> Option<ProcessId> {
        let first = *self.waiting.first()?;
        if let Some(process) = first {
            self.remove(process);
        }
        first
    }

    pub fn remove(&mut self, process: ProcessId) {
        let mut kept = 0;
        for index in 0..CAPACITY {
            let entry = self.waiting[index];
            self.waiting[index] = None;
            if entry.is_some() && entry != Some(process) {
                self.waiting[kept] = entry;
                kept += 1;
            }
        }
    }
}
