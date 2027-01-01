use choscormobile_sms::address::Address;
use choscormobile_sms::body::Body;
use choscormobile_sms::line::{Arrival, Event, Kept, Line};
use choscormobile_sms::outbox::Answer;
use choscormobile_sms::time::Moment;
use choscormobile_sms::transfer::{Deliver, Delivery, Encoded, Report, Submit};

pub const WAITING: usize = 32;
pub const SECONDS_TO_REPLY: i64 = 2;
pub const SECONDS_TO_REPEAT: i64 = 30;
pub const ANSWERS_BACK: &str = "0900000001";
pub const DOES_NOT_EXIST: &str = "0900000002";
pub const IS_NEVER_REACHED: &str = "0900000003";
const VIETNAM: i8 = 7 * 4;

#[derive(Clone, Copy, Debug)]
struct Waiting {
    due: i64,
    arrival: Arrival,
    message: Encoded,
}

#[derive(Clone, Debug)]
pub struct Network {
    now: i64,
    next_arrival: u32,
    reference: u8,
    answer: Option<Answer>,
    waiting: [Option<Waiting>; WAITING],
}

impl Network {
    pub const fn new(now: i64) -> Self {
        Self {
            now,
            next_arrival: 1,
            reference: 0,
            answer: None,
            waiting: [None; WAITING],
        }
    }

    pub const fn set_time(&mut self, now: i64) {
        self.now = now;
    }

    pub fn next_due(&self) -> Option<i64> {
        if self.answer.is_some() {
            return Some(self.now);
        }
        self.waiting
            .iter()
            .flatten()
            .map(|waiting| waiting.due)
            .min()
    }

    pub fn write_to_the_phone(&mut self, from: &Address, body: &Body) -> bool {
        let message = Deliver::encode_text(from, self.moment(), body);
        self.hand_over_at(self.now, message)
    }

    pub fn hand_over(&mut self, message: Encoded) -> bool {
        self.hand_over_at(self.now, message)
    }

    const fn moment(&self) -> Moment {
        Moment {
            unix_seconds: self.now,
            quarters_from_utc: VIETNAM,
        }
    }

    fn hand_over_at(&mut self, due: i64, message: Encoded) -> bool {
        let Some(place) = self.waiting.iter_mut().find(|place| place.is_none()) else {
            return false;
        };
        *place = Some(Waiting {
            due,
            arrival: Arrival(self.next_arrival),
            message,
        });
        self.next_arrival = self.next_arrival.wrapping_add(1);
        true
    }

    fn answer_to(&mut self, message: &Encoded) -> Answer {
        let Some(submit) = Submit::decode(message.octets()) else {
            return Answer::Refused;
        };
        let is = |number: &str| Address::parse(number) == Some(submit.to);
        if is(DOES_NOT_EXIST) {
            return Answer::Refused;
        }
        let free = self.waiting.iter().filter(|place| place.is_none()).count();
        if free < 2 {
            return Answer::TryLater;
        }
        self.reference = self.reference.wrapping_add(1);
        let now = self.moment();
        let due = self.now + SECONDS_TO_REPLY;
        if submit.wants_report && !is(IS_NEVER_REACHED) {
            let report = Report::encode(self.reference, &submit.to, now, now, Delivery::Delivered);
            self.hand_over_at(due, report);
        }
        if is(ANSWERS_BACK) {
            let text = Deliver::encode_text(&submit.to, now, &submit.body);
            self.hand_over_at(due, text);
        }
        Answer::Accepted {
            reference: self.reference,
        }
    }
}

impl Line for Network {
    fn submit(&mut self, message: &Encoded) -> bool {
        if self.answer.is_some() {
            return false;
        }
        self.answer = Some(self.answer_to(message));
        true
    }

    fn next_event(&mut self) -> Option<Event> {
        if let Some(answer) = self.answer.take() {
            return Some(Event::Answered(answer));
        }
        let now = self.now;
        let first = self
            .waiting
            .iter_mut()
            .flatten()
            .filter(|waiting| waiting.due <= now)
            .min_by_key(|waiting| (waiting.due, waiting.arrival.0))?;
        first.due = now + SECONDS_TO_REPEAT;
        Some(Event::Arrived(first.arrival, first.message))
    }

    fn acknowledge(&mut self, arrival: Arrival, outcome: Kept) {
        for place in &mut self.waiting {
            if outcome == Kept::Yes {
                place.take_if(|waiting| waiting.arrival == arrival);
            }
        }
    }
}
