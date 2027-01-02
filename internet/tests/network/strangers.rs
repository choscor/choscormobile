use crate::home::{
    Dice, Habits, Home, PHONE, PHONE_V4, ROUTER, ROUTER_V4, SERVER_V4, Seen, datagram_to_phone,
    framed, lease_answer, name_answer, router_message, segment_to_phone,
};
use crate::{APP, vectors};
use choscormobile_internet::arp;
use choscormobile_internet::connection::Phase;
use choscormobile_internet::dns::Family;
use choscormobile_internet::ethernet::{Kind, Station};
use choscormobile_internet::tcp::{Mark, Segment};
use choscormobile_internet::udp::Ports;

const STRANGER: Station = Station([2, 6, 6, 6, 6, 6]);

#[test]
fn a_false_name_answer_is_ignored() {
    let mut home = Home::after_start(Habits {
        answers_names: false,
        ..Habits::GOOD
    });
    let lookup = home.look_up(Family::V4);
    home.exchange();
    let (ports, server, question) = home.names[0];
    let back = Ports {
        from: 53,
        to: ports.from,
    };
    let answer = name_answer(&question);
    let mut wrong_number = question;
    wrong_number.number ^= 1;
    let phone = PHONE_V4.into();
    for false_answer in [
        datagram_to_phone(SERVER_V4, phone, back, &answer),
        datagram_to_phone(server, phone, Ports { from: 54, ..back }, &answer),
        datagram_to_phone(
            server,
            phone,
            Ports {
                to: back.to ^ 1,
                ..back
            },
            &answer,
        ),
        datagram_to_phone(server, phone, back, &name_answer(&wrong_number)),
        datagram_to_phone(server, [10, 0, 2, 255].into(), back, &answer),
    ] {
        home.give(&false_answer);
        assert_eq!(home.phone.take_answer(APP, lookup), None);
    }
    home.give(&datagram_to_phone(server, phone, back, &answer));
    assert!(home.phone.take_answer(APP, lookup).is_some());
}

#[test]
fn a_lease_that_nobody_asked_for_is_ignored() {
    let mut home = Home::after_start(Habits::GOOD);
    for hex in [vectors::LEASE_AGREED, vectors::LEASE_REFUSED] {
        for number in [[0; 4], [1, 2, 3, 4]] {
            home.give(&lease_answer(hex, &number));
        }
    }
    home.run_until(home.now + 10_000);
    assert_eq!(home.seen, []);
}

#[test]
fn a_stranger_cannot_take_the_place_of_the_router() {
    let mut home = Home::after_start(Habits::GOOD);
    let connection = home.connect(SERVER_V4);
    home.exchange();
    let claim = arp::Packet {
        purpose: arp::Purpose::Answer { to: PHONE },
        station: STRANGER,
        address: ROUTER_V4,
        about: PHONE_V4,
    };
    let claim = framed(PHONE, STRANGER, Kind::Arp, |room| claim.encode(room));
    home.give(&claim);
    assert!(home.echoes(connection, b"hello"));
    let mut room = [0; 1514];
    let now = choscormobile_internet::time::Moment(home.now);
    home.phone
        .connection(APP, connection)
        .unwrap()
        .write(b"again");
    home.phone.next_frame(now, &mut room).unwrap();
    assert_eq!(room[..6], ROUTER.0);
}

#[test]
fn nobody_gets_an_answer_from_a_closed_port() {
    let mut home = Home::after_start(Habits::GOOD);
    let phone = PHONE_V4.into();
    for mark in [Mark::Start, Mark::Nothing, Mark::Finish, Mark::Reset] {
        let knock = Segment {
            ports: Ports {
                from: 5_000,
                to: 80,
            },
            sequence: 1,
            acknowledges: None,
            mark,
            window: 1_000,
            most_in_segment: None,
            contents: b"open up",
        };
        home.give(&segment_to_phone(SERVER_V4, phone, &knock));
    }
    let ports = Ports {
        from: 5_000,
        to: 53,
    };
    home.give(&datagram_to_phone(SERVER_V4, phone, ports, b"anyone?"));
    assert_eq!(home.seen, []);
}

#[test]
fn the_phone_answers_who_has_its_address_and_nothing_else() {
    let mut home = Home::after_start(Habits::GOOD);
    for (about, expected) in [(PHONE_V4, 1), (ROUTER_V4, 1)] {
        let question = arp::Packet {
            purpose: arp::Purpose::Ask,
            station: ROUTER,
            address: ROUTER_V4,
            about,
        };
        let question = framed(Station::EVERYONE, ROUTER, Kind::Arp, |room| {
            question.encode(room)
        });
        home.give(&question);
        assert_eq!(home.count(|seen| *seen == Seen::StationAnswered), expected);
    }
}

#[test]
fn damaged_packets_never_stop_the_phone() {
    let mut dice = Dice(0x0DA3_A6ED);
    let mut home = Home::after_start(Habits::GOOD);
    let phone = PHONE_V4.into();
    for round in 0..40_000_u32 {
        let connection = home.connect(SERVER_V4);
        let lookup = home.look_up([Family::V4, Family::V6][dice.below(2)]);
        home.habits.answers_names = dice.below(2) == 0;
        home.exchange();
        let sent = home.names.last().copied();
        let mut frames = vec![
            router_message(u16::try_from(dice.below(3_000)).unwrap()),
            lease_answer(vectors::LEASE_AGREED, &round.to_be_bytes()),
        ];
        if let Some((ports, server, question)) = sent {
            let back = Ports {
                from: 53,
                to: ports.from,
            };
            let mut answer = name_answer(&question);
            let place = dice.below(answer.len());
            answer[place] = u8::try_from(dice.below(256)).unwrap();
            frames.push(datagram_to_phone(server, phone, back, &answer));
        }
        for mut frame in frames {
            if dice.below(2) == 0 {
                let place = dice.below(frame.len());
                frame[place] = u8::try_from(dice.below(256)).unwrap();
            }
            if dice.below(8) == 0 {
                frame.truncate(dice.below(frame.len()));
            }
            home.give(&frame);
        }
        home.phone.leave(APP, connection);
        home.phone.forget(APP, lookup);
        home.now += [1, 100, 5_000][dice.below(3)];
        home.exchange();
        home.seen.clear();
        home.names.clear();
    }
    home.habits = Habits::GOOD;
    home.run_until(home.now + 90_000);
    let connection = home.connect(SERVER_V4);
    home.exchange();
    assert_eq!(home.phase(connection), Phase::Open);
    assert!(home.echoes(connection, b"still here"));
}
