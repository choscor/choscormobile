use choscormobile_kcore::capability::EndpointId;
use choscormobile_kcore::waits::{Turn, Waits};

const ENDPOINT: EndpointId = EndpointId(1);

#[test]
fn notices_without_end_leave_every_second_turn_to_callers() {
    let mut waits = Waits::<2, 2>::nobody();
    let turns: Vec<Turn> = (0..6)
        .map(|_| {
            waits.notify(ENDPOINT, None);
            waits.whose_turn(ENDPOINT, true)
        })
        .collect();
    let pair = [Turn::Notice, Turn::Caller];
    assert_eq!(turns, [pair, pair, pair].concat());
}

#[test]
fn a_notice_that_gave_way_is_heard_next_and_only_once() {
    let mut waits = Waits::<2, 2>::nobody();
    waits.notify(ENDPOINT, None);
    assert_eq!(waits.whose_turn(ENDPOINT, true), Turn::Notice);
    waits.notify(ENDPOINT, None);
    assert_eq!(waits.whose_turn(ENDPOINT, true), Turn::Caller);
    assert_eq!(waits.whose_turn(ENDPOINT, true), Turn::Notice);
    assert_eq!(waits.whose_turn(ENDPOINT, true), Turn::Nobody);
}

#[test]
fn without_a_caller_every_notice_is_heard_at_once() {
    let mut waits = Waits::<2, 2>::nobody();
    for _ in 0..3 {
        waits.notify(ENDPOINT, None);
        assert_eq!(waits.whose_turn(ENDPOINT, false), Turn::Notice);
    }
}
