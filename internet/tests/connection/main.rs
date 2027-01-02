mod server;
mod strangers;

use choscormobile_internet::connection::{
    Connection, End, LARGEST_SEGMENT_V4, Phase, RECEIVE_ROOM, Read, SEND_ROOM,
};
use choscormobile_internet::tcp::{Mark, Segment};
use choscormobile_internet::time::Moment;
use server::{FATES, Fate, Habits, PORTS, Server, Side, World, from_server};
use std::collections::BTreeSet;

pub const START_OF_PHONE: u32 = u32::MAX - 700;
pub const START_OF_SERVER: u32 = u32::MAX - 1500;
const DECIDED: u32 = 7;
const TRIES_TO_START: u32 = 5;
const ALL_TRIES_LOST: usize = 1 + 4 + 16 + 64 + 256;
const PERCENT: usize = 100;

pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 16).unwrap() % limit
    }
}

pub fn phone() -> Connection {
    Connection::new(PORTS, LARGEST_SEGMENT_V4, START_OF_PHONE)
}

fn words(length: usize, seed: u8) -> Vec<u8> {
    let octet = |place: usize| u8::try_from((place * 7 + place / 251) % 251).unwrap();
    (0..length).map(|place| octet(place) ^ seed).collect()
}

pub fn segments_of(phone: &mut Connection, now: u64) -> Vec<(u32, Mark, usize)> {
    let mut room = [0; LARGEST_SEGMENT_V4 as usize];
    let mut segments = Vec::new();
    while let Some(segment) = phone.next_segment(Moment(now), &mut room) {
        segments.push((segment.sequence, segment.mark, segment.contents.len()));
        assert!(segments.len() < 100, "the phone never stops sending");
    }
    segments
}

pub fn open_phone() -> Connection {
    let mut phone = phone();
    assert_eq!(
        segments_of(&mut phone, 0),
        [(START_OF_PHONE, Mark::Start, 0)]
    );
    let answer = from_server(START_OF_SERVER, START_OF_PHONE.wrapping_add(1), Mark::Start);
    phone.receive(&answer, Moment(20));
    assert_eq!(phone.phase(), Phase::Open);
    assert_eq!(segments_of(&mut phone, 20).len(), 1);
    phone
}

fn is_asleep(phone: &Connection, now: u64) -> bool {
    phone.wakes_at(Moment(now)).is_none()
}

#[test]
fn everything_arrives_whatever_happens_to_the_first_packets() {
    let mut ways_sent = BTreeSet::new();
    for finishes_first in [false, true] {
        for number in 0..4_usize.pow(DECIDED) {
            let decide = |_, packet: usize| {
                u32::try_from(packet)
                    .ok()
                    .filter(|packet| *packet < DECIDED)
                    .map_or(Fate::Arrives, |packet| {
                        FATES[number / 4_usize.pow(packet) % 4]
                    })
            };
            let habits = Habits {
                finishes_first,
                ..Habits::default()
            };
            let server = Server::new(START_OF_SERVER, words(2500, 1), habits);
            let mut world = World::new(phone(), server, words(1700, 2), decide);
            world.run();
            if number % 4_usize.pow(TRIES_TO_START) == ALL_TRIES_LOST {
                assert_eq!(world.phone.phase(), Phase::Ended(End::NoAnswer));
                continue;
            }
            world.check_everything_arrived();
            ways_sent.insert(world.sent);
        }
    }
    assert!(ways_sent.len() > 10, "every run was nearly the same");
}

#[test]
fn everything_arrives_over_a_bad_connection() {
    for (seed, percent_lost) in (1..=60).zip([0, 1, 5, 15, 30].into_iter().cycle()) {
        let mut random = Random(seed * 0x9E37_79B9);
        let mut settings = Random(seed * 0x0DA3_A6ED);
        let decide = |_, _| {
            if random.below(PERCENT) < percent_lost {
                FATES[1 + random.below(3)]
            } else {
                Fate::Arrives
            }
        };
        let habits = Habits {
            finishes_first: settings.below(2) == 0,
            room: 1000 + settings.below(40_000),
            reads_every: [0, 50, 900][settings.below(3)],
            segment: 200 + settings.below(1200),
        };
        let server = Server::new(START_OF_SERVER, words(settings.below(150_000), 1), habits);
        let sends = words(settings.below(60_000), 2);
        let mut world = World::new(phone(), server, sends, decide);
        world.reads_per_step = 100 + settings.below(20_000);
        world.run();
        world.check_everything_arrived();
    }
}

#[test]
fn a_good_connection_is_fast_and_sends_little() {
    let server = Server::new(START_OF_SERVER, words(1_000_000, 1), Habits::default());
    let mut world = World::new(phone(), server, words(100, 2), |_, _| Fate::Arrives);
    world.run();
    world.check_everything_arrived();
    let least_time = 1_000_000 / 8_000 * 40;
    assert!(world.now < least_time + 11_000, "took {} ms", world.now);
    assert!(world.sent < 1_000 + 500 + 30, "{} packets", world.sent);

    let server = Server::new(START_OF_SERVER, Vec::new(), Habits::default());
    let mut world = World::new(phone(), server, words(1_000_000, 2), |_, _| Fate::Arrives);
    world.run();
    world.check_everything_arrived();
    assert!(world.now < 14_000, "took {} ms", world.now);
    let sent_by_phone = 1_000;
    assert!(
        world.sent < 2 * sent_by_phone + 100,
        "{} packets",
        world.sent
    );
}

#[test]
fn a_few_lost_packets_are_sent_again_before_any_timeout() {
    for lost in [&[20][..], &[20, 22, 25]] {
        let mut count = 0;
        let decide = |side, _| {
            count += usize::from(side == Side::Phone);
            if side == Side::Phone && lost.contains(&count) {
                Fate::IsLost
            } else {
                Fate::Arrives
            }
        };
        let server = Server::new(START_OF_SERVER, Vec::new(), Habits::default());
        let mut world = World::new(phone(), server, words(100_000, 2), decide);
        world.run();
        world.check_everything_arrived();
        assert!(world.now < 10_600, "took {} ms", world.now);
    }
}

#[test]
fn a_silent_server_is_given_up() {
    let mut phone = phone();
    let mut now = 0;
    let mut tries = 0;
    while let Some(at) = phone.wakes_at(Moment(now)) {
        now = now.max(at.0);
        for (sequence, mark, length) in segments_of(&mut phone, now) {
            assert_eq!((sequence, mark, length), (START_OF_PHONE, Mark::Start, 0));
            tries += 1;
        }
    }
    assert_eq!(phone.phase(), Phase::Ended(End::NoAnswer));
    assert_eq!((tries, now), (5, 31_000));
    assert!(phone.is_done());
}

#[test]
fn a_server_that_disappears_is_given_up() {
    let mut phone = open_phone();
    assert!(is_asleep(&phone, 100), "an idle connection wakes the phone");
    assert_eq!(phone.write(b"hello"), 5);
    let mut now = 100;
    let mut sent = 0;
    while let Some(at) = phone.wakes_at(Moment(now)) {
        now = now.max(at.0);
        sent += segments_of(&mut phone, now).len();
    }
    assert_eq!(phone.phase(), Phase::Ended(End::Lost));
    assert_eq!(sent, 9 + 1);
    assert!((60_000..400_000).contains(&now), "after {now} ms");
}

#[test]
fn a_server_without_room_is_asked_ever_more_rarely_and_then_given_up() {
    let mut phone = open_phone();
    let full = Segment {
        window: 0,
        ..from_server(
            START_OF_SERVER.wrapping_add(1),
            START_OF_PHONE.wrapping_add(1),
            Mark::Nothing,
        )
    };
    phone.receive(&full, Moment(100));
    phone.write(b"hello");
    assert_eq!(segments_of(&mut phone, 100), []);
    let mut now = 100;
    let mut asked = Vec::new();
    while let Some(at) = phone.wakes_at(Moment(now)) {
        now = now.max(at.0);
        for (_, mark, length) in segments_of(&mut phone, now) {
            if mark == Mark::Nothing {
                assert_eq!(length, 1);
                asked.push(now);
                phone.receive(&full, Moment(now + 20));
            }
        }
    }
    assert_eq!(phone.phase(), Phase::Ended(End::Lost));
    assert_eq!(asked.len(), 8);
    assert!(asked.is_sorted_by_key(|at| *at));
    assert!(asked[7] - asked[6] > 20_000);
}

#[test]
fn a_reader_that_stops_reading_stops_the_server_and_starts_it_again() {
    let server = Server::new(START_OF_SERVER, words(200_000, 1), Habits::default());
    let mut world = World::new(phone(), server, Vec::new(), |_, _| Fate::Arrives);
    world.reads_per_step = 0;
    for _ in 0..300 {
        world.step();
    }
    assert_eq!(world.read, []);
    world.reads_per_step = 64 << 10;
    world.run();
    world.check_everything_arrived();
}

#[test]
fn leaving_tells_the_server_once() {
    let mut phone = open_phone();
    phone.write(b"hello");
    segments_of(&mut phone, 50);
    phone.abandon();
    let sequence = START_OF_PHONE.wrapping_add(1 + 5);
    assert_eq!(segments_of(&mut phone, 60), [(sequence, Mark::Reset, 0)]);
    assert!(phone.is_done() && is_asleep(&phone, 60));
    assert_eq!(phone.write(b"more"), 0);
    let mut room = [0; 4];
    assert_eq!(
        phone.read(&mut room, Moment(70)),
        Read::Ended(End::Abandoned)
    );
}

#[test]
fn a_server_that_never_finishes_is_left() {
    let mut phone = open_phone();
    phone.finish();
    assert_eq!(segments_of(&mut phone, 50).len(), 1);
    let sequence = START_OF_SERVER.wrapping_add(1);
    let answer = from_server(sequence, START_OF_PHONE.wrapping_add(2), Mark::Nothing);
    phone.receive(&answer, Moment(90));
    assert_eq!(segments_of(&mut phone, 90), []);
    assert_eq!(phone.wakes_at(Moment(90)), Some(Moment(60_090)));
    let (_, mark, _) = segments_of(&mut phone, 60_090)[0];
    assert_eq!(mark, Mark::Reset);
    assert!(phone.is_done());
}

#[test]
fn nobody_can_write_or_send_more_than_there_is_room_for() {
    let mut phone = open_phone();
    assert_eq!(phone.write(&words(SEND_ROOM + 9, 0)), SEND_ROOM);
    assert_eq!((phone.write(b"x"), phone.room_to_write()), (0, 0));

    let acknowledges = START_OF_PHONE.wrapping_add(1);
    let flood = words(1000, 3);
    let first = START_OF_SERVER.wrapping_add(1);
    for number in 0..100 {
        let segment = Segment {
            contents: &flood,
            ..from_server(
                first.wrapping_add(number * 1000),
                acknowledges,
                Mark::Nothing,
            )
        };
        phone.receive(&segment, Moment(100));
    }
    let mut room = vec![0; 2 * RECEIVE_ROOM];
    assert_eq!(
        phone.read(&mut room, Moment(100)),
        Read::Bytes(RECEIVE_ROOM)
    );
}

fn to_open_phone(window: u16, contents: &[u8]) -> Segment<'_> {
    Segment {
        window,
        contents,
        ..from_server(
            START_OF_SERVER.wrapping_add(1),
            START_OF_PHONE.wrapping_add(1),
            Mark::Nothing,
        )
    }
}

#[test]
fn reading_tells_a_waiting_server_that_there_is_room() {
    let mut phone = open_phone();
    let first = START_OF_SERVER.wrapping_add(1);
    let whole = words(RECEIVE_ROOM, 3);
    for (number, contents) in (0..).zip(whole.chunks(1024)) {
        let segment = Segment {
            sequence: first.wrapping_add(number * 1024),
            ..to_open_phone(20_000, contents)
        };
        phone.receive(&segment, Moment(100));
    }
    segments_of(&mut phone, 200);
    let mut room = vec![0; RECEIVE_ROOM / 2];
    phone.read(&mut room[1..], Moment(300));
    assert_eq!(segments_of(&mut phone, 300), []);
    phone.read(&mut room[..1], Moment(300));
    assert_eq!(segments_of(&mut phone, 300).len(), 1);
}

#[test]
fn a_late_packet_does_not_bring_back_an_old_window() {
    let mut phone = open_phone();
    let acknowledges = START_OF_PHONE.wrapping_add(1);
    let sequence = START_OF_SERVER.wrapping_add(1 + 5);
    phone.receive(&to_open_phone(9_000, b"hello"), Moment(100));
    let newest = Segment {
        window: 3,
        contents: b"more",
        ..from_server(sequence, acknowledges, Mark::Nothing)
    };
    phone.receive(&newest, Moment(101));
    phone.receive(&to_open_phone(9_000, b"hellomore"), Moment(102));
    phone.write(b"0123456789");
    let sent: usize = segments_of(&mut phone, 103)
        .iter()
        .map(|(_, _, length)| length)
        .sum();
    assert_eq!(sent, 3);
}

#[test]
fn a_server_that_makes_room_is_served_at_once_and_with_short_timeouts() {
    let mut phone = open_phone();
    phone.receive(&to_open_phone(0, b""), Moment(100));
    phone.write(b"hello");
    let mut now = 100;
    for _ in 0..5 {
        segments_of(&mut phone, now);
        now = phone.wakes_at(Moment(now)).unwrap().0;
    }
    phone.receive(&to_open_phone(9_000, b""), Moment(now));
    let first = START_OF_PHONE.wrapping_add(1);
    assert_eq!(segments_of(&mut phone, now), [(first, Mark::Nothing, 5)]);
    assert!(phone.wakes_at(Moment(now)).unwrap().0 <= now + 1_000);
}

#[test]
fn a_finished_connection_is_forgotten_even_if_the_server_repeats_itself() {
    let mut phone = open_phone();
    phone.finish();
    segments_of(&mut phone, 50);
    let sequence = START_OF_SERVER.wrapping_add(1);
    let finish = from_server(sequence, START_OF_PHONE.wrapping_add(2), Mark::Finish);
    for now in (100..10_100).step_by(1_000) {
        phone.receive(&finish, Moment(now));
        assert_eq!(segments_of(&mut phone, now).len(), 1);
    }
    assert_eq!(segments_of(&mut phone, 10_100), []);
    assert_eq!(phone.phase(), Phase::Ended(End::Finished));
}

#[test]
fn the_server_cannot_finish_before_its_last_byte() {
    let mut phone = open_phone();
    phone.receive(&to_open_phone(9_000, b"hello"), Moment(100));
    let sequence = START_OF_SERVER.wrapping_add(1 + 4);
    let acknowledges = START_OF_PHONE.wrapping_add(1);
    phone.receive(
        &from_server(sequence, acknowledges, Mark::Finish),
        Moment(110),
    );
    let mut room = [0; 8];
    assert_eq!(phone.read(&mut room, Moment(120)), Read::Bytes(5));
    assert_eq!(phone.read(&mut room, Moment(120)), Read::NothingYet);
}
