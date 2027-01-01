use crate::workshop::{Workshop, choscormobile_workshop_return, choscormobile_workshop_take};
use core::ffi::c_void;

const PLENTY: usize = 1 << 20;

fn take(workshop: &mut Workshop, size: usize) -> *mut c_void {
    unsafe { choscormobile_workshop_take(workshop, size) }
}

fn give_back(workshop: &mut Workshop, block: *mut c_void) {
    unsafe { choscormobile_workshop_return(workshop, block) };
}

#[test]
fn stops_after_too_many_requests() {
    let mut workshop = Workshop::new(PLENTY, 3);
    for _ in 0..3 {
        let block = take(&mut workshop, 8);
        assert!(!block.is_null());
        give_back(&mut workshop, block);
    }
    assert!(workshop.is_worn_out());
    assert!(take(&mut workshop, 8).is_null());
}

#[test]
fn counts_memory_that_comes_back() {
    let mut workshop = Workshop::new(1000, 1000);
    assert!(take(&mut workshop, 1000).is_null());
    assert!(take(&mut workshop, usize::MAX).is_null());
    for _ in 0..100 {
        let block = take(&mut workshop, 900);
        assert!(!block.is_null());
        assert!(take(&mut workshop, 900).is_null());
        give_back(&mut workshop, block);
    }
}

#[test]
fn blocks_can_come_back_in_any_order() {
    for order in [[0, 1, 2], [1, 0, 2], [1, 2, 0], [2, 0, 1]] {
        let mut workshop = Workshop::new(PLENTY, 1000);
        let blocks = [8, 16, 24].map(|size| take(&mut workshop, size));
        let kept = take(&mut workshop, 32);
        for place in order {
            give_back(&mut workshop, blocks[place]);
        }
        assert!(!kept.is_null());
        assert!(!take(&mut workshop, PLENTY - 200).is_null());
    }
}
