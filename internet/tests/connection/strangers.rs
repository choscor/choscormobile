use crate::server::{PORTS, from_server};
use crate::{Random, START_OF_PHONE, START_OF_SERVER, open_phone, phone, segments_of};
use choscormobile_internet::connection::{End, Phase, Read};
use choscormobile_internet::tcp::{Mark, Segment};
use choscormobile_internet::time::Moment;
use choscormobile_internet::udp::Ports;

const MARKS: [Mark; 4] = [Mark::Nothing, Mark::Start, Mark::Finish, Mark::Reset];
const EXPECTED: u32 = START_OF_SERVER.wrapping_add(1);
const SENT: u32 = START_OF_PHONE.wrapping_add(1);

#[test]
fn only_a_server_that_saw_the_question_can_answer_or_refuse_it() {
    for acknowledges in [START_OF_PHONE, SENT.wrapping_add(1), 0] {
        for mark in MARKS {
            let mut phone = phone();
            segments_of(&mut phone, 0);
            phone.receive(&from_server(9, acknowledges, mark), Moment(20));
            assert_eq!(phone.phase(), Phase::Starting);
        }
    }
    let mut phone = phone();
    segments_of(&mut phone, 0);
    phone.receive(&from_server(9, SENT, Mark::Reset), Moment(20));
    assert_eq!(phone.phase(), Phase::Ended(End::Refused));
    assert_eq!(segments_of(&mut phone, 20), []);
}

#[test]
fn only_the_exact_number_resets_a_connection() {
    for wrong in [1, 2, 30_000, 40_000, u32::MAX, u32::MAX - 9] {
        let mut phone = open_phone();
        let reset = from_server(EXPECTED.wrapping_add(wrong), SENT, Mark::Reset);
        phone.receive(&reset, Moment(1000));
        assert_eq!(phone.phase(), Phase::Open);
    }
    let mut phone = open_phone();
    phone.receive(&from_server(EXPECTED, SENT, Mark::Reset), Moment(1000));
    assert_eq!(phone.phase(), Phase::Ended(End::Reset));
}

#[test]
fn a_flood_of_wrong_packets_gets_few_answers() {
    let mut phone = open_phone();
    let mut answers = 0;
    for now in 1_000..2_000 {
        for mark in [Mark::Start, Mark::Reset, Mark::Nothing] {
            phone.receive(
                &from_server(EXPECTED.wrapping_add(7), SENT, mark),
                Moment(now),
            );
            let old = from_server(EXPECTED.wrapping_sub(90_000), SENT, mark);
            phone.receive(&old, Moment(now));
            answers += segments_of(&mut phone, now).len();
        }
    }
    assert!((1..=3).contains(&answers), "{answers} answers");
    assert_eq!(phone.phase(), Phase::Open);
}

#[test]
fn bytes_with_an_impossible_answer_are_ignored() {
    for acknowledges in [
        SENT.wrapping_add(1),
        SENT.wrapping_add(1 << 30),
        SENT.wrapping_sub(70_000),
    ] {
        let mut phone = open_phone();
        let segment = Segment {
            contents: b"false",
            ..from_server(EXPECTED, acknowledges, Mark::Finish)
        };
        phone.receive(&segment, Moment(1000));
        let mut room = [0; 8];
        assert_eq!(phone.read(&mut room, Moment(1000)), Read::NothingYet);
    }
}

#[test]
fn nearly_right_packets_in_any_order_never_break_a_connection() {
    let mut random = Random(0x5EED);
    let contents = [7; 1460];
    let mut ends = [0; 4];
    for _ in 0..4_000 {
        let mut phone = open_phone();
        let mut now = 1_000;
        let mut room = [0; 900];
        for _ in 0..60 {
            let near = |random: &mut Random, number: u32| {
                let distance = [3, 2_000, 40_000][random.below(3)];
                let forward = u32::try_from(random.below(distance)).unwrap();
                let back = u32::try_from(random.below(3)).unwrap();
                number.wrapping_add(forward).wrapping_sub(back)
            };
            let (sequence, acknowledges) = (near(&mut random, EXPECTED), near(&mut random, SENT));
            let mark = MARKS[if random.below(8) == 0 {
                random.below(4)
            } else {
                0
            }];
            let segment = Segment {
                ports: Ports {
                    from: PORTS.to,
                    to: PORTS.from,
                },
                sequence,
                acknowledges: (random.below(20) > 0).then_some(acknowledges),
                mark,
                window: u16::try_from(random.below(3) * random.below(30_000)).unwrap(),
                most_in_segment: None,
                contents: &contents[..random.below(contents.len())],
            };
            phone.receive(&segment, Moment(now));
            match random.below(6) {
                0 => {
                    phone.write(&contents[..random.below(contents.len())]);
                }
                1 => {
                    let count = random.below(room.len());
                    let _ = phone.read(&mut room[..count], Moment(now));
                }
                2 if random.below(10) == 0 => phone.finish(),
                _ => {}
            }
            segments_of(&mut phone, now);
            let wakes_at = phone.wakes_at(Moment(now));
            assert!(
                wakes_at.is_none_or(|at| at.0 > now),
                "the phone never rests"
            );
            now += [1, 50, 2_000][random.below(3)];
        }
        ends[match phone.phase() {
            Phase::Ended(End::Finished) => 0,
            Phase::Ended(End::Reset) => 1,
            Phase::Ended(End::Lost) => 2,
            _ => 3,
        }] += 1;
    }
    assert!(ends[1] > 0 && ends[3] > 0, "{ends:?}");
}
