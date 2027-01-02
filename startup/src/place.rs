use core::ops::Range;

#[must_use]
pub fn place_for(
    size: u64,
    alignment: u64,
    memory: impl Iterator<Item = Range<u64>>,
    taken: &(impl Iterator<Item = Range<u64>> + Clone),
) -> Option<u64> {
    memory.into_iter().find_map(|free| {
        let mut start = free.start.checked_next_multiple_of(alignment)?;
        loop {
            let end = start.checked_add(size).filter(|end| *end <= free.end)?;
            let in_the_way = taken
                .clone()
                .find(|taken| taken.start < end && start < taken.end && !taken.is_empty());
            match in_the_way {
                None => return Some(start),
                Some(taken) => start = taken.end.checked_next_multiple_of(alignment)?,
            }
        }
    })
}
