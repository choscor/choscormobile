use choscormobile_modem::simulated::{ANSWERS_BACK, DOES_NOT_EXIST, Network, SECONDS_TO_REPLY};
use choscormobile_modem::wire::{self, News};
use choscormobile_sms::client::{
    Counter, Heading, MOST_WRITTEN_BYTES, Request, WRITTEN_PER_REQUEST, heading_from, is_done,
    sent_from, state_from,
};
use choscormobile_sms::desk::Desk;
use choscormobile_sms::journal::Files;
use choscormobile_sms::line::{Arrival, Event, Kept, Line};
use choscormobile_sms::outbox::{Answer, State};
use choscormobile_sms::service::MOST_EVENTS_AT_ONCE;
use choscormobile_sms::transfer::Encoded;
use std::collections::BTreeMap;

const START: i64 = 1_798_813_820;
const LONG: &str = "Tối nay mình về muộn, cả nhà cứ ăn cơm trước nhé! ";

#[derive(Default)]
struct Store {
    files: BTreeMap<String, Vec<u8>>,
    deposits: Vec<Vec<u8>>,
}

impl Files for Store {
    fn names(&mut self) -> Option<Vec<String>> {
        Some(self.files.keys().cloned().collect())
    }

    fn load(&mut self, name: &str) -> Option<Vec<u8>> {
        self.files.get(name).cloned()
    }

    fn save(&mut self, name: &str, contents: &[u8]) -> bool {
        self.files.insert(name.to_owned(), contents.to_vec());
        true
    }

    fn remove(&mut self, name: &str) {
        self.files.remove(name);
    }

    fn deposit(&mut self, contents: &[u8]) -> bool {
        self.deposits.push(contents.to_vec());
        true
    }

    fn deposits(&mut self) -> Option<Vec<Vec<u8>>> {
        Some(self.deposits.clone())
    }

    fn clear_deposits(&mut self) -> bool {
        self.deposits.clear();
        true
    }
}

struct Phone {
    now: i64,
    network: Network,
    store: Store,
    desk: Desk,
    counter: Counter,
}

impl Phone {
    fn new() -> Self {
        let mut phone = Self {
            now: START,
            network: Network::new(START),
            store: Store::default(),
            desk: Desk::default(),
            counter: Counter::default(),
        };
        assert!(phone.desk.unlock(&mut phone.store));
        phone
    }

    fn ask(&mut self, request: Request) -> [u64; 4] {
        let request = Request::from_words(request.to_words()).unwrap();
        self.counter
            .answer(request, self.now, &mut self.desk, &mut self.store)
    }

    fn send(&mut self, number: &str, text: &str) -> Option<u32> {
        let all = [number.as_bytes(), text.as_bytes()].concat();
        for (place, part) in (0..).zip(all.chunks(WRITTEN_PER_REQUEST)) {
            let mut whole = [0; WRITTEN_PER_REQUEST];
            whole[..part.len()].copy_from_slice(part);
            let (first, second) = whole.split_at(8);
            let part = [first, second].map(|word| u64::from_le_bytes(word.try_into().unwrap()));
            self.ask(Request::Write { place, part });
        }
        let sent = self.ask(Request::Send {
            number_bytes: number.len() as u64,
            all_bytes: all.len() as u64,
        });
        sent_from(sent)
    }

    fn next(&mut self) -> Option<(Heading, String)> {
        let heading = heading_from(self.ask(Request::Next))?;
        let mut bytes = Vec::new();
        while bytes.len() < heading.length {
            let [_, words @ ..] = self.ask(Request::Read {
                offset: bytes.len() as u64,
            });
            bytes.extend(words.into_iter().flat_map(u64::to_le_bytes));
        }
        bytes.truncate(heading.length);
        Some((heading, String::from_utf8(bytes).unwrap()))
    }

    fn wait(&mut self, seconds: i64) {
        for _ in 0..=seconds {
            self.network.set_time(self.now);
            for _ in 0..20 {
                while self.desk.work(self.now, &mut self.network, &mut self.store) {}
            }
            self.now += 1;
        }
    }

    fn state(&mut self, number: u32) -> Option<State> {
        state_from(self.ask(Request::State(number)))
    }
}

#[test]
fn an_app_sends_a_long_text_and_reads_the_answer() {
    let mut phone = Phone::new();
    let text = LONG.repeat(8);
    let number = phone.send(ANSWERS_BACK, &text).unwrap();
    assert_eq!(phone.state(number), Some(State::Waiting));
    phone.wait(3 * SECONDS_TO_REPLY);
    assert_eq!(phone.state(number), Some(State::Delivered));
    let (heading, answer) = phone.next().unwrap();
    assert_eq!(answer, format!("+84900000001\n{text}"));
    assert!(heading.is_whole);
    assert_eq!(phone.desk.waiting(), 1);
    assert!(!is_done(phone.ask(Request::Keep(heading.key + 1))));
    assert!(is_done(phone.ask(Request::Keep(heading.key))));
    assert_eq!(phone.next(), None);
    assert_eq!(phone.desk.waiting(), 0);
}

#[test]
fn a_number_that_does_not_exist_fails() {
    let mut phone = Phone::new();
    let number = phone.send(DOES_NOT_EXIST, "a").unwrap();
    phone.wait(1);
    assert_eq!(phone.state(number), Some(State::Failed));
    assert_eq!(phone.state(number + 1), None);
}

#[test]
fn a_locked_phone_counts_texts_but_shows_none() {
    let mut phone = Phone::new();
    phone.send(ANSWERS_BACK, &LONG.repeat(3)).unwrap();
    phone.send(ANSWERS_BACK, "b").unwrap();
    phone.wait(0);
    phone.desk.lock();
    phone.wait(3 * SECONDS_TO_REPLY);
    phone.desk.lock();
    assert_eq!(phone.desk.waiting(), 2);
    assert_eq!(phone.next(), None);
    assert_eq!(phone.send(ANSWERS_BACK, "c"), None);
    assert!(phone.desk.unlock(&mut phone.store));
    assert_eq!(phone.desk.waiting(), 2);
    assert!(phone.next().is_some());
}

#[test]
fn nothing_strange_is_sent() {
    let mut phone = Phone::new();
    for (number, text) in [("", "a"), ("12x", "a"), (ANSWERS_BACK, "")] {
        assert_eq!(phone.send(number, text), None);
    }
    assert_eq!(phone.send(ANSWERS_BACK, &"a".repeat(1600)), None);
    assert_eq!(
        phone.send(ANSWERS_BACK, &"a".repeat(2 * MOST_WRITTEN_BYTES)),
        None
    );
    let part = [u64::from_le_bytes([0xFF; 8]); 2];
    phone.ask(Request::Write { place: 0, part });
    for (number_bytes, all_bytes) in [(0, 16), (16, 16), (17, 16), (u64::MAX, u64::MAX), (1, 17)] {
        let sent = phone.ask(Request::Send {
            number_bytes,
            all_bytes,
        });
        assert_eq!(sent_from(sent), None);
        phone.ask(Request::Write { place: 0, part });
    }
    let after_a_gap = phone.ask(Request::Write { place: 2, part });
    assert!(!is_done(after_a_gap));
    let [left, words @ ..] = phone.ask(Request::Read { offset: u64::MAX });
    assert_eq!((left, words), (0, [0; 3]));
    assert!(phone.store.files.is_empty());
    for kind in [0, 7, u64::MAX] {
        assert_eq!(Request::from_words([kind, 0, 0, 0]), None);
    }
}

#[test]
fn what_the_modem_says_survives_the_way() {
    let requests = [
        wire::Request::Submit { length: 7 },
        wire::Request::Next,
        wire::Request::Acknowledge(Arrival(9), Kept::Yes),
        wire::Request::Acknowledge(Arrival(u32::MAX), Kept::NoRoom),
    ];
    for request in requests {
        assert_eq!(wire::Request::from_words(request.to_words()), Some(request));
    }
    let news = [
        None,
        Some(News::Answered(Answer::Accepted { reference: 255 })),
        Some(News::Answered(Answer::TryLater)),
        Some(News::Answered(Answer::Refused)),
        Some(News::Arrived {
            arrival: Arrival(3),
            length: 176,
        }),
    ];
    for news in news {
        assert_eq!(News::from_words(News::to_words(news)), news);
    }
    assert_eq!(News::from_words([1, 256, 0]), None);
    assert_eq!(News::from_words([5, 0, 0]), None);
}

struct Endless {
    events: usize,
    acknowledged: usize,
}

impl Line for Endless {
    fn submit(&mut self, _: &Encoded) -> bool {
        true
    }

    fn next_event(&mut self) -> Option<Event> {
        self.events += 1;
        Some(Event::Arrived(Arrival(7), Encoded::UNREADABLE))
    }

    fn acknowledge(&mut self, _: Arrival, _: Kept) {
        self.acknowledged += 1;
    }
}

#[test]
fn a_modem_that_always_has_more_events_is_left_after_a_few() {
    let mut store = Store::default();
    let mut desk = Desk::default();
    for is_open in [false, true] {
        assert!(!is_open || desk.unlock(&mut store));
        let mut line = Endless {
            events: 0,
            acknowledged: 0,
        };
        assert!(desk.work(START, &mut line, &mut store));
        assert_eq!(line.events, MOST_EVENTS_AT_ONCE);
        assert_eq!(line.acknowledged, MOST_EVENTS_AT_ONCE);
    }
}
