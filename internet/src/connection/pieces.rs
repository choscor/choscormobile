pub const MOST_PIECES: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
struct Piece {
    start: u32,
    end: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Pieces([Piece; MOST_PIECES]);

impl Piece {
    const fn is_empty(self) -> bool {
        self.start >= self.end
    }

    const fn touches(self, other: Self) -> bool {
        self.start <= other.end && other.start <= self.end
    }
}

impl Pieces {
    pub fn add(&mut self, start: u32, end: u32) -> bool {
        let mut added = Piece { start, end };
        if added.is_empty() {
            return false;
        }
        let mut pieces = self.0;
        for _ in 0..MOST_PIECES {
            for piece in &mut pieces {
                if !piece.is_empty() && piece.touches(added) {
                    added.start = added.start.min(piece.start);
                    added.end = added.end.max(piece.end);
                    *piece = Piece::default();
                }
            }
        }
        let place = pieces.iter().position(|piece| piece.is_empty());
        let furthest = || {
            let last = pieces
                .iter()
                .enumerate()
                .max_by_key(|(_, piece)| piece.start);
            last.map(|(place, _)| place).filter(|_| start == 0)
        };
        let Some(place) = place.or_else(furthest) else {
            return false;
        };
        pieces[place] = added;
        self.0 = pieces;
        true
    }

    pub fn take_first(&mut self) -> u32 {
        let first = self
            .0
            .iter()
            .find(|piece| !piece.is_empty() && piece.start == 0);
        let Some(taken) = first.map(|piece| piece.end) else {
            return 0;
        };
        self.0 = self.0.map(|piece| Piece {
            start: piece.start.saturating_sub(taken),
            end: piece.end.saturating_sub(taken),
        });
        taken
    }

    pub fn has_gap(&self) -> bool {
        self.0.iter().any(|piece| !piece.is_empty())
    }

    #[cfg(any(test, kani))]
    pub fn holds(&self, place: u32) -> bool {
        self.0
            .iter()
            .any(|piece| piece.start <= place && place < piece.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    const LENGTH: u32 = 9;

    #[test]
    fn pieces_in_every_order_hold_exactly_what_was_added() {
        let every_piece: Vec<(u32, u32)> = (0..LENGTH)
            .flat_map(|start| (start + 1..=LENGTH).map(move |end| (start, end)))
            .collect();
        for first in &every_piece {
            for second in &every_piece {
                for third in &every_piece {
                    let mut pieces = Pieces::default();
                    let added = [first, second, third];
                    for (start, end) in added {
                        assert!(pieces.add(*start, *end));
                    }
                    let was_added = |place| {
                        added
                            .iter()
                            .any(|(start, end)| (*start..*end).contains(&place))
                    };
                    for place in 0..=LENGTH {
                        assert_eq!(pieces.holds(place), was_added(place));
                    }
                    let whole = (0..=LENGTH).find(|place| !was_added(*place)).unwrap();
                    assert_eq!(pieces.take_first(), whole);
                    assert_eq!(pieces.take_first(), 0);
                    for place in whole..=LENGTH {
                        assert_eq!(pieces.holds(place - whole), was_added(place));
                    }
                }
            }
        }
    }

    #[test]
    fn the_piece_that_is_waited_for_always_finds_room() {
        let mut pieces = Pieces::default();
        for number in 1..=4 {
            assert!(pieces.add(number * 10, number * 10 + 1));
        }
        assert!(!pieces.add(50, 51));
        assert!(pieces.add(0, 5));
        assert!(!pieces.holds(40) && pieces.holds(30));
        assert_eq!(pieces.take_first(), 5);
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;
    use crate::proofs::is_reached;

    impl Pieces {
        fn are_apart_within(&self, limit: u32) -> bool {
            let mut first = 0;
            while first < MOST_PIECES {
                let one = self.0[first];
                if !one.is_empty() && one.end > limit {
                    return false;
                }
                let mut second = first + 1;
                while second < MOST_PIECES {
                    let other = self.0[second];
                    if !one.is_empty() && !other.is_empty() && one.touches(other) {
                        return false;
                    }
                    second += 1;
                }
                first += 1;
            }
            true
        }
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn pieces_hold_only_what_was_added() {
        let before: Pieces = kani::any();
        let (start, end, limit): (u32, u32, u32) = kani::any();
        let place: u32 = kani::any();
        kani::assume(before.are_apart_within(limit) && end <= limit);
        let mut after = before;
        let is_added = after.add(start, end);
        let had_gap = before.has_gap() & (start < end);
        let is_new = start <= place && place < end;
        assert!(after.are_apart_within(limit));
        assert!(!after.holds(place) || before.holds(place) || (is_added && is_new));
        assert!(!is_added || !is_new || after.holds(place));
        assert!(start != 0 || end == 0 || is_added);
        kani::cover!(is_reached(
            &(is_added, had_gap),
            |(is_added, had_gap)| *is_added && *had_gap
        ));
        kani::cover!(is_reached(
            &(is_added, had_gap),
            |(is_added, had_gap)| !is_added && *had_gap
        ));
    }

    #[kani::proof]
    #[kani::unwind(5)]
    fn only_a_whole_beginning_is_taken() {
        let before: Pieces = kani::any();
        let limit: u32 = kani::any();
        let place: u32 = kani::any();
        kani::assume(before.are_apart_within(limit));
        let mut after = before;
        let taken = after.take_first();
        assert!(taken <= limit);
        assert!(place >= taken || before.holds(place));
        if let Some(moved) = place.checked_sub(taken) {
            assert!(after.holds(moved) == before.holds(place));
        }
        kani::cover!(is_reached(&(taken, after), |(taken, after)| *taken > 0
            && after.has_gap()));
        kani::cover!(is_reached(&(taken, after), |(taken, after)| *taken == 0
            && after.has_gap()));
    }
}
