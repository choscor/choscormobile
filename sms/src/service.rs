use crate::address::Address;
use crate::line::{Event, Kept as Outcome, Line};
use crate::outbox::{Answer, Progress, Sending, State};
use crate::outgoing::{Outgoing, Refused};
use crate::pile::{Kept, Pile, Text};
use crate::transfer::{Deliver, Encoded, Incoming, Purpose, Report, Submit};
use alloc::borrow::ToOwned as _;
use alloc::string::String;
use alloc::vec::Vec;

pub const MOST_SENT: usize = 64;
const SECONDS_BEFORE_ANOTHER_TRY: i64 = 15;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Sent {
    pub number: u32,
    pub to: Address,
    pub text: String,
    pub sending: Sending,
}

pub trait Records {
    #[must_use]
    fn keep_arrived(&mut self, record: u32, message: &Encoded) -> bool;
    fn drop_arrived(&mut self, record: u32);
    #[must_use]
    fn keep_first_unused(&mut self, record: u32) -> bool;
    #[must_use]
    fn keep_sent(&mut self, sent: &Sent) -> bool;
    fn drop_sent(&mut self, number: u32);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSent {
    Empty,
    TooLong,
    Busy,
    NotKept,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Service {
    pile: Pile,
    sent: Vec<Sent>,
    next_number: u32,
    wait_until: Option<i64>,
}

impl Service {
    pub fn start(
        arrived: impl IntoIterator<Item = (u32, Encoded)>,
        first_unused: u32,
        sent: impl IntoIterator<Item = Sent>,
        records: &mut impl Records,
    ) -> Self {
        let mut kept = Vec::new();
        for (record, message) in arrived {
            match Incoming::decode(message.octets()) {
                Some(Incoming::Deliver(message)) => kept.push(Kept { record, message }),
                _ => records.drop_arrived(record),
            }
        }
        let mut sent: Vec<Sent> = sent.into_iter().collect();
        sent.sort_by_key(|sent| sent.number);
        for sent in &mut sent {
            if matches!(sent.sending.progress(), Progress::Asked { .. }) {
                sent.sending.lost_the_answer();
                let _ = records.keep_sent(sent);
            }
        }
        Self {
            pile: Pile::new(kept, first_unused),
            next_number: sent.last().map_or(0, |last| last.number + 1),
            sent,
            wait_until: None,
        }
    }

    pub fn send(
        &mut self,
        to: Address,
        text: &str,
        records: &mut impl Records,
    ) -> Result<u32, NotSent> {
        let outgoing = Outgoing::new(text).map_err(|refused| match refused {
            Refused::Empty => NotSent::Empty,
            Refused::TooLong => NotSent::TooLong,
        })?;
        let sending = Sending::new(to, outgoing.parts()).ok_or(NotSent::TooLong)?;
        if self.sent.len() >= MOST_SENT {
            let finished = self
                .sent
                .iter()
                .position(|sent| sent.sending.state() != State::Waiting)
                .ok_or(NotSent::Busy)?;
            records.drop_sent(self.sent.remove(finished).number);
        }
        let sent = Sent {
            number: self.next_number,
            to,
            text: text.to_owned(),
            sending,
        };
        if !records.keep_sent(&sent) {
            return Err(NotSent::NotKept);
        }
        self.next_number += 1;
        self.sent.push(sent);
        Ok(self.next_number - 1)
    }

    pub fn state_of(&self, number: u32) -> Option<State> {
        self.sent
            .iter()
            .find(|sent| sent.number == number)
            .map(|sent| sent.sending.state())
    }

    pub fn next_text(&self, now: i64) -> Option<Text> {
        self.pile.next_text(now)
    }

    pub fn forget(&mut self, text: &Text, records: &mut impl Records) -> bool {
        if !records.keep_first_unused(self.pile.next_record()) {
            return false;
        }
        self.pile.forget(text);
        for part in &text.parts {
            records.drop_arrived(part.record);
        }
        true
    }

    pub const fn wakes_at(&self) -> Option<i64> {
        self.wait_until
    }

    pub fn work(&mut self, now: i64, line: &mut impl Line, records: &mut impl Records) {
        while let Some(event) = line.next_event() {
            match event {
                Event::Answered(answer) => self.answered(answer, now, records),
                Event::Arrived(arrival, message) => {
                    let outcome = self.arrived(&message, records);
                    line.acknowledge(arrival, outcome);
                }
            }
        }
        if self.wait_until.is_some_and(|until| now < until) {
            return;
        }
        self.wait_until = None;
        self.ask_for_the_next(line, records);
    }

    pub fn lost_the_line(&mut self, records: &mut impl Records) {
        for sent in &mut self.sent {
            if matches!(sent.sending.progress(), Progress::Asked { .. }) {
                sent.sending.lost_the_answer();
                let _ = records.keep_sent(sent);
            }
        }
    }

    fn answered(&mut self, answer: Answer, now: i64, records: &mut impl Records) {
        let asked = self
            .sent
            .iter_mut()
            .find(|sent| matches!(sent.sending.progress(), Progress::Asked { .. }));
        if let Some(sent) = asked {
            sent.sending.answered(answer);
            let _ = records.keep_sent(sent);
            if let Progress::Waiting {
                tries: tries @ 1.., ..
            } = sent.sending.progress()
            {
                self.wait_until = Some(now + (SECONDS_BEFORE_ANOTHER_TRY << (tries - 1)));
            }
        }
    }

    fn arrived(&mut self, encoded: &Encoded, records: &mut impl Records) -> Outcome {
        match Incoming::decode(encoded.octets()) {
            Some(Incoming::Deliver(message)) if message.purpose == Purpose::Person => {
                self.keep(message, encoded, records)
            }
            Some(Incoming::Report(report)) => {
                self.reported(&report, records);
                Outcome::Yes
            }
            _ => Outcome::Yes,
        }
    }

    fn keep(&mut self, message: Deliver, encoded: &Encoded, records: &mut impl Records) -> Outcome {
        if self.pile.knows(&message) {
            return Outcome::Yes;
        }
        let record = self.pile.next_record();
        if !self.pile.has_room() || !records.keep_arrived(record, encoded) {
            return Outcome::NoRoom;
        }
        self.pile.add(Kept { record, message });
        Outcome::Yes
    }

    fn reported(&mut self, report: &Report, records: &mut impl Records) {
        let known = self
            .sent
            .iter_mut()
            .rev()
            .find_map(|sent| sent.sending.reported(report).then_some(&*sent));
        if let Some(sent) = known {
            let _ = records.keep_sent(sent);
        }
    }

    fn ask_for_the_next(&mut self, line: &mut impl Line, records: &mut impl Records) {
        let unfinished = self
            .sent
            .iter_mut()
            .find(|sent| sent.sending.state() == State::Waiting);
        let Some(sent) = unfinished else {
            return;
        };
        let Some((asking, part)) = sent.sending.asking() else {
            return;
        };
        let reference = sent.number.to_le_bytes()[0];
        let body = Outgoing::new(&sent.text)
            .ok()
            .and_then(|outgoing| outgoing.bodies(reference).nth(part.into()));
        let Some(body) = body else {
            return;
        };
        let before = core::mem::replace(&mut sent.sending, asking);
        if !records.keep_sent(sent) {
            sent.sending = before;
            return;
        }
        let submit = Submit {
            reference: reference.wrapping_add(part),
            to: sent.to,
            wants_report: true,
            body,
        };
        if !line.submit(&submit.encode()) {
            sent.sending = before;
            let _ = records.keep_sent(sent);
        }
    }
}
