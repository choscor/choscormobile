use crate::connection::{Connection, End, Phase};
use crate::dns::{Answer, Family};
use crate::ethernet::Station;
use crate::internet::{Addresses, Internet, Reach, Refused, Target};
use crate::name::Name;
use crate::places::{Places, Ticket};
use crate::random::Random;
use crate::time::{Milliseconds, Moment, earliest};
use alloc::vec::Vec;
use core::net::IpAddr;

pub const MOST_LINES: usize = 24;
pub const MOST_LINES_OF_ONE: usize = 6;

const MOST_TRIES_AT_ONCE: usize = 2;
const WAIT_FOR_BETTER_ADDRESS: Milliseconds = 50;
const WAIT_BEFORE_ANOTHER_TRY: Milliseconds = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Problem {
    NoSuchName,
    NoNameServer,
    NoNetwork,
    NotAllowed,
    TooMany,
    NoAnswer,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Opening,
    Open,
    Failed(Problem),
    Ended(End),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted<'a> {
    pub host: &'a str,
    pub port: u16,
    pub reach: Reach,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Told {
    state: State,
    can_read: bool,
    can_write: bool,
}

struct Search {
    port: u16,
    reach: Reach,
    questions: [Option<Ticket>; 2],
    found: [Vec<IpAddr>; 2],
    tries: Vec<Ticket>,
    last_was_v6: bool,
    next_try_at: Option<Moment>,
    problem: Problem,
}

enum Stage {
    Searching(Search),
    Connected(Ticket),
    Failed(Problem),
}

struct Line {
    stage: Stage,
    told: Told,
}

pub struct Lines<Chance> {
    internet: Internet<Chance>,
    open: Places<Line>,
    last_told: Option<Addresses>,
}

impl<Chance: Random> Lines<Chance> {
    #[must_use]
    pub fn start(station: Station, random: Chance, now: Moment) -> Self {
        Self {
            internet: Internet::start(station, random, now),
            open: Places::new(MOST_LINES),
            last_told: None,
        }
    }

    #[must_use]
    pub fn addresses(&self, now: Moment) -> Addresses {
        self.internet.addresses(now)
    }

    pub fn open(&mut self, owner: u64, wanted: Wanted<'_>, now: Moment) -> Result<Ticket, Problem> {
        if self.open.count(owner) >= MOST_LINES_OF_ONE {
            return Err(Problem::TooMany);
        }
        let mut search = Search::new(wanted);
        if let Ok(address) = wanted.host.parse::<IpAddr>() {
            search.found[usize::from(address.is_ipv4())].push(address);
            search.next_try_at = Some(now);
        } else {
            let name = Name::from_text(wanted.host).ok_or(Problem::NoSuchName)?;
            search.ask(&mut self.internet, owner, name, now)?;
        }
        let line = Line {
            stage: Stage::Searching(search),
            told: Told {
                state: State::Opening,
                can_read: false,
                can_write: false,
            },
        };
        self.open.put(owner, line).ok_or(Problem::TooMany)
    }

    pub fn state(&mut self, owner: u64, ticket: Ticket) -> Option<State> {
        let line = self.open.find(owner, ticket)?.as_ref()?;
        Some(line.value.now(owner, &mut self.internet).state)
    }

    pub fn connection(&mut self, owner: u64, ticket: Ticket) -> Option<&mut Connection> {
        let line = self.open.find(owner, ticket)?.as_ref()?;
        match line.value.stage {
            Stage::Connected(ticket) => self.internet.connection(owner, ticket),
            Stage::Searching(_) | Stage::Failed(_) => None,
        }
    }

    pub fn close(&mut self, owner: u64, ticket: Ticket) {
        let Some(place) = self.open.find(owner, ticket) else {
            return;
        };
        match place.take().map(|line| line.value.stage) {
            Some(Stage::Searching(mut search)) => search.stop(&mut self.internet, owner),
            Some(Stage::Connected(ticket)) => self.internet.leave(owner, ticket),
            Some(Stage::Failed(_)) | None => {}
        }
    }

    pub fn close_all(&mut self, owner: u64) {
        for place in &mut self.open.all {
            place.take_if(|line| line.owner == Some(owner));
        }
        self.internet.leave_all(owner);
    }

    #[must_use]
    pub fn wakes_at(&self, now: Moment) -> Option<Moment> {
        let searches = self.open.values().map(|line| match &line.stage {
            Stage::Searching(search) => search.wakes_at(),
            Stage::Connected(_) | Stage::Failed(_) => None,
        });
        earliest(searches.chain([self.internet.wakes_at(now)]))
    }

    pub fn receive(&mut self, frame: &[u8], now: Moment) {
        self.internet.receive(frame, now);
    }

    pub fn next_frame(&mut self, now: Moment, room: &mut [u8]) -> Option<usize> {
        loop {
            self.search(now);
            let sent = self.internet.next_frame(now, room);
            if sent.is_some() || !self.search(now) {
                return sent;
            }
        }
    }

    pub fn has_news(&mut self, now: Moment) -> bool {
        let addresses = Some(self.addresses(now));
        let mut has_news = addresses != self.last_told;
        self.last_told = addresses;
        for place in self.open.all.iter_mut().flatten() {
            let Some(owner) = place.owner else {
                continue;
            };
            let line = &mut place.value;
            let now = line.now(owner, &mut self.internet);
            has_news |= now.state != line.told.state
                || (now.can_read && !line.told.can_read)
                || (now.can_write && !line.told.can_write);
            line.told = now;
        }
        has_news
    }

    fn search(&mut self, now: Moment) -> bool {
        let mut has_changed = false;
        for place in self.open.all.iter_mut().flatten() {
            let (Some(owner), Stage::Searching(search)) = (place.owner, &mut place.value.stage)
            else {
                continue;
            };
            has_changed |= search.go_on(&mut self.internet, owner, now);
            if let Some(stage) = search.outcome(&mut self.internet, owner) {
                search.stop(&mut self.internet, owner);
                place.value.stage = stage;
                has_changed = true;
            }
        }
        has_changed
    }
}

impl Line {
    fn now<Chance: Random>(&self, owner: u64, internet: &mut Internet<Chance>) -> Told {
        let state = match self.stage {
            Stage::Searching(_) => State::Opening,
            Stage::Failed(problem) => State::Failed(problem),
            Stage::Connected(ticket) => {
                let Some(connection) = internet.connection(owner, ticket) else {
                    return Told::only(State::Ended(End::Lost));
                };
                return Told {
                    state: match connection.phase() {
                        Phase::Starting => State::Opening,
                        Phase::Open => State::Open,
                        Phase::Ended(end) => State::Ended(end),
                    },
                    can_read: connection.has_something_to_read(),
                    can_write: connection.room_to_write() > 0,
                };
            }
        };
        Told::only(state)
    }
}

impl Told {
    const fn only(state: State) -> Self {
        Self {
            state,
            can_read: false,
            can_write: false,
        }
    }
}

impl Search {
    const fn new(wanted: Wanted<'_>) -> Self {
        Self {
            port: wanted.port,
            reach: wanted.reach,
            questions: [None; 2],
            found: [Vec::new(), Vec::new()],
            tries: Vec::new(),
            last_was_v6: false,
            next_try_at: None,
            problem: Problem::NoSuchName,
        }
    }

    fn ask<Chance: Random>(
        &mut self,
        internet: &mut Internet<Chance>,
        owner: u64,
        name: Name,
        now: Moment,
    ) -> Result<(), Problem> {
        let Addresses { v4, v6 } = internet.addresses(now);
        let families = [
            v6.is_some().then_some(Family::V6),
            v4.is_some().then_some(Family::V4),
        ];
        let mut refused = Refused::NoNetwork;
        for (question, family) in self.questions.iter_mut().zip(families) {
            let Some(family) = family else {
                continue;
            };
            match internet.look_up(owner, name, family, now) {
                Ok(ticket) => *question = Some(ticket),
                Err(why) => refused = why,
            }
        }
        if self.questions == [None; 2] {
            return Err(refused.into());
        }
        Ok(())
    }

    fn go_on<Chance: Random>(
        &mut self,
        internet: &mut Internet<Chance>,
        owner: u64,
        now: Moment,
    ) -> bool {
        let mut has_changed = self.take_answers(internet, owner, now);
        has_changed |= self.drop_ended_tries(internet, owner, now);
        let can_try = self.tries.len() < MOST_TRIES_AT_ONCE;
        if !can_try || self.next_try_at.is_none_or(|at| at > now) {
            return has_changed;
        }
        self.next_try_at = None;
        while let Some(address) = self.next_address() {
            let target = Target {
                address,
                port: self.port,
                reach: self.reach,
            };
            match internet.connect(owner, target, now) {
                Ok(ticket) => self.tries.push(ticket),
                Err(Refused::TooMany) => self.found[usize::from(address.is_ipv4())].push(address),
                Err(refused) => {
                    self.problem = self.problem.max(refused.into());
                    continue;
                }
            }
            self.next_try_at = Some(now.after(WAIT_BEFORE_ANOTHER_TRY));
            break;
        }
        true
    }

    fn take_answers<Chance: Random>(
        &mut self,
        internet: &mut Internet<Chance>,
        owner: u64,
        now: Moment,
    ) -> bool {
        let mut has_changed = false;
        for (question, found) in self.questions.iter_mut().zip(&mut self.found) {
            let Some(answer) = question.and_then(|question| internet.take_answer(owner, question))
            else {
                continue;
            };
            *question = None;
            has_changed = true;
            match answer {
                Answer::Found(answer) => {
                    found.extend(answer.addresses.into_iter().flatten());
                    found.reverse();
                }
                Answer::NoAddress | Answer::NoSuchName => {}
                Answer::ServerFailed => self.problem = self.problem.max(Problem::NoNameServer),
            }
        }
        if has_changed && self.tries.is_empty() {
            let [v6, _] = self.questions;
            let wait = if v6.is_some() {
                WAIT_FOR_BETTER_ADDRESS
            } else {
                0
            };
            self.next_try_at = Some(now.after(wait));
        } else if has_changed {
            self.next_try_at.get_or_insert(now);
        }
        has_changed
    }

    fn drop_ended_tries<Chance: Random>(
        &mut self,
        internet: &mut Internet<Chance>,
        owner: u64,
        now: Moment,
    ) -> bool {
        let before = self.tries.len();
        self.tries.retain(|ticket| {
            let phase = internet.connection(owner, *ticket).map(|open| open.phase());
            let problem = match phase {
                Some(Phase::Starting | Phase::Open) => return true,
                Some(Phase::Ended(End::Refused | End::Reset)) => Problem::Refused,
                Some(Phase::Ended(End::Abandoned)) => Problem::NoNetwork,
                Some(Phase::Ended(_)) | None => Problem::NoAnswer,
            };
            self.problem = self.problem.max(problem);
            internet.leave(owner, *ticket);
            false
        });
        let has_ended = self.tries.len() < before;
        if has_ended {
            self.next_try_at = Some(now);
        }
        has_ended
    }

    fn next_address(&mut self) -> Option<IpAddr> {
        let [v6, v4] = &mut self.found;
        let (first, second) = if self.last_was_v6 { (v4, v6) } else { (v6, v4) };
        let address = first.pop().or_else(|| second.pop())?;
        self.last_was_v6 = address.is_ipv6();
        Some(address)
    }

    fn outcome<Chance: Random>(
        &mut self,
        internet: &mut Internet<Chance>,
        owner: u64,
    ) -> Option<Stage> {
        let is_open = |ticket: &Ticket| {
            let connection = internet.connection(owner, *ticket);
            connection.is_some_and(|open| open.phase() == Phase::Open)
        };
        if let Some(first) = self.tries.iter().position(is_open) {
            return Some(Stage::Connected(self.tries.swap_remove(first)));
        }
        let is_over = self.questions == [None; 2]
            && self.tries.is_empty()
            && self.found.iter().all(Vec::is_empty);
        is_over.then_some(Stage::Failed(self.problem))
    }

    fn stop<Chance: Random>(&mut self, internet: &mut Internet<Chance>, owner: u64) {
        for ticket in self.questions.iter_mut().filter_map(Option::take) {
            internet.forget(owner, ticket);
        }
        for ticket in self.tries.drain(..) {
            internet.leave(owner, ticket);
        }
    }

    fn wakes_at(&self) -> Option<Moment> {
        let can_try = self.tries.len() < MOST_TRIES_AT_ONCE;
        let has_more = self.found.iter().any(|found| !found.is_empty());
        self.next_try_at.filter(|_| can_try && has_more)
    }
}

impl From<Refused> for Problem {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::NoNetwork => Self::NoNetwork,
            Refused::TooMany => Self::TooMany,
            Refused::NotAllowed => Self::NotAllowed,
        }
    }
}
