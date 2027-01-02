use crate::runs::Runs;

pub struct Space<const PAGE: usize, const MOST: usize> {
    free: Runs<MOST>,
    given_back: Runs<MOST>,
    never_mapped: usize,
}

impl<const PAGE: usize, const MOST: usize> Space<PAGE, MOST> {
    #[must_use]
    pub const fn starting_at(start: usize) -> Self {
        assert!(start.is_multiple_of(PAGE));
        Self {
            free: Runs::new(),
            given_back: Runs::new(),
            never_mapped: start,
        }
    }

    pub fn take(&mut self, size: usize) -> Option<usize> {
        self.free.take(size)
    }

    pub fn give(&mut self, start: usize, size: usize) {
        self.free.give(start, size);
    }

    pub fn free(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.free.iter()
    }

    #[must_use]
    pub fn place_to_map(&self, size: usize) -> Option<(usize, usize)> {
        let missing = |start| size.saturating_sub(self.free.free_before(start));
        let hole = self.given_back.iter().find_map(|(start, end)| {
            let hole = end - start;
            let missing = missing(start);
            (missing <= hole + self.free.free_after(end))
                .then(|| (start, missing.next_multiple_of(PAGE).clamp(PAGE, hole)))
        });
        hole.or_else(|| {
            let missing = missing(self.never_mapped).max(1);
            let bytes = missing.checked_next_multiple_of(PAGE)?;
            self.never_mapped.checked_add(bytes)?;
            Some((self.never_mapped, bytes))
        })
    }

    pub fn has_mapped(&mut self, start: usize, bytes: usize) {
        if start == self.never_mapped {
            self.never_mapped += bytes;
        } else {
            self.given_back.cut(start, start + bytes);
        }
        self.free.give_even_if_full(start, bytes);
    }

    #[must_use]
    pub fn pages_to_give_back(&self, most_pages: usize) -> Option<(usize, usize)> {
        self.free.iter().find_map(|(start, end)| {
            let start = start.next_multiple_of(PAGE);
            let bytes = (end - end % PAGE).saturating_sub(start);
            (bytes > 0).then(|| (start, bytes.min(most_pages * PAGE)))
        })
    }

    pub fn has_given_back(&mut self, start: usize, bytes: usize) {
        self.free.cut(start, start + bytes);
        self.given_back.give(start, bytes);
    }
}
