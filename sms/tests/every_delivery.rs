use choscormobile_sms::address::Address;
use choscormobile_sms::line::{Arrival, Event, Kept, Line};
use choscormobile_sms::outbox::{Answer, State};
use choscormobile_sms::outgoing::Outgoing;
use choscormobile_sms::service::{Records, Sent, Service};
use choscormobile_sms::text::characters;
use choscormobile_sms::time::Moment;
use choscormobile_sms::transfer::{Deliver, Delivery, Encoded, Report, Submit};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};

const NOW: i64 = 1_798_813_820;
const PARTS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
struct Outside {
    steps_before_power_fails: Option<usize>,
    is_disk_full: bool,
    arrived: BTreeMap<u32, Encoded>,
    first_unused: u32,
    sent: BTreeMap<u32, Sent>,
    waiting: BTreeMap<u32, Encoded>,
    offered: BTreeSet<u32>,
    asked: Option<Encoded>,
    answer: Option<Answer>,
    accepted: [u8; PARTS],
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct World {
    outside: Outside,
    service: Service,
    seen: Vec<String>,
    app_has: BTreeSet<u32>,
    failures: u8,
}

const MOST_FAILURES: u8 = 2;
const MOST_STEPS_OF_WORK: usize = 14;

#[derive(Clone, Copy, Debug)]
enum Happening {
    Accepts,
    IsBusy,
    Refuses,
    Works,
    WorksWithFullDisk,
    AppTakes,
    AppStopsAfterSaving,
    PowerFailsAtWork(usize),
    PowerFailsAtTaking(usize),
    LineRestarts,
    OffersAgain,
}

struct Reach<'a>(&'a RefCell<Outside>);

impl Outside {
    const fn has_power(&mut self) -> bool {
        match &mut self.steps_before_power_fails {
            None => true,
            Some(0) => false,
            Some(left) => {
                *left -= 1;
                true
            }
        }
    }
}

impl Reach<'_> {
    fn with_power<T>(&self, change: impl FnOnce(&mut Outside) -> T) -> Option<T> {
        let mut outside = self.0.borrow_mut();
        outside.has_power().then(|| change(&mut outside))
    }

    fn with_space(&self, change: impl FnOnce(&mut Outside)) -> bool {
        self.with_power(|outside| {
            if !outside.is_disk_full {
                change(outside);
            }
            !outside.is_disk_full
        })
        .unwrap_or(false)
    }
}

impl Records for Reach<'_> {
    fn keep_arrived(&mut self, record: u32, message: &Encoded) -> bool {
        self.with_space(|outside| {
            let replaced = outside.arrived.insert(record, *message);
            assert_eq!(replaced, None, "a record was written over");
        })
    }

    fn drop_arrived(&mut self, record: u32) {
        self.with_power(|outside| outside.arrived.remove(&record));
    }

    fn keep_first_unused(&mut self, record: u32) -> bool {
        self.with_space(|outside| outside.first_unused = record)
    }

    fn keep_sent(&mut self, sent: &Sent) -> bool {
        self.with_space(|outside| {
            outside.sent.insert(sent.number, sent.clone());
        })
    }

    fn drop_sent(&mut self, number: u32) {
        self.with_power(|outside| outside.sent.remove(&number));
    }
}

impl Line for Reach<'_> {
    fn submit(&mut self, message: &Encoded) -> bool {
        self.with_power(|outside| {
            let is_free = outside.asked.is_none() && outside.answer.is_none();
            if is_free {
                outside.asked = Some(*message);
            }
            is_free
        })
        .unwrap_or(false)
    }

    fn next_event(&mut self) -> Option<Event> {
        self.with_power(|outside| {
            if let Some(answer) = outside.answer.take() {
                return Some(Event::Answered(answer));
            }
            let (arrival, message) = outside
                .waiting
                .iter()
                .find(|(arrival, _)| !outside.offered.contains(arrival))
                .map(|(arrival, message)| (*arrival, *message))?;
            outside.offered.insert(arrival);
            Some(Event::Arrived(Arrival(arrival), message))
        })?
    }

    fn acknowledge(&mut self, Arrival(arrival): Arrival, outcome: Kept) {
        self.with_power(|outside| {
            if outcome == Kept::Yes {
                outside.waiting.remove(&arrival);
            }
        });
    }
}

fn sender() -> Address {
    Address::parse("0912345678").unwrap()
}

fn incoming_text() -> String {
    "Chào".repeat(20)
}

const fn now() -> Moment {
    Moment {
        unix_seconds: NOW,
        quarters_from_utc: 28,
    }
}

fn parts_of_incoming_text() -> Vec<Encoded> {
    Outgoing::new(&incoming_text())
        .unwrap()
        .bodies(3)
        .map(|body| Deliver::encode_text(&sender(), now(), &body))
        .collect()
}

fn restarted(outside: &mut Outside) -> Service {
    let cell = RefCell::new(std::mem::take(outside));
    let (arrived, first_unused, sent) = {
        let outside = cell.borrow();
        (
            outside.arrived.clone(),
            outside.first_unused,
            outside.sent.clone(),
        )
    };
    let service = Service::start(arrived, first_unused, sent.into_values(), &mut Reach(&cell));
    *outside = cell.into_inner();
    service
}

impl World {
    fn first() -> Self {
        let mut outside = Outside {
            waiting: (0..).zip(parts_of_incoming_text()).collect(),
            ..Outside::default()
        };
        let service = restarted(&mut outside);
        let mut world = Self {
            outside,
            service,
            seen: Vec::new(),
            app_has: BTreeSet::new(),
            failures: 0,
        };
        let text = "a".repeat(200);
        let sent = world.reach(|service, reach| service.send(sender(), &text, reach));
        assert_eq!(sent, Ok(0));
        world
    }

    fn reach<T>(&mut self, work: impl FnOnce(&mut Service, &mut Reach<'_>) -> T) -> T {
        let cell = RefCell::new(std::mem::take(&mut self.outside));
        let result = work(&mut self.service, &mut Reach(&cell));
        self.outside = cell.into_inner();
        result
    }

    fn work(&mut self) {
        let now = self.service.wakes_at().unwrap_or(NOW);
        self.reach(|service, reach| service.work(now, &mut Reach(reach.0), reach));
    }

    fn answer(&mut self, answer: Answer) -> bool {
        let Some(asked) = self.outside.asked.take() else {
            return false;
        };
        if let Answer::Accepted { reference } = answer {
            let submit = Submit::decode(asked.octets()).unwrap();
            let number = submit.body.place().unwrap().number;
            self.outside.accepted[usize::from(number) - 1] += 1;
            let report = Report::encode(reference, &submit.to, now(), now(), Delivery::Delivered);
            let arrival = u32::from(10 + reference);
            self.outside.waiting.insert(arrival, report);
        }
        self.outside.answer = Some(answer);
        true
    }

    fn take(&mut self, forgets: bool) -> bool {
        let Some(text) = self.service.next_text(NOW) else {
            return false;
        };
        assert!(text.is_whole);
        if self.app_has.insert(text.parts[0].record) {
            let bodies = text.parts.iter().map(|part| &part.message.body);
            self.seen.push(characters(bodies).collect());
        }
        if forgets {
            self.reach(|service, reach| service.forget(&text, reach));
        }
        true
    }

    fn restart(&mut self) {
        self.failures += 1;
        self.outside.steps_before_power_fails = None;
        self.outside.offered.clear();
        self.outside.asked = None;
        self.outside.answer = None;
        self.service = restarted(&mut self.outside);
    }

    fn after(&self, happening: Happening) -> Option<Self> {
        let mut next = self.clone();
        let is_possible = match happening {
            Happening::Accepts => {
                let reference = next.outside.accepted.iter().sum();
                next.answer(Answer::Accepted { reference })
            }
            Happening::IsBusy => next.answer(Answer::TryLater),
            Happening::Refuses => next.answer(Answer::Refused),
            Happening::Works => {
                next.work();
                true
            }
            Happening::WorksWithFullDisk => {
                next.outside.is_disk_full = true;
                next.work();
                next.outside.is_disk_full = false;
                true
            }
            Happening::AppTakes => next.take(true),
            Happening::OffersAgain => {
                next.outside.offered.clear();
                true
            }
            _ if self.failures == MOST_FAILURES => false,
            Happening::AppStopsAfterSaving => {
                next.failures += 1;
                next.take(false)
            }
            Happening::PowerFailsAtWork(steps) => {
                next.outside.steps_before_power_fails = Some(steps);
                next.work();
                next.restart();
                true
            }
            Happening::PowerFailsAtTaking(steps) => {
                next.outside.steps_before_power_fails = Some(steps);
                let is_possible = next.take(true);
                next.restart();
                is_possible
            }
            Happening::LineRestarts => {
                next.failures += 1;
                next.outside.asked = None;
                next.outside.answer = None;
                next.outside.offered.clear();
                next.reach(|service, reach| service.lost_the_line(reach));
                true
            }
        };
        is_possible.then_some(next)
    }

    fn state(&self) -> State {
        self.service.state_of(0).unwrap()
    }

    fn broken_rule(&self) -> Option<&'static str> {
        if self.outside.accepted.iter().any(|count| *count > 1) {
            return Some("the network got a part twice");
        }
        let has_every_part = self.outside.accepted.iter().all(|count| *count == 1);
        if matches!(self.state(), State::Sent | State::Delivered) && !has_every_part {
            return Some("a text counts as sent, but the network lacks a part");
        }
        let is_lost = |(arrival, part): (u32, Encoded)| {
            !self.outside.waiting.contains_key(&arrival)
                && !self.outside.arrived.values().any(|kept| *kept == part)
                && self.seen.is_empty()
        };
        if (0..).zip(parts_of_incoming_text()).any(is_lost) {
            return Some("the network was told that a lost part is safe");
        }
        if self.seen.iter().any(|text| *text != incoming_text()) {
            return Some("the app got a changed text");
        }
        if self.failures < MOST_FAILURES && self.seen.len() > 1 {
            return Some("the app got a text twice after a single failure");
        }
        None
    }

    fn finishes(&self) -> bool {
        let mut world = self.clone();
        for _ in 0..20 {
            for happening in [
                Happening::Works,
                Happening::Accepts,
                Happening::OffersAgain,
                Happening::AppTakes,
            ] {
                world = world.after(happening).unwrap_or(world);
            }
        }
        let outside = &world.outside;
        outside.waiting.is_empty()
            && outside.arrived.is_empty()
            && !world.seen.is_empty()
            && world.state() != State::Waiting
    }
}

#[test]
fn every_order_of_events_keeps_every_text() {
    let happenings: Vec<Happening> = [
        Happening::Accepts,
        Happening::IsBusy,
        Happening::Refuses,
        Happening::Works,
        Happening::WorksWithFullDisk,
        Happening::AppTakes,
        Happening::AppStopsAfterSaving,
        Happening::LineRestarts,
        Happening::OffersAgain,
    ]
    .into_iter()
    .chain((0..MOST_STEPS_OF_WORK).map(Happening::PowerFailsAtWork))
    .chain((0..4).map(Happening::PowerFailsAtTaking))
    .collect();
    let first = World::first();
    let mut known = HashSet::from([first.clone()]);
    let mut waiting = vec![first];
    let mut reached = HashSet::new();
    while let Some(world) = waiting.pop() {
        reached.insert(world.state());
        assert!(world.finishes(), "stuck in {world:?}");
        for happening in &happenings {
            let Some(next) = world.after(*happening) else {
                continue;
            };
            if let Some(rule) = next.broken_rule() {
                panic!("{rule} after {happening:?} in {world:?}");
            }
            if known.insert(next.clone()) {
                waiting.push(next);
            }
        }
    }
    println!("{} states", known.len());
    assert_eq!(reached.len(), 5, "only {reached:?} were reached");
    assert!(known.iter().any(|world| world.seen.len() > 1));
}
