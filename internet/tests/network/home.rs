use crate::vectors;
use choscormobile_internet::arp;
use choscormobile_internet::dns::{Family, Question};
use choscormobile_internet::ethernet::{Frame, HEADER_BYTES, Kind, LONGEST_FRAME, Station, header};
use choscormobile_internet::internet::Internet;
use choscormobile_internet::ip::{Packet, Protocol, Route};
use choscormobile_internet::lines::Lines;
use choscormobile_internet::name::Name;
use choscormobile_internet::neighbors::Message;
use choscormobile_internet::random::Random;
use choscormobile_internet::tcp::{Mark, Segment};
use choscormobile_internet::time::Moment;
use choscormobile_internet::udp::{Datagram, Ports};
use core::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub const PHONE: Station = Station([0x52, 0x54, 0, 0x12, 0x34, 0x56]);
pub const ROUTER: Station = Station([0x52, 0x55, 0x0A, 0, 2, 2]);
pub const PHONE_V4: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 15);
pub const ROUTER_V4: Ipv4Addr = Ipv4Addr::new(10, 0, 2, 2);
pub const SERVER_V4: IpAddr = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7));
pub const LEASE_SECONDS: u64 = 86_400;
const MOST_STEPS: usize = 20_000;

pub struct Dice(pub u64);

impl Random for Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

impl Dice {
    pub fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.next() >> 16).unwrap() % limit
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    LeaseAsked { kind: u8, to: IpAddr },
    StationAsked(IpAddr),
    StationAnswered,
    RouterAsked,
    AddressChecked(Ipv6Addr),
    NameAsked { question: Ports, server: IpAddr },
    Segment(Mark, usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Habits {
    pub gives_addresses: bool,
    pub answers_about_stations: bool,
    pub answers_names: bool,
    pub objects: usize,
    pub silent_servers: Option<Family>,
    pub refuses: Option<Family>,
    pub unanswered: Option<Family>,
    pub copies: u8,
}

impl Habits {
    pub const GOOD: Self = Self {
        gives_addresses: true,
        answers_about_stations: true,
        answers_names: true,
        objects: 0,
        silent_servers: None,
        refuses: None,
        unanswered: None,
        copies: 1,
    };
    pub const SILENT: Self = Self {
        gives_addresses: false,
        answers_about_stations: false,
        answers_names: false,
        objects: 0,
        silent_servers: None,
        refuses: None,
        unanswered: None,
        copies: 1,
    };
}

pub trait Phone {
    fn take(&mut self, frame: &[u8], now: Moment);
    fn give(&mut self, now: Moment, room: &mut [u8]) -> Option<usize>;
    fn rests_until(&self, now: Moment) -> Option<Moment>;
}

impl Phone for Internet<Dice> {
    fn take(&mut self, frame: &[u8], now: Moment) {
        self.receive(frame, now);
    }

    fn give(&mut self, now: Moment, room: &mut [u8]) -> Option<usize> {
        self.next_frame(now, room)
    }

    fn rests_until(&self, now: Moment) -> Option<Moment> {
        self.wakes_at(now)
    }
}

impl Phone for Lines<Dice> {
    fn take(&mut self, frame: &[u8], now: Moment) {
        self.receive(frame, now);
    }

    fn give(&mut self, now: Moment, room: &mut [u8]) -> Option<usize> {
        self.next_frame(now, room)
    }

    fn rests_until(&self, now: Moment) -> Option<Moment> {
        self.wakes_at(now)
    }
}

pub struct Home<P = Internet<Dice>> {
    pub phone: P,
    pub habits: Habits,
    pub now: u64,
    pub seen: Vec<(u64, Seen)>,
    pub names: Vec<(Ports, IpAddr, Question)>,
    pub received: Vec<u8>,
    pub gives: Ipv4Addr,
}

fn bytes(hex: &str) -> Vec<u8> {
    hex.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

pub fn framed(
    to: Station,
    from: Station,
    kind: Kind,
    write: impl FnOnce(&mut [u8]) -> Option<usize>,
) -> Vec<u8> {
    let mut frame = [0; LONGEST_FRAME];
    frame[..HEADER_BYTES].copy_from_slice(&header(to, from, kind));
    let used = write(&mut frame[HEADER_BYTES..]).unwrap();
    frame[..HEADER_BYTES + used].to_vec()
}

pub const fn kind_of(address: IpAddr) -> Kind {
    if address.is_ipv4() {
        Kind::V4
    } else {
        Kind::V6
    }
}

pub const fn route(from: IpAddr, to: IpAddr) -> Route {
    Route {
        from,
        to,
        protocol: Protocol::Udp,
        hops: 64,
    }
}

pub fn datagram_to_phone(from: IpAddr, to: IpAddr, ports: Ports, contents: &[u8]) -> Vec<u8> {
    let datagram = Datagram { ports, contents };
    framed(PHONE, ROUTER, kind_of(to), |room| {
        datagram.encode(route(from, to), room)
    })
}

pub fn segment_to_phone(from: IpAddr, to: IpAddr, segment: &Segment<'_>) -> Vec<u8> {
    framed(PHONE, ROUTER, kind_of(to), |room| {
        segment.encode(route(from, to), room)
    })
}

pub fn lease_answer(hex: &str, number: &[u8]) -> Vec<u8> {
    lease_answer_about(PHONE_V4, hex, number)
}

fn lease_answer_about(address: Ipv4Addr, hex: &str, number: &[u8]) -> Vec<u8> {
    let mut answer = bytes(hex);
    answer[4..8].copy_from_slice(number);
    answer[16..20].copy_from_slice(&address.octets());
    let ports = Ports { from: 67, to: 68 };
    datagram_to_phone(ROUTER_V4.into(), address.into(), ports, &answer)
}

pub fn name_answer(question: &Question) -> Vec<u8> {
    name_answer_with(question, 1)
}

fn name_answer_with(question: &Question, copies: u8) -> Vec<u8> {
    let mut answer = vec![0; 600];
    let used = question.encode(&mut answer).unwrap();
    answer.truncate(used);
    answer[2] = 0x80;
    answer[7] = copies;
    let (kind, value): (u8, Vec<u8>) = match question.family {
        Family::V4 => (1, vec![203, 0, 113, 7]),
        Family::V6 => (28, server_v6().octets().to_vec()),
    };
    let length = u8::try_from(value.len()).unwrap();
    for _ in 0..copies {
        answer.extend([0xC0, 12, 0, kind, 0, 1, 0, 0, 0, 60, 0, length]);
        answer.extend(&value);
    }
    answer
}

pub const fn server_v6() -> Ipv6Addr {
    Ipv6Addr::new(0x2001, 0xDB8, 0, 0, 0, 0, 0, 7)
}

impl Home {
    pub fn new(habits: Habits) -> Self {
        Self::with(Internet::start(PHONE, Dice(0x5EED), Moment(0)), habits)
    }

    pub fn after_start(habits: Habits) -> Self {
        let mut home = Self::new(habits);
        home.run_until(20_000);
        home.seen.clear();
        home
    }
}

impl<P: Phone> Home<P> {
    pub const fn with(phone: P, habits: Habits) -> Self {
        Self {
            phone,
            habits,
            now: 0,
            seen: Vec::new(),
            names: Vec::new(),
            received: Vec::new(),
            gives: PHONE_V4,
        }
    }

    pub fn give(&mut self, frame: &[u8]) {
        self.phone.take(frame, Moment(self.now));
        self.exchange();
    }

    pub fn exchange(&mut self) {
        let mut room = [0; LONGEST_FRAME];
        let mut steps = 0;
        while let Some(used) = self.phone.give(Moment(self.now), &mut room) {
            for answer in self.answers(&room[..used]) {
                self.phone.take(&answer, Moment(self.now));
            }
            steps += 1;
            assert!(steps < MOST_STEPS, "the phone never stops sending");
        }
        let wakes_at = self.phone.rests_until(Moment(self.now));
        assert!(
            wakes_at.is_none_or(|at| at.0 > self.now),
            "the phone never rests at {}",
            self.now
        );
    }

    pub fn run_until(&mut self, end: u64) {
        self.exchange();
        for _ in 0..MOST_STEPS {
            let Some(at) = self.phone.rests_until(Moment(self.now)) else {
                break;
            };
            if at.0 > end {
                break;
            }
            self.now = at.0;
            self.exchange();
        }
        self.now = end;
    }

    pub fn count(&self, is_wanted: impl Fn(&Seen) -> bool) -> usize {
        self.seen.iter().filter(|(_, seen)| is_wanted(seen)).count()
    }

    fn see(&mut self, seen: Seen) {
        self.seen.push((self.now, seen));
    }

    pub fn answers(&mut self, sent: &[u8]) -> Vec<Vec<u8>> {
        let frame = Frame::decode(sent).unwrap();
        assert_eq!(frame.from, PHONE);
        if frame.kind == Kind::Arp {
            return self.answer_arp(&arp::Packet::decode(frame.contents).unwrap());
        }
        if frame.kind == Kind::V4 && frame.contents[12..16] == [0; 4] {
            return self.answer_lease(Ipv4Addr::BROADCAST.into(), &frame.contents[28..]);
        }
        let packet = Packet::decode(frame.kind, frame.contents).unwrap();
        match packet.route.protocol {
            Protocol::IcmpV6 => self.answer_neighbor(&packet),
            Protocol::Udp => self.answer_datagram(&packet),
            Protocol::Tcp => self.answer_segment(&packet),
        }
    }

    fn answer_arp(&mut self, packet: &arp::Packet) -> Vec<Vec<u8>> {
        if packet.purpose != arp::Purpose::Ask {
            self.see(Seen::StationAnswered);
            return Vec::new();
        }
        self.see(Seen::StationAsked(packet.about.into()));
        if !self.habits.answers_about_stations {
            return Vec::new();
        }
        let answer = arp::Packet {
            purpose: arp::Purpose::Answer { to: PHONE },
            station: ROUTER,
            address: packet.about,
            about: packet.address,
        };
        vec![framed(PHONE, ROUTER, Kind::Arp, |room| answer.encode(room))]
    }

    fn answer_lease(&mut self, to: IpAddr, request: &[u8]) -> Vec<Vec<u8>> {
        let kind = request[242];
        self.see(Seen::LeaseAsked { kind, to });
        let answer = if kind == 1 {
            vectors::LEASE_OFFER
        } else {
            vectors::LEASE_AGREED
        };
        if self.habits.gives_addresses {
            vec![lease_answer_about(self.gives, answer, &request[4..8])]
        } else {
            Vec::new()
        }
    }

    fn answer_neighbor(&mut self, packet: &Packet<'_>) -> Vec<Vec<u8>> {
        let IpAddr::V6(from) = packet.route.from else {
            unreachable!();
        };
        match Message::decode(packet) {
            None => {
                self.see(Seen::RouterAsked);
                if self.habits.gives_addresses {
                    return vec![bytes(vectors::ROUTER)];
                }
            }
            Some(Message::Ask { about, .. }) if from.is_unspecified() => {
                self.see(Seen::AddressChecked(about));
                if self.habits.objects > 0 {
                    self.habits.objects -= 1;
                    let objection = Message::Answer {
                        about,
                        station: Some(ROUTER),
                        was_asked: false,
                    };
                    let everyone = "ff02::1".parse().unwrap();
                    return vec![framed(PHONE, ROUTER, Kind::V6, |room| {
                        objection.encode(about, everyone, room)
                    })];
                }
            }
            Some(Message::Ask { about, .. }) => {
                self.see(Seen::StationAsked(about.into()));
                if self.habits.answers_about_stations {
                    let answer = Message::Answer {
                        about,
                        station: Some(ROUTER),
                        was_asked: true,
                    };
                    return vec![framed(PHONE, ROUTER, Kind::V6, |room| {
                        answer.encode(about, from, room)
                    })];
                }
            }
            Some(Message::Answer { .. }) => self.see(Seen::StationAnswered),
            Some(Message::AskRouters { .. } | Message::Router(_)) => unreachable!(),
        }
        Vec::new()
    }

    fn answer_datagram(&mut self, packet: &Packet<'_>) -> Vec<Vec<u8>> {
        let datagram = Datagram::decode(packet).unwrap();
        let (phone, server) = (packet.route.from, packet.route.to);
        if datagram.ports.to == 67 {
            return self.answer_lease(server, datagram.contents);
        }
        assert_eq!(datagram.ports.to, 53);
        self.see(Seen::NameAsked {
            question: datagram.ports,
            server,
        });
        let asked = datagram.contents;
        let family = if asked[asked.len() - 3] == 1 {
            Family::V4
        } else {
            Family::V6
        };
        let question = Question {
            number: u16::from_be_bytes([asked[0], asked[1]]),
            name: Name::from_text("www.example.vn").unwrap(),
            family,
        };
        self.names.push((datagram.ports, server, question));
        if !self.habits.answers_names || self.habits.unanswered == Some(family) {
            return Vec::new();
        }
        let back = Ports {
            from: datagram.ports.to,
            to: datagram.ports.from,
        };
        vec![datagram_to_phone(
            server,
            phone,
            back,
            &name_answer_with(&question, self.habits.copies),
        )]
    }

    fn answer_segment(&mut self, packet: &Packet<'_>) -> Vec<Vec<u8>> {
        let segment = Segment::decode(packet).unwrap();
        self.see(Seen::Segment(segment.mark, segment.contents.len()));
        self.received.extend(segment.contents);
        let occupied = segment.contents.len()
            + usize::from(matches!(segment.mark, Mark::Start | Mark::Finish));
        let family = if packet.route.to.is_ipv4() {
            Family::V4
        } else {
            Family::V6
        };
        let is_silent = self.habits.silent_servers == Some(family);
        if occupied == 0 || segment.mark == Mark::Reset || is_silent {
            return Vec::new();
        }
        let mark = if self.habits.refuses == Some(family) {
            Mark::Reset
        } else {
            segment.mark
        };
        let sequence = segment.acknowledges.unwrap_or(7_000);
        let answer = Segment {
            ports: Ports {
                from: segment.ports.to,
                to: segment.ports.from,
            },
            sequence,
            acknowledges: Some(
                segment
                    .sequence
                    .wrapping_add(u32::try_from(occupied).unwrap()),
            ),
            mark,
            window: 30_000,
            most_in_segment: None,
            contents: segment.contents,
        };
        vec![segment_to_phone(
            packet.route.to,
            packet.route.from,
            &answer,
        )]
    }
}

pub fn router_message(seconds: u16) -> Vec<u8> {
    let mut frame = bytes(vectors::ROUTER);
    let before = u16::from_be_bytes([frame[60], frame[61]]);
    let sum = u16::from_be_bytes([frame[56], frame[57]]);
    frame[60..62].copy_from_slice(&seconds.to_be_bytes());
    let total = u32::from(sum) + u32::from(before) + u32::from(!seconds);
    let total = u16::try_from(total % 65_535).unwrap();
    frame[56..58].copy_from_slice(&total.to_be_bytes());
    frame
}
