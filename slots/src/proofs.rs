use crate::Slot;
use crate::counter::OneWayBits;
use crate::marks::{Marks, count_try, mark_as_working};
use crate::order::{Copy, order_to_try};

struct Words([u32; 2]);

impl OneWayBits for Words {
    fn read(&self, word: usize) -> u32 {
        self.0[word]
    }

    fn clear(&mut self, word: usize, kept: u32) {
        self.0[word] &= kept;
    }
}

fn any_copy() -> Option<Copy> {
    kani::any::<bool>().then(|| Copy {
        version: kani::any(),
        marks: Marks::read(&Words(kani::any())),
    })
}

#[kani::proof]
fn both_copies_get_a_turn_and_the_better_one_goes_first() {
    let copies = [any_copy(), any_copy()];
    let [first, second] = order_to_try(copies);
    assert!(second == first.other());
    let [better, other] = [first, second].map(|slot| copies[slot.number()]);
    let Some(other) = other else { return };
    let better = better.expect("an empty place never goes before a copy");
    assert!(better.marks.may_work() || !other.marks.may_work());
    if better.marks.may_work() == other.marks.may_work() {
        assert!(better.version >= other.version);
        if better.version == other.version {
            assert!(better.marks.works || !other.marks.works);
        }
    }
    kani::cover!(first == Slot::Second && better.version < other.version);
}

#[kani::proof]
fn a_try_uses_one_mark_and_never_says_that_a_copy_works() {
    let mut words = Words(kani::any());
    let before = Marks::read(&words);
    count_try(&mut words);
    let after = Marks::read(&words);
    assert!(after.works == before.works);
    assert!(after.tries == before.tries + u32::from(before.tries < u32::BITS));
    assert!(mark_as_working(&mut words));
    assert!(Marks::read(&words).tries == after.tries);
    kani::cover!(before.tries == u32::BITS);
    kani::cover!(!before.works);
}
