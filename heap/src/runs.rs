#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Run {
    start: usize,
    end: usize,
}

const NOTHING: Run = Run { start: 0, end: 0 };

pub struct Runs<const MOST: usize> {
    runs: [Run; MOST],
    count: usize,
}

impl<const MOST: usize> Default for Runs<MOST> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const MOST: usize> Runs<MOST> {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            runs: [NOTHING; MOST],
            count: 0,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.runs[..self.count]
            .iter()
            .map(|run| (run.start, run.end))
    }

    #[must_use]
    pub fn free_before(&self, end: usize) -> usize {
        let runs = &self.runs[..self.count];
        let place = runs.partition_point(|run| run.end < end);
        runs.get(place)
            .filter(|run| run.end == end)
            .map_or(0, |run| run.end - run.start)
    }

    #[must_use]
    pub fn free_after(&self, start: usize) -> usize {
        let runs = &self.runs[..self.count];
        let place = runs.partition_point(|run| run.start < start);
        runs.get(place)
            .filter(|run| run.start == start)
            .map_or(0, |run| run.end - run.start)
    }

    pub fn cut(&mut self, start: usize, end: usize) {
        let after = self.runs[..self.count].partition_point(|run| run.start <= start);
        let Some(place) = after.checked_sub(1) else {
            return;
        };
        let run = self.runs[place];
        assert!(run.start <= start && start < end && end <= run.end);
        self.remove(place);
        for (start, end) in [(run.start, start), (end, run.end)] {
            if start < end {
                self.give(start, end - start);
            }
        }
    }

    pub fn take(&mut self, size: usize) -> Option<usize> {
        let runs = &mut self.runs[..self.count];
        let place = runs.iter().position(|run| run.end - run.start >= size)?;
        let start = runs[place].start;
        runs[place].start += size;
        if runs[place].start == runs[place].end {
            self.remove(place);
        }
        Some(start)
    }

    pub fn give(&mut self, start: usize, size: usize) {
        self.join(start, size, false);
    }

    pub fn give_even_if_full(&mut self, start: usize, size: usize) {
        self.join(start, size, true);
    }

    fn join(&mut self, start: usize, size: usize, is_always_kept: bool) {
        let end = start + size;
        let place = self.runs[..self.count].partition_point(|run| run.start < start);
        let joins_before = place > 0 && self.runs[place - 1].end == start;
        let joins_after = place < self.count && self.runs[place].start == end;
        match (joins_before, joins_after) {
            (true, true) => {
                self.runs[place - 1].end = self.runs[place].end;
                self.remove(place);
            }
            (true, false) => self.runs[place - 1].end = end,
            (false, true) => self.runs[place].start = start,
            (false, false) => self.insert(place, Run { start, end }, is_always_kept),
        }
    }

    fn insert(&mut self, place: usize, run: Run, is_always_kept: bool) {
        let mut place = place;
        if self.count == MOST {
            let size = |run: &Run| run.end - run.start;
            let kept = self.runs.iter().enumerate();
            let Some((smallest, _)) = kept
                .min_by_key(|(_, kept)| size(kept))
                .filter(|(_, kept)| is_always_kept || size(kept) < size(&run))
            else {
                return;
            };
            self.remove(smallest);
            place -= usize::from(smallest < place);
        }
        self.runs.copy_within(place..self.count, place + 1);
        self.runs[place] = run;
        self.count += 1;
    }

    fn remove(&mut self, place: usize) {
        self.runs.copy_within(place + 1..self.count, place);
        self.count -= 1;
    }
}
