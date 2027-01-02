use crate::frame::{LONGEST, SHORTEST, length_received, length_to_send};
use crate::layout::{BUFFERS, HEADER_BYTES, QUEUE_ENTRIES};
use crate::ring::{Returned, Ring};

#[kani::proof]
fn a_buffer_is_never_offered_to_the_card_twice() {
    let before: Ring = kani::any();
    let buffer: u16 = kani::any();
    let mut after = before;
    match after.offer(buffer) {
        Some(offer) => {
            assert!(buffer < BUFFERS && !before.is_with_card(buffer));
            assert!(after.is_with_card(buffer));
            assert!(after.count_with_card() == before.count_with_card() + 1);
            assert!(offer.place < QUEUE_ENTRIES && offer.first_descriptor < QUEUE_ENTRIES);
        }
        None => assert!(after == before && (buffer >= BUFFERS || before.is_with_card(buffer))),
    }
    kani::cover!(after != before);
    kani::cover!(buffer < BUFFERS && after == before);
}

#[kani::proof]
fn a_free_buffer_is_never_with_the_card() {
    let ring: Ring = kani::any();
    let free = ring.free();
    match free {
        Some(buffer) => assert!(buffer < BUFFERS && !ring.is_with_card(buffer)),
        None => assert!(ring.count_with_card() == u32::from(BUFFERS)),
    }
    kani::cover!(free.is_some());
    kani::cover!(free.is_none());
}

#[kani::proof]
fn a_lying_card_never_returns_a_buffer_it_does_not_have() {
    let before: Ring = kani::any();
    let other: u16 = kani::any();
    let mut after = before;
    let result = after.take_back(kani::any(), |place| {
        assert!(place < QUEUE_ENTRIES);
        kani::any::<Returned>()
    });
    if let Ok(Some(finished)) = result {
        assert!(finished.buffer < BUFFERS && before.is_with_card(finished.buffer));
        assert!(!after.is_with_card(finished.buffer));
        assert!(after.count_with_card() + 1 == before.count_with_card());
        assert!(
            other == finished.buffer || after.is_with_card(other) == before.is_with_card(other)
        );
    } else {
        assert!(after == before);
    }
    kani::cover!(matches!(result, Ok(Some(_))));
    kani::cover!(matches!(result, Ok(None)));
    kani::cover!(result.is_err());
}

#[kani::proof]
fn a_frame_always_fits_its_buffer() {
    let written: u32 = kani::any();
    let received = length_received(written);
    if let Some(length) = received {
        assert!((SHORTEST..=LONGEST).contains(&length));
        assert!(usize::from(length) + HEADER_BYTES == written as usize);
    }
    let asked: u64 = kani::any();
    let sent = length_to_send(asked);
    assert!(sent.is_none_or(|length| length <= LONGEST && u64::from(length) == asked));
    kani::cover!(received == Some(LONGEST));
    kani::cover!(received.is_none());
    kani::cover!(sent == Some(SHORTEST));
    kani::cover!(sent.is_none());
}
