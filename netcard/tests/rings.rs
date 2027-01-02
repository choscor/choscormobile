use choscormobile_netcard::frame::{LONGEST, SHORTEST, length_received, length_to_send};
use choscormobile_netcard::layout::{BUFFERS, QUEUE_ENTRIES};
use choscormobile_netcard::ring::{CardLied, Finished, Returned, Ring};

const ROUNDS: u16 = u16::MAX;

fn returns(buffer: u16) -> Returned {
    Returned {
        first_descriptor: u32::from(buffer * 2),
        written: 60,
    }
}

#[test]
fn buffers_go_round_until_the_counters_start_again() {
    let mut ring = Ring::default();
    let mut ever_returned = 0_u16;
    for round in 0..u32::from(ROUNDS) + 100 {
        let buffer = u16::try_from(round % u32::from(BUFFERS)).unwrap();
        let offer = ring.offer(buffer).unwrap();
        assert_eq!(u32::from(offer.place), round % u32::from(QUEUE_ENTRIES));
        assert_eq!(ring.offer(buffer), None);
        ever_returned = ever_returned.wrapping_add(1);
        let finished = ring.take_back(ever_returned, |_| returns(buffer));
        assert_eq!(
            finished,
            Ok(Some(Finished {
                buffer,
                written: 60
            }))
        );
        assert_eq!(
            ring.take_back(ever_returned, |_| unreachable!("nothing is new")),
            Ok(None)
        );
    }
}

#[test]
fn a_buffer_is_free_until_it_is_with_the_card() {
    let mut ring = Ring::default();
    for buffer in 0..BUFFERS {
        assert_eq!(ring.free(), Some(buffer));
        ring.offer(buffer).unwrap();
    }
    assert_eq!(ring.free(), None);
    ring.take_back(1, |_| returns(5)).unwrap();
    assert_eq!(ring.free(), Some(5));
}

#[test]
fn a_card_that_lies_is_caught() {
    let mut ring = Ring::default();
    ring.offer(3).unwrap();
    let before = ring;
    assert_eq!(ring.take_back(2, |_| returns(3)), Err(CardLied));
    for first_descriptor in [0, 7, 16, 0x1_0006, u32::MAX] {
        let lie = Returned {
            first_descriptor,
            written: 60,
        };
        assert_eq!(ring.take_back(1, |_| lie), Err(CardLied));
    }
    assert_eq!(ring, before);
}

#[test]
fn only_whole_frames_pass() {
    assert_eq!(length_received(11), None);
    assert_eq!(length_received(12 + 13), None);
    assert_eq!(length_received(12 + 14), Some(SHORTEST));
    assert_eq!(length_received(12 + 1514), Some(LONGEST));
    assert_eq!(length_received(12 + 1515), None);
    assert_eq!(length_to_send(0x1_0000 + 60), None);
}
