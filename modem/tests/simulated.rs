use choscormobile_modem::simulated::{
    ANSWERS_BACK, DOES_NOT_EXIST, IS_NEVER_REACHED, Network, SECONDS_TO_REPEAT, SECONDS_TO_REPLY,
    WAITING,
};
use choscormobile_sms::address::Address;
use choscormobile_sms::body::Body;
use choscormobile_sms::journal::Loaded;
use choscormobile_sms::line::{Event, Kept, Line as _};
use choscormobile_sms::outbox::{Answer, State};
use choscormobile_sms::outgoing::Outgoing;
use choscormobile_sms::pile::{MOST_KEPT, SECONDS_UNTIL_SHOWN_WITH_GAPS};
use choscormobile_sms::service::{MOST_SENT, NotSent, Records, Sent, Service};
use choscormobile_sms::text::characters;
use choscormobile_sms::time::Moment;
use choscormobile_sms::transfer::{Deliver, Encoded};

const NOW: i64 = 1_798_813_820;
const LONG: &str =
    "Chúc mừng năm mới! Chúc bạn và gia đình nhiều sức khỏe, hạnh phúc và bình an. 🎉";

#[derive(Default)]
struct Memory {
    is_full: bool,
}

impl Records for Memory {
    fn keep_arrived(&mut self, _: u32, _: &Encoded) -> bool {
        !self.is_full
    }

    fn drop_arrived(&mut self, _: u32) {}

    fn keep_taken(&mut self, _: &[u32], _: u32) -> bool {
        true
    }

    fn keep_sent(&mut self, _: &Sent) -> bool {
        !self.is_full
    }

    fn drop_sent(&mut self, _: u32) {}
}

struct Phone {
    now: i64,
    network: Network,
    records: Memory,
    service: Service,
}

impl Phone {
    fn new() -> Self {
        let mut records = Memory::default();
        Self {
            now: NOW,
            network: Network::new(NOW),
            service: Service::start(Loaded::default(), &mut records),
            records,
        }
    }

    fn send(&mut self, number: &str, text: &str) -> Result<u32, NotSent> {
        let to = Address::parse(number).unwrap();
        self.service.send(to, text, &mut self.records)
    }

    fn work(&mut self) {
        self.network.set_time(self.now);
        while self
            .service
            .work(self.now, &mut self.network, &mut self.records)
        {}
    }

    fn wait(&mut self, seconds: i64) {
        for _ in 0..seconds {
            self.now += 1;
            self.work();
        }
    }

    fn take(&mut self) -> Option<(String, String)> {
        let text = self.service.next_text(self.now)?;
        assert!(self.service.forget(&text, &mut self.records));
        let bodies = text.parts.iter().map(|part| &part.message.body);
        let from = text.parts[0].message.from.to_string();
        Some((from, characters(bodies).collect()))
    }
}

fn bodies(text: &str, reference: u8) -> Vec<Body> {
    Outgoing::new(text).unwrap().bodies(reference).collect()
}

fn encoded(body: &Body, seconds: i64) -> Encoded {
    let moment = Moment {
        unix_seconds: NOW + seconds,
        quarters_from_utc: 28,
    };
    Deliver::encode_text(&Address::parse("0912345678").unwrap(), moment, body)
}

#[test]
fn a_long_vietnamese_text_is_sent_delivered_and_answered() {
    let mut phone = Phone::new();
    let number = phone.send(ANSWERS_BACK, LONG).unwrap();
    assert_eq!(phone.service.state_of(number), Some(State::Waiting));
    phone.wait(3);
    assert_eq!(phone.service.state_of(number), Some(State::Sent));
    phone.wait(SECONDS_TO_REPLY + 1);
    assert_eq!(phone.service.state_of(number), Some(State::Delivered));
    assert_eq!(
        phone.take(),
        Some(("+84900000001".to_owned(), LONG.to_owned()))
    );
    assert_eq!(phone.take(), None);
    assert_eq!(phone.network.next_due(), None);
}

#[test]
fn a_text_that_cannot_arrive_says_so() {
    let mut phone = Phone::new();
    let refused = phone.send(DOES_NOT_EXIST, "a").unwrap();
    let unanswered = phone.send(IS_NEVER_REACHED, "a").unwrap();
    phone.wait(60);
    assert_eq!(phone.service.state_of(refused), Some(State::Failed));
    assert_eq!(phone.service.state_of(unanswered), Some(State::Sent));
    assert_eq!(phone.send("113", ""), Err(NotSent::Empty));
    assert_eq!(phone.send("113", &"a".repeat(2000)), Err(NotSent::TooLong));
}

#[test]
fn a_busy_network_is_tried_again_more_and_more_slowly() {
    let mut phone = Phone::new();
    for body in bodies(&"a".repeat(153 * 9 + 1), 1)
        .iter()
        .cycle()
        .take(WAITING)
    {
        assert!(phone.network.hand_over(encoded(body, 0)));
    }
    phone.records.is_full = true;
    phone.work();
    phone.records.is_full = false;
    let number = phone.send("0912345678", "a").unwrap();
    phone.work();
    phone.work();
    assert_eq!(phone.service.wakes_at(), Some(NOW + 15));
    assert_eq!(phone.service.state_of(number), Some(State::Waiting));
    phone.wait(60);
    assert_eq!(phone.service.state_of(number), Some(State::Delivered));
}

#[test]
fn a_full_phone_asks_the_network_to_wait() {
    let mut phone = Phone::new();
    phone.network.write_to_the_phone(
        &Address::parse("0912345678").unwrap(),
        &bodies("Chào", 0)[0],
    );
    phone.records.is_full = true;
    phone.work();
    assert_eq!(phone.take(), None);
    phone.records.is_full = false;
    phone.wait(SECONDS_TO_REPEAT - 1);
    assert_eq!(phone.take(), None);
    phone.wait(1);
    assert_eq!(phone.take().unwrap().1, "Chào");
}

#[test]
fn a_flood_of_texts_stops_at_the_limit() {
    let mut phone = Phone::new();
    let body = bodies("a", 0)[0];
    for number in 0..MOST_KEPT + 10 {
        let seconds = i64::try_from(number).unwrap();
        assert!(phone.network.hand_over(encoded(&body, seconds)));
        phone.work();
    }
    let kept = std::iter::from_fn(|| phone.take()).count();
    assert_eq!(kept, MOST_KEPT);
    phone.wait(SECONDS_TO_REPEAT);
    assert_eq!(std::iter::from_fn(|| phone.take()).count(), 10);
}

#[test]
fn a_text_with_a_missing_part_is_shown_after_a_day() {
    let mut phone = Phone::new();
    let parts = bodies(LONG, 7);
    phone.network.hand_over(encoded(&parts[1], 0));
    phone.work();
    assert_eq!(phone.take(), None);
    phone.now += SECONDS_UNTIL_SHOWN_WITH_GAPS;
    let (_, text) = phone.take().unwrap();
    assert!(LONG.ends_with(&text) && text.len() < LONG.len());
}

#[test]
fn two_texts_with_the_same_reference_are_not_mixed() {
    let mut phone = Phone::new();
    let (one, other) = ("ă".repeat(100), "ê".repeat(100));
    let (first, second) = (bodies(&one, 7), bodies(&other, 7));
    let later = 2 * 60 * 60;
    for message in [
        encoded(&first[0], 0),
        encoded(&second[1], later),
        encoded(&second[0], later),
        encoded(&first[1], 1),
    ] {
        phone.network.hand_over(message);
        phone.work();
    }
    let mut texts = [phone.take().unwrap().1, phone.take().unwrap().1];
    texts.sort();
    assert_eq!(texts, [other, one]);
}

#[test]
fn a_repeated_text_is_shown_once() {
    let mut phone = Phone::new();
    let message = encoded(&bodies("a", 0)[0], 0);
    for _ in 0..2 {
        phone.network.hand_over(message);
        phone.work();
    }
    assert!(phone.take().is_some());
    phone.network.hand_over(message);
    phone.work();
    assert_eq!(phone.take(), None);
    phone.network.hand_over(encoded(&bodies("a", 0)[0], 1));
    phone.work();
    assert!(phone.take().is_some());
}

#[test]
fn old_sent_texts_make_room_but_waiting_ones_do_not() {
    let mut phone = Phone::new();
    let first = phone.send(DOES_NOT_EXIST, "a").unwrap();
    for _ in 1..MOST_SENT {
        phone.send("0912345678", "a").unwrap();
    }
    assert_eq!(phone.send("0912345678", "a"), Err(NotSent::Busy));
    phone.work();
    phone.work();
    assert_eq!(phone.service.state_of(first), Some(State::Failed));
    assert!(phone.send("0912345678", "a").is_ok());
    assert_eq!(phone.service.state_of(first), None);
}

#[test]
fn a_message_is_offered_until_the_phone_has_it() {
    let mut network = Network::new(NOW);
    let message = encoded(&bodies("a", 0)[0], 0);
    assert!(network.hand_over(message));
    let Some(Event::Arrived(arrival, _)) = network.next_event() else {
        panic!("nothing arrived");
    };
    assert_eq!(network.next_event(), None);
    network.acknowledge(arrival, Kept::Yes);
    assert_eq!(network.next_due(), None);
    assert!(network.submit(&message));
    assert_eq!(network.next_event(), Some(Event::Answered(Answer::Refused)));
}
