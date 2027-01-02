use choscormobile_startup::place::place_for;
use std::iter;
use std::ops::Range;

const PAGES: u64 = 24;

fn overlap(one: &Range<u64>, other: &Range<u64>) -> bool {
    (one.start..one.end).any(|page| other.contains(&page))
}

#[test]
fn every_small_phone_gets_the_first_place_that_is_really_free() {
    let mut found = 0;
    let mut refused = 0;
    let spans = |most: u64| {
        (0..most).flat_map(move |start| (0..=most - start).map(move |size| start..start + size))
    };
    for (alignment, size) in [(1, 3), (4, 5), (4, 8)] {
        for first in spans(8) {
            for second in spans(8) {
                let memory = [1..11, 13..PAGES];
                let taken = [
                    first.start * 3..first.end * 3,
                    second.start * 3..second.end * 3,
                ];
                let is_free = |start: &u64| {
                    let place = *start..start + size;
                    start.is_multiple_of(alignment)
                        && memory
                            .iter()
                            .any(|part| part.start <= place.start && place.end <= part.end)
                        && !taken.iter().any(|taken| overlap(taken, &place))
                };
                let place = place_for(
                    size,
                    alignment,
                    memory.clone().into_iter(),
                    &taken.iter().cloned(),
                );
                assert_eq!(
                    place,
                    (0..PAGES).find(is_free),
                    "{size} {alignment} {taken:?}"
                );
                found += u64::from(place.is_some());
                refused += u64::from(place.is_none());
            }
        }
    }
    assert!(found > 1000 && refused > 100, "{found} {refused}");
}

#[test]
fn memory_at_the_end_of_all_addresses_is_no_trap() {
    let memory = iter::once(u64::MAX - 10..u64::MAX);
    let taken = iter::once(u64::MAX - 20..u64::MAX);
    assert_eq!(place_for(4, 1, memory.clone(), &taken), None);
    assert_eq!(place_for(40, 1, memory, &iter::empty()), None);
}
