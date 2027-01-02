use crate::Slot;
use crate::marks::Marks;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Copy {
    pub version: u32,
    pub marks: Marks,
}

#[must_use]
pub fn order_to_try(copies: [Option<Copy>; 2]) -> [Slot; 2] {
    let [first, second] = copies
        .map(|copy| copy.map(|Copy { version, marks }| (marks.may_work(), version, marks.works)));
    if second > first {
        [Slot::Second, Slot::First]
    } else {
        Slot::EVERY
    }
}
