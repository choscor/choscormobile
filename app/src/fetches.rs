use alloc::string::{String, ToString as _};
use alloc::vec;
use alloc::vec::Vec;
use core::mem::take;

use choscormobile_web::{
    Address, Answer, Fetch, Method, Next, Problem, Question, Refused, is_tracker,
};

use crate::{App, AppError, Request};

pub const LONGEST_SILENCE: u64 = 60_000;
const PAGE: &str = "browse";
const PART: &str = "browse part";
const PART_BYTES: usize = 16 << 10;
const MOST_PARTS_AT_ONCE: usize = 8;
const MOST_HELD_BYTES: usize = 8 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Allowed,
    Refused,
    Undecided,
    NotNow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    NotAllowed,
    NoNetwork,
    NoSuchName,
    NoAnswer,
    TooMany,
    NotTrusted,
    NotEncrypted,
    BadRequest,
    Damaged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Received {
    Bytes(usize),
    NothingYet,
    Finished,
    Failed(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line(pub u32);

pub trait Internet {
    fn access(&mut self, asks_person: bool) -> Access;
    fn open(&mut self, host: &str, port: u16) -> Result<Line, Failure>;
    fn write(&mut self, line: Line, bytes: &[u8]) -> usize;
    fn read(&mut self, line: Line, into: &mut [u8]) -> Received;
    fn close(&mut self, line: Line);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Permission {
    #[default]
    Unknown,
    Asked,
    Returned,
    Waiting,
    Given,
}

struct Running {
    number: u32,
    fetch: Fetch,
    line: Option<Line>,
    was_sent_away: bool,
    heard_at: u64,
}

#[derive(Default)]
pub struct Fetches {
    permission: Permission,
    running: Vec<Running>,
    failed: Vec<(u32, Failure)>,
}

type Ended = (u32, Result<Answer, Failure>);

enum Step {
    Waits,
    Moved,
    SentAway,
    Ends(Result<Answer, Failure>),
}

impl Failure {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::NotAllowed => "notAllowed",
            Self::NoNetwork | Self::TooMany => "noNetwork",
            Self::NoSuchName => "noSuchName",
            Self::NoAnswer => "noAnswer",
            Self::NotTrusted => "notTrusted",
            Self::NotEncrypted => "notEncrypted",
            Self::BadRequest => "badRequest",
            Self::Damaged => "damaged",
        }
    }
}

impl From<Problem> for Failure {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::MovedToOpenAddress => Self::NotEncrypted,
            Problem::Damaged(_) | Problem::MovedTooOften => Self::Damaged,
        }
    }
}

fn take_part<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (length, after) = rest.split_first_chunk()?;
    let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
    let (part, after) = after.split_at_checked(length)?;
    *rest = after;
    Some(part)
}

fn take_text(rest: &mut &[u8]) -> Option<String> {
    String::from_utf8(take_part(rest)?.to_vec()).ok()
}

impl Request {
    #[must_use]
    pub fn is_fetch(&self) -> bool {
        self.kind == "fetch"
    }

    fn fetch(&self) -> Result<Fetch, Failure> {
        let address = Address::read(&self.text).map_err(|refused| match refused {
            Refused::NotEncrypted => Failure::NotEncrypted,
            Refused::Malformed => Failure::BadRequest,
        })?;
        if self.is_part_of_page() && is_tracker(address.host()) {
            return Err(Failure::NoSuchName);
        }
        let question = self.question().ok_or(Failure::BadRequest)?;
        Ok(Fetch::new(address, question))
    }

    fn is_part_of_page(&self) -> bool {
        let mut rest = self.data.as_slice();
        let purpose = (0..3).filter_map(|_| take_part(&mut rest)).nth(2);
        purpose == Some(PART.as_bytes())
    }

    fn question(&self) -> Option<Question> {
        let mut rest = self.data.as_slice();
        let method = Method::from_name(&take_text(&mut rest)?)?;
        let body = take_part(&mut rest)?.to_vec();
        let purpose = take_text(&mut rest)?;
        let mut fields = Vec::new();
        while !rest.is_empty() {
            fields.push((take_text(&mut rest)?, take_text(&mut rest)?));
        }
        let question = Question::new(method, fields, body).ok()?;
        Some(if matches!(purpose.as_str(), PAGE | PART) {
            question.browsing()
        } else {
            question
        })
    }
}

impl Running {
    fn step(&mut self, internet: &mut impl Internet, part: &mut [u8]) -> Step {
        let line = if let Some(line) = self.line {
            line
        } else {
            let address = self.fetch.address();
            match internet.open(address.host(), address.port()) {
                Ok(line) => *self.line.insert(line),
                Err(Failure::TooMany) => return Step::Waits,
                Err(Failure::NotAllowed) if !self.was_sent_away => return Step::SentAway,
                Err(failure) => return Step::Ends(Err(failure)),
            }
        };
        let waiting = self.fetch.to_send();
        let sent = if waiting.is_empty() {
            0
        } else {
            internet.write(line, waiting)
        };
        self.fetch.sent(sent);
        let next = match internet.read(line, part) {
            Received::NothingYet if sent == 0 => return Step::Waits,
            Received::NothingYet => return Step::Moved,
            Received::Failed(Failure::NotAllowed) => return Step::Ends(Err(Failure::NoNetwork)),
            Received::Failed(failure) => return Step::Ends(Err(failure)),
            Received::Bytes(count) => self.fetch.receive(&part[..count]),
            Received::Finished => self.fetch.ended(),
        };
        match next {
            Ok(Next::Wait) => {}
            Ok(Next::Connect) => self.hang_up(internet),
            Ok(Next::Answered(answer)) => return Step::Ends(Ok(answer)),
            Err(problem) => return Step::Ends(Err(problem.into())),
        }
        Step::Moved
    }

    fn hang_up(&mut self, internet: &mut impl Internet) {
        if let Some(line) = self.line.take() {
            internet.close(line);
        }
    }
}

impl Fetches {
    pub fn add(&mut self, request: &Request, now: u64) {
        match request.fetch() {
            Ok(fetch) => self.running.push(Running {
                number: request.number,
                fetch,
                line: None,
                was_sent_away: false,
                heard_at: now,
            }),
            Err(failure) => self.failed.push((request.number, failure)),
        }
    }

    pub const fn returned(&mut self) {
        self.permission = match self.permission {
            Permission::Asked => Permission::Returned,
            Permission::Waiting => Permission::Unknown,
            other => other,
        };
    }

    pub fn start_again(&mut self) {
        self.permission = Permission::Unknown;
        let cut = self
            .running
            .extract_if(.., |running| running.line.is_some());
        self.failed
            .extend(cut.map(|running| (running.number, Failure::NoNetwork)));
    }

    #[must_use]
    pub fn next_change(&self, now: u64) -> Option<u32> {
        if !self.failed.is_empty() {
            return Some(0);
        }
        if self.permission != Permission::Given {
            return None;
        }
        let silent = self.running.iter().map(|running| running.heard_at).min()?;
        let wait = (silent + LONGEST_SILENCE).saturating_sub(now);
        u32::try_from(wait).ok()
    }

    fn is_permitted(&mut self, internet: &mut impl Internet, may_ask: bool) -> bool {
        if self.running.is_empty() {
            return false;
        }
        match self.permission {
            Permission::Given => return true,
            Permission::Asked | Permission::Waiting => return false,
            Permission::Unknown | Permission::Returned => {}
        }
        let was_asked = self.permission == Permission::Returned;
        let asks = may_ask && !was_asked;
        self.permission = match internet.access(asks) {
            Access::Allowed => Permission::Given,
            Access::NotNow => Permission::Waiting,
            Access::Undecided if asks => Permission::Asked,
            Access::Undecided if !was_asked => Permission::Waiting,
            Access::Undecided | Access::Refused => {
                let refused = take(&mut self.running).into_iter();
                self.failed
                    .extend(refused.map(|running| (running.number, Failure::NotAllowed)));
                Permission::Unknown
            }
        };
        self.permission == Permission::Given
    }

    fn work(
        &mut self,
        internet: &mut impl Internet,
        now: u64,
        may_ask: bool,
    ) -> (bool, Vec<Ended>) {
        let mut ended = Vec::new();
        let mut has_more = false;
        if self.is_permitted(internet, may_ask) {
            let mut part = vec![0; PART_BYTES];
            let mut held = 0;
            self.running.retain_mut(|running| {
                let waits_for_room = held >= MOST_HELD_BYTES;
                held += running.fetch.held();
                if waits_for_room {
                    running.heard_at = now;
                    return true;
                }
                let mut step = running.step(internet, &mut part);
                for _ in 1..MOST_PARTS_AT_ONCE {
                    if !matches!(step, Step::Moved) {
                        break;
                    }
                    running.heard_at = now;
                    step = running.step(internet, &mut part);
                }
                has_more |= matches!(step, Step::Moved);
                let outcome = match step {
                    Step::SentAway => {
                        running.was_sent_away = true;
                        self.permission = Permission::Unknown;
                        has_more = true;
                        return true;
                    }
                    Step::Ends(outcome) => outcome,
                    Step::Waits if now >= running.heard_at + LONGEST_SILENCE => {
                        Err(Failure::NoAnswer)
                    }
                    Step::Waits | Step::Moved => return true,
                };
                running.hang_up(internet);
                ended.push((running.number, outcome));
                false
            });
        }
        let failed = take(&mut self.failed).into_iter();
        ended.extend(failed.map(|(number, failure)| (number, Err(failure))));
        (has_more, ended)
    }
}

impl App {
    pub fn carry_on(
        &mut self,
        fetches: &mut Fetches,
        internet: &mut impl Internet,
        now: u64,
        may_ask: bool,
    ) -> Result<bool, AppError> {
        let (has_more, ended) = fetches.work(internet, now, may_ask);
        let has_ended = !ended.is_empty();
        for (number, outcome) in ended {
            match outcome {
                Ok(answer) => self.answer_fetch(number, &answer)?,
                Err(failure) => self.answer(number, &[b"failed", failure.word().as_bytes()])?,
            }
        }
        Ok(has_more || has_ended)
    }

    fn answer_fetch(&mut self, number: u32, answer: &Answer) -> Result<(), AppError> {
        let status = answer.status.to_string();
        let mut parts: Vec<&[u8]> = vec![b"answered", status.as_bytes(), &answer.body];
        for (name, value) in &answer.fields {
            parts.extend([name.as_bytes(), value.as_bytes()]);
        }
        self.answer(number, &parts)
    }
}
