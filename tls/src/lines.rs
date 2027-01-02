use crate::channel::{self, Channel, Failure, Trust};
use alloc::vec;
use alloc::vec::Vec;
use choscormobile_internet::connection;
use choscormobile_internet::internet::Reach;
use choscormobile_internet::lines::{self, MOST_LINES, MOST_LINES_OF_ONE, Problem, Wanted};
use choscormobile_internet::places::Ticket;
use choscormobile_internet::time::{Milliseconds, Moment};

pub const MOST_PLACES: usize = 8;
pub const LONGEST_OPENING: Milliseconds = 30_000;
pub const MOST_ROUNDS: usize = 4;
const PART_BYTES: usize = 16 << 10;

pub trait Network {
    fn open(&mut self, owner: u64, wanted: Wanted<'_>) -> Result<Ticket, Problem>;
    fn state(&mut self, owner: u64, line: Ticket) -> Option<lines::State>;
    fn write(&mut self, owner: u64, line: Ticket, bytes: &[u8]) -> Option<usize>;
    fn read(&mut self, owner: u64, line: Ticket, into: &mut [u8]) -> Option<connection::Read>;
    fn finish(&mut self, owner: u64, line: Ticket);
    fn close(&mut self, owner: u64, line: Ticket);
    fn close_all(&mut self, owner: u64);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Network(Problem),
    Encryption(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Opening,
    Open,
    Failed(Reason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    Bytes(usize),
    NothingYet,
    Finished,
    Failed(Reason),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Connecting,
    Greeting,
    Open,
    Over,
}

struct Line {
    place: usize,
    ticket: Ticket,
    on_network: Ticket,
    channel: Channel,
    stage: Stage,
    give_up_at: Moment,
    problem: Option<Problem>,
    wants_to_finish: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pass(pub u64);

#[derive(Clone, Copy)]
struct Allowed {
    reach: Reach,
    pass: Pass,
}

pub struct Lines<Net> {
    network: Net,
    trust: Trust,
    allowed: [Option<Allowed>; MOST_PLACES],
    has_news: [bool; MOST_PLACES],
    open: Vec<Line>,
    last_ticket: u32,
    part: Vec<u8>,
}

const fn owner_of(place: usize) -> u64 {
    place as u64 + 1
}

impl<Net: Network> Lines<Net> {
    pub fn new(mut network: Net, trust: Trust) -> Self {
        for place in 0..MOST_PLACES {
            network.close_all(owner_of(place));
        }
        Self {
            network,
            trust,
            allowed: [None; MOST_PLACES],
            has_news: [false; MOST_PLACES],
            open: Vec::new(),
            last_ticket: 0,
            part: vec![0; PART_BYTES],
        }
    }

    pub const fn network(&mut self) -> &mut Net {
        &mut self.network
    }

    pub fn allow(&mut self, place: usize, reach: Reach, pass: Pass) {
        self.forbid(place);
        if let Some(allowed) = self.allowed.get_mut(place) {
            *allowed = Some(Allowed { reach, pass });
        }
    }

    #[must_use]
    pub fn pass(&self, place: usize) -> Option<Pass> {
        let allowed = self.allowed.get(place).copied().flatten();
        allowed.map(|allowed| allowed.pass)
    }

    #[must_use]
    pub fn is_allowed(&self, place: usize, pass: Pass) -> bool {
        self.pass(place) == Some(pass)
    }

    pub fn forbid(&mut self, place: usize) {
        if let Some(allowed) = self.allowed.get_mut(place) {
            *allowed = None;
            self.close_all(place);
        }
    }

    pub fn open(
        &mut self,
        place: usize,
        host: &str,
        port: u16,
        now: Moment,
    ) -> Result<Ticket, Problem> {
        let allowed = self.allowed.get(place).copied().flatten();
        let Allowed { reach, .. } = allowed.ok_or(Problem::NotAllowed)?;
        let of_place = self.open.iter().filter(|line| line.place == place);
        if of_place.count() >= MOST_LINES_OF_ONE || self.open.len() >= MOST_LINES {
            return Err(Problem::TooMany);
        }
        let channel = Channel::open(&self.trust, host).ok_or(Problem::NoSuchName)?;
        let wanted = Wanted { host, port, reach };
        for line in self.open.iter_mut().filter(|line| line.place == place) {
            line.end_if_forgotten(&mut self.network);
        }
        let on_network = self.network.open(owner_of(place), wanted)?;
        self.last_ticket = self.last_ticket.wrapping_add(1);
        let ticket = Ticket(self.last_ticket);
        self.open.push(Line {
            place,
            ticket,
            on_network,
            channel,
            stage: Stage::Connecting,
            give_up_at: now.after(LONGEST_OPENING),
            problem: None,
            wants_to_finish: false,
        });
        Ok(ticket)
    }

    #[must_use]
    pub fn state(&self, place: usize, ticket: Ticket) -> Option<State> {
        let line = &self.open[self.find(place, ticket)?];
        Some(line.failure().map_or_else(
            || {
                if line.channel.is_open() {
                    State::Open
                } else {
                    State::Opening
                }
            },
            State::Failed,
        ))
    }

    pub fn write(&mut self, place: usize, ticket: Ticket, bytes: &[u8]) -> Option<usize> {
        let index = self.find(place, ticket)?;
        let taken = self.open[index].channel.write(bytes);
        self.open[index].go_on(&mut self.network, &mut self.part);
        Some(taken)
    }

    pub fn read(&mut self, place: usize, ticket: Ticket, into: &mut [u8]) -> Option<Read> {
        let index = self.find(place, ticket)?;
        let line = &mut self.open[index];
        let read = match line.channel.read(into) {
            channel::Read::Bytes(count) => Read::Bytes(count),
            channel::Read::Finished => Read::Finished,
            channel::Read::Failed(failure) => Read::Failed(Reason::Encryption(failure)),
            channel::Read::NothingYet => line.failure().map_or(Read::NothingYet, Read::Failed),
        };
        line.go_on(&mut self.network, &mut self.part);
        Some(read)
    }

    pub fn finish(&mut self, place: usize, ticket: Ticket) {
        if let Some(index) = self.find(place, ticket) {
            let line = &mut self.open[index];
            line.channel.finish();
            line.wants_to_finish = true;
            line.go_on(&mut self.network, &mut self.part);
        }
    }

    pub fn close(&mut self, place: usize, ticket: Ticket) {
        if let Some(index) = self.find(place, ticket) {
            let line = self.open.swap_remove(index);
            line.leave(&mut self.network);
        }
    }

    pub fn close_all(&mut self, place: usize) {
        self.open.retain(|line| line.place != place);
        self.network.close_all(owner_of(place));
        if let Some(has_news) = self.has_news.get_mut(place) {
            *has_news = false;
        }
    }

    pub fn work(&mut self, now: Moment) -> bool {
        let mut has_more = false;
        for line in &mut self.open {
            let before = line.stage;
            let mut moved = false;
            for _ in 0..MOST_ROUNDS {
                let goes_on = line.go_on(&mut self.network, &mut self.part);
                moved |= goes_on;
                if !goes_on {
                    break;
                }
            }
            line.look_at_clock(&mut self.network, now);
            has_more |= moved && line.stage != Stage::Over;
            self.has_news[line.place] |= moved || before != line.stage;
        }
        has_more
    }

    #[must_use]
    pub fn wakes_at(&self) -> Option<Moment> {
        let opening = self.open.iter().filter(|line| line.is_opening());
        opening.map(|line| line.give_up_at).min()
    }

    pub fn take_news(&mut self, place: usize) -> bool {
        self.has_news.get_mut(place).is_some_and(core::mem::take)
    }

    fn find(&self, place: usize, ticket: Ticket) -> Option<usize> {
        let is_it = |line: &Line| line.place == place && line.ticket == ticket;
        self.open.iter().position(is_it)
    }
}

impl Line {
    fn failure(&self) -> Option<Reason> {
        let problem = self.problem.map(Reason::Network);
        problem.or_else(|| self.channel.failure().map(Reason::Encryption))
    }

    const fn is_opening(&self) -> bool {
        matches!(self.stage, Stage::Connecting | Stage::Greeting)
    }

    fn leave(&self, network: &mut impl Network) {
        if self.stage != Stage::Over {
            network.close(owner_of(self.place), self.on_network);
        }
    }

    fn end(&mut self, network: &mut impl Network) {
        self.leave(network);
        self.stage = Stage::Over;
    }

    fn end_if_forgotten(&mut self, network: &mut impl Network) {
        let mut is_known = || {
            network
                .state(owner_of(self.place), self.on_network)
                .is_some()
        };
        if self.stage != Stage::Over && !is_known() {
            self.channel.network_ended();
            self.stage = Stage::Over;
        }
    }

    fn look_at_clock(&mut self, network: &mut impl Network, now: Moment) {
        if self.is_opening() && now >= self.give_up_at {
            self.problem = Some(Problem::NoAnswer);
            self.end(network);
        }
    }

    fn go_on(&mut self, network: &mut impl Network, part: &mut [u8]) -> bool {
        let owner = owner_of(self.place);
        match self.stage {
            Stage::Over => return false,
            Stage::Connecting => match network.state(owner, self.on_network) {
                Some(lines::State::Opening) => return false,
                Some(lines::State::Failed(problem)) => {
                    self.problem = Some(problem);
                    self.end(network);
                    return false;
                }
                Some(lines::State::Open | lines::State::Ended(_)) | None => {
                    self.stage = Stage::Greeting;
                }
            },
            Stage::Greeting | Stage::Open => {}
        }
        let sent = self.send(network);
        let received = self.receive(network, part);
        if self.stage == Stage::Greeting && self.channel.is_open() {
            self.stage = Stage::Open;
        }
        if self.channel.failure().is_some() {
            self.end(network);
        }
        sent || received
    }

    fn send(&mut self, network: &mut impl Network) -> bool {
        let owner = owner_of(self.place);
        let waiting = self.channel.to_send();
        let count = match waiting {
            [] => 0,
            _ => network
                .write(owner, self.on_network, waiting)
                .unwrap_or_default(),
        };
        self.channel.sent(count);
        if self.wants_to_finish && self.channel.to_send().is_empty() {
            self.wants_to_finish = false;
            network.finish(owner, self.on_network);
        }
        count > 0
    }

    fn receive(&mut self, network: &mut impl Network, part: &mut [u8]) -> bool {
        let room = self.channel.room_to_receive().min(part.len());
        if room == 0 {
            return false;
        }
        match network.read(owner_of(self.place), self.on_network, &mut part[..room]) {
            Some(connection::Read::Bytes(count)) => {
                self.channel.receive(&part[..count]);
                count > 0
            }
            Some(connection::Read::NothingYet) => false,
            Some(connection::Read::Finished | connection::Read::Ended(_)) | None => {
                self.channel.network_ended();
                false
            }
        }
    }
}
