use crate::address::Address;
use crate::journal::Loaded;
use crate::line::{Event, Kept as Outcome, Line};
use crate::outbox::{Answer, Progress, Sending, State};
use crate::outgoing::{Outgoing, Refused};
use crate::pile::{Kept, Pile, Text};
use crate::transfer::{Deliver, Encoded, Incoming, Purpose, Report, Submit};
use alloc::borrow::ToOwned as _;
use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;

pub const MOST_SENT: usize = 64;
pub const MOST_EVENTS_AT_ONCE: usize = 16;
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
    fn keep_taken(&mut self, taken: &[u32], first_unused: u32) -> bool;
    #[must_use]
    fn keep_sent(&mut self, sent: &Sent) -> bool;
    fn drop_sent(&mut self, number: u32);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSent {
    Empty,
    TooLong,
    Busy,
    Locked,
    NotKept,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Service {
    pile: Pile,
    sent: Vec<Sent>,
    next_number: u32,
    wait_until: Option<i64>,
    is_locked: bool,
    waiting_while_locked: usize,
}

impl Service {
    pub fn start(loaded: Loaded, records: &mut impl Records) -> Self {
        let Loaded {
            arrived,
            taken,
            first_unused,
            mut sent,
        } = loaded;
        let (kept, taken) = readable(arrived, &taken, records);
        sent.sort_by_key(|sent| sent.number);
        for sent in &mut sent {
            if matches!(sent.sending.progress(), Progress::Asked { .. }) {
                sent.sending.lost_the_answer();
                let _ = records.keep_sent(sent);
            }
        }
        Self {
            pile: Pile::new(kept, taken, first_unused),
            next_number: sent.last().map_or(0, |last| last.number + 1),
            sent,
            wait_until: None,
            is_locked: false,
            waiting_while_locked: 0,
        }
    }

    pub fn lock(&mut self) {
        if self.is_locked {
            return;
        }
        self.waiting_while_locked = self.pile.waiting();
        self.pile.hide();
        self.is_locked = true;
    }

    pub fn unlock(&mut self, loaded: Loaded, records: &mut impl Records) {
        let (kept, taken) = readable(loaded.arrived, &loaded.taken, records);
        self.pile.show(kept, taken, loaded.first_unused);
        self.is_locked = false;
        for sent in &self.sent {
            if !loaded.sent.contains(sent) {
                let _ = records.keep_sent(sent);
            }
        }
    }

    pub const fn is_locked(&self) -> bool {
        self.is_locked
    }

    pub fn send(
        &mut self,
        to: Address,
        text: &str,
        records: &mut impl Records,
    ) -> Result<u32, NotSent> {
        if self.is_locked {
            return Err(NotSent::Locked);
        }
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

    pub fn states(&self) -> impl Iterator<Item = (u32, State)> {
        let sent = self.sent.iter();
        sent.map(|sent| (sent.number, sent.sending.state()))
    }

    pub fn state_of(&self, number: u32) -> Option<State> {
        self.sent
            .iter()
            .find(|sent| sent.number == number)
            .map(|sent| sent.sending.state())
    }

    pub fn waiting(&self) -> usize {
        if self.is_locked {
            self.waiting_while_locked
        } else {
            self.pile.waiting()
        }
    }

    pub fn next_text(&self, now: i64) -> Option<Text> {
        self.pile.next_text(now)
    }

    pub fn forget(&mut self, text: &Text, records: &mut impl Records) -> bool {
        if self.is_locked {
            return false;
        }
        for record in self.pile.make_room_to_remember(text) {
            records.drop_arrived(record);
        }
        let taken = self.pile.taken_with(text);
        let is_kept = records.keep_taken(&taken, self.pile.next_record());
        if is_kept {
            self.pile.forget(text);
        }
        is_kept
    }

    pub const fn wakes_at(&self) -> Option<i64> {
        self.wait_until
    }

    #[must_use = "says whether the line may have more events, which need another call"]
    pub fn work(&mut self, now: i64, line: &mut impl Line, records: &mut impl Records) -> bool {
        let mut taken = 0;
        while taken < MOST_EVENTS_AT_ONCE
            && let Some(event) = line.next_event()
        {
            taken += 1;
            match event {
                Event::Answered(answer) => self.answered(answer, now, records),
                Event::Arrived(arrival, message) => {
                    let outcome = self.arrived(&message, records);
                    line.acknowledge(arrival, outcome);
                }
            }
        }
        if self.wait_until.is_none_or(|until| until <= now) {
            self.wait_until = None;
            self.ask_for_the_next(line, records);
        }
        taken == MOST_EVENTS_AT_ONCE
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
        if !self.is_locked {
            self.pile.add(Kept { record, message });
        } else if message.body.place().is_none_or(|place| place.number == 1) {
            self.waiting_while_locked += 1;
        }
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

fn readable(
    arrived: Vec<(u32, Encoded)>,
    taken_records: &[u32],
    records: &mut impl Records,
) -> (Vec<Kept>, VecDeque<Kept>) {
    let mut kept: Vec<Kept> = Vec::new();
    let mut taken = VecDeque::new();
    let (before, waiting): (Vec<_>, Vec<_>) = arrived
        .into_iter()
        .partition(|(record, _)| taken_records.contains(record));
    for (record, message) in before {
        if let Some(Incoming::Deliver(message)) = Incoming::decode(message.octets()) {
            taken.push_back(Kept { record, message });
        }
    }
    for (record, message) in waiting {
        match Incoming::decode(message.octets()) {
            Some(Incoming::Deliver(message))
                if kept
                    .iter()
                    .chain(&taken)
                    .all(|known| known.message != message) =>
            {
                kept.push(Kept { record, message });
            }
            _ => records.drop_arrived(record),
        }
    }
    (kept, taken)
}
