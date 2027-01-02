#![expect(dead_code)]

#[path = "../tests/network/home.rs"]
mod home;
#[path = "../tests/packets/answers.rs"]
mod vectors;

use choscormobile_internet::arp;
use choscormobile_internet::ethernet::{Frame, Kind};
use choscormobile_internet::ip::{Packet, Protocol};
use choscormobile_internet::neighbors::Message;
use choscormobile_internet::random::Random;
use choscormobile_internet::tcp::{Mark, Segment};
use choscormobile_internet::time::Moment;
use choscormobile_internet::udp::Datagram;
use core::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use home::{
    Dice, Habits, Home, PHONE, Phone, ROUTER, ROUTER_V4, datagram_to_phone, framed,
    segment_to_phone,
};
use std::env;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Write as _};
use std::os::unix::net::UnixDatagram;
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FALSE_PACKETS_PER_ANSWER: usize = 30;
const ANSWERS_PER_BURST: usize = 100;
const QUESTIONS_PER_BURST: usize = 60;
const PHONE_V4: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 99);
const ROUTER_V6: Ipv6Addr = Ipv6Addr::new(0xFE80, 0, 0, 0, 0, 0, 0, 2);
const LONGEST: usize = 2048;
const SMALLEST: usize = 60;
const NO_BUFFER_SPACE_ON_MAC: i32 = 55;
const SEED: u64 = 0x57A6_E255;

struct Nobody;

impl Phone for Nobody {
    fn take(&mut self, _: &[u8], _: Moment) {}

    fn give(&mut self, _: Moment, _: &mut [u8]) -> Option<usize> {
        None
    }

    fn rests_until(&self, _: Moment) -> Option<Moment> {
        None
    }
}

fn main() -> io::Result<()> {
    let paths: Vec<_> = env::args_os().skip(1).collect();
    if paths == ["now"] {
        println!("{}", unix_milliseconds()?);
        return Ok(());
    }
    let [own, phone, log] = paths.as_slice() else {
        return Err(io::Error::other(
            "give the socket of this network, the socket of the phone, and a log",
        ));
    };
    let socket = UnixDatagram::bind(own)?;
    let mut log = File::create(log)?;
    let mut dice = Dice(SEED);
    let mut home = Home::with(Nobody, Habits::GOOD);
    home.gives = PHONE_V4;
    let mut until_burst = ANSWERS_PER_BURST;
    let mut room = [0; LONGEST];
    loop {
        let used = socket.recv(&mut room)?;
        writeln!(log, "{}", unix_milliseconds()?)?;
        for answer in home.answers(&room[..used]) {
            let place = dice.below(FALSE_PACKETS_PER_ANSWER);
            for number in 0..FALSE_PACKETS_PER_ANSWER {
                if number == place {
                    deliver(&socket, &answer, phone)?;
                }
                let packet = false_packet(&answer, &mut dice);
                if says_something_else(&answer, &packet) {
                    continue;
                }
                deliver(&socket, &packet, phone)?;
            }
        }
        if let Some(phone_v6) = own_address_v6(&room[..used]) {
            until_burst -= 1;
            if until_burst == 0 {
                until_burst = ANSWERS_PER_BURST;
                for number in 0..QUESTIONS_PER_BURST {
                    deliver(&socket, &question_about_phone(number, phone_v6), phone)?;
                }
            }
        }
        home.seen.clear();
        home.names.clear();
        home.received.clear();
    }
}

fn own_address_v6(sent: &[u8]) -> Option<Ipv6Addr> {
    let frame = Frame::decode(sent)?;
    match Packet::decode(frame.kind, frame.contents)?.route.from {
        IpAddr::V6(from) if !from.is_unspecified() => Some(from),
        _ => None,
    }
}

fn question_about_phone(number: usize, phone_v6: Ipv6Addr) -> Vec<u8> {
    if number.is_multiple_of(2) {
        let question = arp::Packet {
            purpose: arp::Purpose::Ask,
            station: ROUTER,
            address: ROUTER_V4,
            about: PHONE_V4,
        };
        return framed(PHONE, ROUTER, Kind::Arp, |room| question.encode(room));
    }
    let question = Message::Ask {
        about: phone_v6,
        station: Some(ROUTER),
    };
    framed(PHONE, ROUTER, Kind::V6, |room| {
        question.encode(ROUTER_V6, phone_v6, room)
    })
}

fn unix_milliseconds() -> io::Result<u128> {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map(|time| time.as_millis()).map_err(io::Error::other)
}

fn deliver(socket: &UnixDatagram, packet: &[u8], phone: &OsStr) -> io::Result<()> {
    loop {
        match socket.send_to(packet, phone) {
            Err(error) if error.raw_os_error() == Some(NO_BUFFER_SPACE_ON_MAC) => {
                sleep(Duration::from_micros(200));
            }
            sent => return sent.map(drop),
        }
    }
}

fn says_something_else(answer: &[u8], packet: &[u8]) -> bool {
    let (Some(right), Some(wrong)) = (Frame::decode(answer), Frame::decode(packet)) else {
        return false;
    };
    let right = Packet::decode(right.kind, right.contents);
    let wrong = Packet::decode(wrong.kind, wrong.contents);
    let (Some(right), Some(wrong)) = (right, wrong) else {
        return false;
    };
    match (Segment::decode(&right), Segment::decode(&wrong)) {
        (Some(right), Some(wrong)) => {
            (right.ports, right.sequence) == (wrong.ports, wrong.sequence) && right != wrong
        }
        _ => false,
    }
}

fn false_packet(answer: &[u8], dice: &mut Dice) -> Vec<u8> {
    let mut packet = match dice.below(4) {
        0 => answer.to_vec(),
        1 => answer[..dice.below(answer.len())].to_vec(),
        2 => {
            let mut noise = answer.to_vec();
            noise[12..].fill_with(|| dice.byte());
            return noise;
        }
        _ => return forged(answer, dice).unwrap_or_else(|| answer[..SMALLEST / 2].to_vec()),
    };
    let most = packet.len().max(1);
    for _ in 0..=dice.below(3) {
        if let Some(byte) = packet.get_mut(dice.below(most)) {
            *byte ^= dice.byte().max(1);
        }
    }
    packet.resize(packet.len().max(SMALLEST), 0);
    packet
}

fn forged(answer: &[u8], dice: &mut Dice) -> Option<Vec<u8>> {
    let frame = Frame::decode(answer)?;
    assert_eq!((frame.to, frame.from), (PHONE, ROUTER));
    let packet = Packet::decode(frame.kind, frame.contents)?;
    let (from, to) = (packet.route.from, packet.route.to);
    let mut contents: Vec<u8> = (0..dice.below(600)).map(|_| dice.byte()).collect();
    match packet.route.protocol {
        Protocol::Tcp => {
            let segment = Segment::decode(&packet)?;
            let marks = [Mark::Nothing, Mark::Start, Mark::Finish, Mark::Reset];
            let forged = Segment {
                sequence: dice.four(),
                acknowledges: segment.acknowledges.filter(|_| dice.below(4) > 0),
                mark: marks[dice.below(marks.len())],
                contents: &contents,
                ..segment
            };
            Some(segment_to_phone(from, to, &forged))
        }
        Protocol::Udp => {
            let datagram = Datagram::decode(&packet)?;
            if dice.below(2) == 0 {
                contents = datagram.contents.to_vec();
                let number = contents.get_mut(..2)?;
                number[dice.below(2)] ^= dice.byte().max(1);
            }
            let number_is_elsewhere = datagram.ports.from == 67;
            if number_is_elsewhere {
                contents.get_mut(4..8)?.fill(0);
            }
            Some(datagram_to_phone(from, to, datagram.ports, &contents))
        }
        Protocol::IcmpV6 => None,
    }
}

impl Dice {
    fn byte(&mut self) -> u8 {
        self.two().to_le_bytes()[0]
    }
}
