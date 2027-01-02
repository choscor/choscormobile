use choscormobile_internet::connection::{Connection, End, LARGEST_SEGMENT_V4, Phase, Read};
use choscormobile_internet::ethernet::Kind;
use choscormobile_internet::ip::{Packet, Protocol, Route};
use choscormobile_internet::tcp::{Mark, Segment};
use choscormobile_internet::time::Moment;
use choscormobile_internet::udp::Ports;
use std::collections::BTreeMap;

pub const PORTS: Ports = Ports {
    from: 50_000,
    to: 443,
};
const TRAVEL: u64 = 20;
const LATE: u64 = 170;
const MOST_STEPS: usize = 200_000;
const SERVER_TIMEOUT: u64 = 700;
const MOST_UNANSWERED: usize = 8;
const WIRE_BYTES: usize = 1500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Arrives,
    IsLost,
    ArrivesTwice,
    ArrivesLate,
}

pub const FATES: [Fate; 4] = [
    Fate::Arrives,
    Fate::IsLost,
    Fate::ArrivesTwice,
    Fate::ArrivesLate,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Phone,
    Server,
}

pub fn route(from: Side) -> Route {
    let phone = [10, 0, 2, 15].into();
    let server = [10, 0, 2, 2].into();
    let (from, to) = if from == Side::Phone {
        (phone, server)
    } else {
        (server, phone)
    };
    Route {
        from,
        to,
        protocol: Protocol::Tcp,
        hops: 64,
    }
}

pub fn from_server(sequence: u32, acknowledges: u32, mark: Mark) -> Segment<'static> {
    Segment {
        ports: Ports {
            from: PORTS.to,
            to: PORTS.from,
        },
        sequence,
        acknowledges: Some(acknowledges),
        mark,
        window: 20_000,
        most_in_segment: (mark == Mark::Start).then_some(1000),
        contents: &[],
    }
}

#[derive(Clone, Copy)]
pub struct Habits {
    pub room: usize,
    pub reads_every: u64,
    pub finishes_first: bool,
    pub segment: usize,
}

impl Default for Habits {
    fn default() -> Self {
        Self {
            room: 20_000,
            reads_every: 0,
            finishes_first: false,
            segment: 1000,
        }
    }
}

pub struct Server {
    pub start: u32,
    pub received: Vec<u8>,
    pub to_send: Vec<u8>,
    habits: Habits,
    unread: usize,
    first_of_phone: Option<u32>,
    answered: usize,
    sent: usize,
    phone_window: usize,
    phone_finished: bool,
    resend_at: Option<u64>,
    owes_answer: bool,
    has_room_at: Option<u64>,
    early: BTreeMap<usize, u8>,
    finish_at: Option<usize>,
}

impl Server {
    pub const fn new(start: u32, to_send: Vec<u8>, habits: Habits) -> Self {
        Self {
            start,
            received: Vec::new(),
            to_send,
            habits,
            unread: 0,
            first_of_phone: None,
            answered: 0,
            sent: 0,
            phone_window: 0,
            phone_finished: false,
            resend_at: None,
            owes_answer: false,
            has_room_at: None,
            early: BTreeMap::new(),
            finish_at: None,
        }
    }

    pub const fn is_finished(&self) -> bool {
        self.phone_finished && self.answered == self.to_send.len() + 2
    }

    fn receive(&mut self, segment: &Segment<'_>, now: u64) {
        assert_eq!(segment.ports, PORTS);
        assert_ne!(segment.mark, Mark::Reset, "the phone gave up");
        if segment.mark == Mark::Start {
            self.first_of_phone = Some(segment.sequence.wrapping_add(1));
            if self.answered == 0 {
                self.sent = 0;
                self.resend_at = None;
            }
            return;
        }
        let Some(first) = self.first_of_phone else {
            return;
        };
        let place = segment.sequence.wrapping_sub(first) as usize;
        let free = self.habits.room - self.unread;
        let end = self.received.len() + free;
        for (place, octet) in (place..end).zip(segment.contents) {
            self.early.insert(place, *octet);
        }
        if segment.mark == Mark::Finish {
            self.finish_at = Some(place + segment.contents.len());
        }
        let before = self.received.len();
        while let Some(octet) = self.early.remove(&self.received.len()) {
            self.received.push(octet);
        }
        self.phone_finished |= self.finish_at == Some(self.received.len());
        let kept = self.received.len() - before;
        if self.habits.reads_every > 0 && kept > 0 {
            self.unread += kept;
            self.has_room_at
                .get_or_insert(now + self.habits.reads_every);
        }
        self.owes_answer |= !segment.contents.is_empty() || segment.mark == Mark::Finish;
        let answered = segment.acknowledges.unwrap().wrapping_sub(self.start) as usize;
        assert!(answered <= self.to_send.len() + 2);
        self.phone_window = segment.window.into();
        if answered > self.answered {
            self.answered = answered;
            self.sent = self.sent.max(answered);
            self.resend_at = (self.sent > answered).then_some(now + SERVER_TIMEOUT);
        }
    }

    fn next(&mut self, now: u64) -> Option<(usize, usize, Mark)> {
        self.first_of_phone?;
        if self.has_room_at.is_some_and(|at| at <= now) {
            self.has_room_at = None;
            self.owes_answer |= self.habits.room - self.unread < 2 * self.habits.segment;
            self.unread = 0;
        }
        if self.resend_at.is_some_and(|at| at <= now) {
            self.sent = self.answered;
            self.resend_at = None;
        }
        if self.sent == 0 {
            self.sent = 1;
            self.resend_at = Some(now + SERVER_TIMEOUT);
            return Some((0, 0, Mark::Start));
        }
        if self.answered == 0 {
            return None;
        }
        let in_flight = self.sent - self.answered;
        let place = self.sent - 1;
        let end = self.to_send.len();
        if place < end && in_flight < MOST_UNANSWERED * self.habits.segment {
            let free = self.phone_window.saturating_sub(in_flight);
            let count = self
                .habits
                .segment
                .min(end - place)
                .min(free.max(usize::from(in_flight == 0)));
            if count > 0 {
                self.sent += count;
                self.resend_at.get_or_insert(now + SERVER_TIMEOUT);
                return Some((place + 1, count, Mark::Nothing));
            }
        }
        if place == end && (self.habits.finishes_first || self.phone_finished) {
            self.sent += 1;
            self.resend_at.get_or_insert(now + SERVER_TIMEOUT);
            return Some((place + 1, 0, Mark::Finish));
        }
        core::mem::take(&mut self.owes_answer).then_some((self.sent, 0, Mark::Nothing))
    }

    fn segment(&self, (place, count, mark): (usize, usize, Mark)) -> Segment<'_> {
        let taken = self.received.len() + usize::from(self.phone_finished);
        let taken = u32::try_from(taken).unwrap();
        let acknowledges = self.first_of_phone.unwrap().wrapping_add(taken);
        let sequence = self.start.wrapping_add(u32::try_from(place).unwrap());
        let contents = match place.checked_sub(1) {
            Some(first) if count > 0 => &self.to_send[first..first + count],
            _ => &[],
        };
        Segment {
            window: u16::try_from(self.habits.room - self.unread).unwrap(),
            contents,
            ..from_server(sequence, acknowledges, mark)
        }
    }

    fn wakes_at(&self) -> Option<u64> {
        [self.resend_at, self.has_room_at]
            .into_iter()
            .flatten()
            .min()
    }
}

pub struct World<Decide: FnMut(Side, usize) -> Fate> {
    pub phone: Connection,
    pub server: Server,
    pub to_write: Vec<u8>,
    pub read: Vec<u8>,
    pub now: u64,
    pub sent: usize,
    pub reads_per_step: usize,
    decide: Decide,
    written: usize,
    on_the_way: BTreeMap<(u64, usize), (Side, Vec<u8>)>,
}

impl<Decide: FnMut(Side, usize) -> Fate> World<Decide> {
    pub const fn new(phone: Connection, server: Server, to_write: Vec<u8>, decide: Decide) -> Self {
        Self {
            phone,
            server,
            to_write,
            read: Vec::new(),
            now: 0,
            sent: 0,
            reads_per_step: 64 << 10,
            decide,
            written: 0,
            on_the_way: BTreeMap::new(),
        }
    }

    fn put(&mut self, from: Side, wire: Vec<u8>) {
        let fate = (self.decide)(from, self.sent);
        self.sent += 1;
        let number = self.sent * 2;
        let soon = self.now + TRAVEL;
        match fate {
            Fate::IsLost => {}
            Fate::Arrives => {
                self.on_the_way.insert((soon, number), (from, wire));
            }
            Fate::ArrivesTwice => {
                self.on_the_way.insert((soon, number), (from, wire.clone()));
                self.on_the_way.insert((soon, number + 1), (from, wire));
            }
            Fate::ArrivesLate => {
                self.on_the_way.insert((soon + LATE, number), (from, wire));
            }
        }
    }

    fn use_phone(&mut self) {
        self.written += self.phone.write(&self.to_write[self.written..]);
        if self.written == self.to_write.len() {
            self.phone.finish();
        }
        let mut room = vec![0; self.reads_per_step];
        if let Read::Bytes(count) = self.phone.read(&mut room, Moment(self.now)) {
            self.read.extend(&room[..count]);
        }
    }

    pub fn step(&mut self) -> bool {
        self.use_phone();
        let mut room = [0; LARGEST_SEGMENT_V4 as usize];
        let mut wire = [0; WIRE_BYTES];
        while let Some(segment) = self.phone.next_segment(Moment(self.now), &mut room) {
            let used = segment.encode(route(Side::Phone), &mut wire).unwrap();
            self.put(Side::Phone, wire[..used].to_vec());
        }
        while let Some(chosen) = self.server.next(self.now) {
            let segment = self.server.segment(chosen);
            let used = segment.encode(route(Side::Server), &mut wire).unwrap();
            self.put(Side::Server, wire[..used].to_vec());
        }
        let next = [
            self.on_the_way.keys().next().map(|(at, _)| *at),
            self.phone.wakes_at(Moment(self.now)).map(|at| at.0),
            self.server.wakes_at(),
        ];
        let Some(next) = next.into_iter().flatten().min() else {
            return false;
        };
        self.now = self.now.max(next);
        if let Some(entry) = self.on_the_way.first_entry()
            && entry.key().0 <= self.now
        {
            let (from, wire) = entry.remove();
            let packet = Packet::decode(Kind::V4, &wire).unwrap();
            let segment = Segment::decode(&packet).unwrap();
            if from == Side::Phone {
                self.server.receive(&segment, self.now);
            } else {
                self.phone.receive(&segment, Moment(self.now));
            }
        }
        true
    }

    pub fn run(&mut self) {
        for _ in 0..MOST_STEPS {
            if matches!(self.phone.phase(), Phase::Ended(_)) || !self.step() {
                let mut before = usize::MAX;
                while before != self.read.len() {
                    before = self.read.len();
                    self.use_phone();
                }
                return;
            }
        }
        panic!("the connection never ended");
    }

    pub fn check_everything_arrived(&self) {
        assert!(
            self.server.received == self.to_write,
            "the server misses something"
        );
        assert!(
            self.read == self.server.to_send,
            "the phone misses something"
        );
        assert_eq!(self.phone.phase(), Phase::Ended(End::Finished));
        assert!(self.server.is_finished());
    }
}
