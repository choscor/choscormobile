use choscormobile_sms::address::Address;
use choscormobile_sms::desk::Desk;
use choscormobile_sms::journal::Files;
use choscormobile_sms::line::{Arrival, Event, Kept, Line};
use choscormobile_sms::outbox::{Answer, State};
use choscormobile_sms::outgoing::Outgoing;
use choscormobile_sms::text::characters;
use choscormobile_sms::time::Moment;
use choscormobile_sms::transfer::{Deliver, Delivery, Encoded, Report, Submit};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::num::NonZero;
use std::thread::{available_parallelism, scope};

const NOW: i64 = 1_798_813_820;
const TWO_DAYS: i64 = 2 * 24 * 60 * 60;
const PARTS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
struct Outside {
    steps_before_power_fails: Option<usize>,
    is_disk_full: bool,
    is_store_open: bool,
    can_deposit: bool,
    files: BTreeMap<String, Vec<u8>>,
    deposits: Vec<Vec<u8>>,
    waiting: BTreeMap<u32, Encoded>,
    offered: BTreeSet<u32>,
    asked: Option<Encoded>,
    answer: Option<Answer>,
    accepted: [u8; PARTS],
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct World {
    outside: Outside,
    desk: Desk,
    seen: Vec<String>,
    app_has: BTreeSet<u32>,
    forgotten: BTreeSet<u32>,
    failures: u8,
    busy_answers_left: Option<u8>,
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
    PowerFailsAtUnlocking(usize),
    Locks,
    Unlocks,
    UnlocksWithFullDisk,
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

    fn saves(&self, is_open: bool, change: impl FnOnce(&mut Outside)) -> bool {
        self.with_power(|outside| {
            let has_key = is_open || outside.can_deposit;
            let is_possible = !outside.is_disk_full && outside.is_store_open == is_open && has_key;
            if is_possible {
                change(outside);
            }
            is_possible
        })
        .unwrap_or(false)
    }

    fn reads<T>(&self, read: impl FnOnce(&Outside) -> Option<T>) -> Option<T> {
        let outside = self.0.borrow();
        outside.is_store_open.then(|| read(&outside))?
    }
}

impl Files for Reach<'_> {
    fn names(&mut self) -> Option<Vec<String>> {
        self.reads(|outside| Some(outside.files.keys().cloned().collect()))
    }

    fn load(&mut self, name: &str) -> Option<Vec<u8>> {
        self.reads(|outside| outside.files.get(name).cloned())
    }

    fn save(&mut self, name: &str, contents: &[u8]) -> bool {
        self.saves(true, |outside| {
            let replaced = outside.files.insert(name.to_owned(), contents.to_vec());
            let is_arrived = name.starts_with("in-");
            assert!(!is_arrived || replaced.is_none(), "{name} was written over");
        })
    }

    fn remove(&mut self, name: &str) {
        self.saves(true, |outside| {
            outside.files.remove(name);
        });
    }

    fn deposit(&mut self, contents: &[u8]) -> bool {
        self.saves(false, |outside| outside.deposits.push(contents.to_vec()))
    }

    fn deposits(&mut self) -> Option<Vec<Vec<u8>>> {
        self.reads(|outside| Some(outside.deposits.clone()))
    }

    fn clear_deposits(&mut self) -> bool {
        self.with_power(|outside| {
            if outside.is_store_open {
                outside.deposits.clear();
            }
            outside.is_store_open
        })
        .unwrap_or(false)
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
    "Tiếng Việt".repeat(8)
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

impl World {
    fn first(busy_answers_left: Option<u8>) -> Self {
        let outside = Outside {
            waiting: (0..).zip(parts_of_incoming_text()).collect(),
            ..Outside::default()
        };
        let mut world = Self {
            outside,
            desk: Desk::default(),
            seen: Vec::new(),
            app_has: BTreeSet::new(),
            forgotten: BTreeSet::new(),
            failures: 0,
            busy_answers_left,
        };
        let text = "a".repeat(200);
        assert!(world.unlock());
        let sent = world.reach(|desk, reach| desk.send(sender(), &text, reach));
        assert_eq!(sent, Ok(0));
        world
    }

    fn reach<T>(&mut self, work: impl FnOnce(&mut Desk, &mut Reach<'_>) -> T) -> T {
        let cell = RefCell::new(std::mem::take(&mut self.outside));
        let result = work(&mut self.desk, &mut Reach(&cell));
        self.outside = cell.into_inner();
        result
    }

    fn unlock(&mut self) -> bool {
        self.outside.is_store_open = true;
        self.outside.can_deposit = true;
        self.reach(|desk, reach| desk.unlock(reach))
    }

    fn work(&mut self) {
        let now = self.desk.wakes_at().unwrap_or(NOW);
        assert!(!self.reach(|desk, reach| desk.work(now, &mut Reach(reach.0), reach)));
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
        let Some(text) = self.desk.next_text(NOW) else {
            return false;
        };
        assert!(text.is_whole);
        let record = text.parts[0].record;
        assert!(
            !self.forgotten.contains(&record),
            "a forgotten text came back"
        );
        if self.app_has.insert(record) {
            let bodies = text.parts.iter().map(|part| &part.message.body);
            self.seen.push(characters(bodies).collect());
        }
        if forgets && self.reach(|desk, reach| desk.forget(&text, reach)) {
            self.forgotten.insert(record);
        }
        true
    }

    fn restart(&mut self) {
        self.failures += 1;
        self.outside.steps_before_power_fails = None;
        self.outside.offered.clear();
        self.outside.asked = None;
        self.outside.answer = None;
        self.outside.is_store_open = false;
        self.outside.can_deposit = false;
        self.desk = Desk::default();
    }

    fn after(&self, happening: Happening) -> Option<Self> {
        let mut next = self.clone();
        let is_possible = match happening {
            Happening::Accepts => {
                let reference = next.outside.accepted.iter().sum();
                next.answer(Answer::Accepted { reference })
            }
            Happening::IsBusy => {
                let is_allowed = next.busy_answers_left != Some(0);
                next.busy_answers_left = next.busy_answers_left.map(|left| left.saturating_sub(1));
                is_allowed && next.answer(Answer::TryLater)
            }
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
            Happening::Locks => {
                let was_open = next.outside.is_store_open;
                next.outside.is_store_open = false;
                next.desk.lock();
                was_open
            }
            Happening::Unlocks => !self.outside.is_store_open && next.unlock(),
            Happening::UnlocksWithFullDisk => {
                next.outside.is_disk_full = true;
                let was_unlocked = next.unlock();
                next.outside.is_disk_full = false;
                if !was_unlocked {
                    next.outside.is_store_open = false;
                }
                !self.outside.is_store_open
            }
            _ if self.failures == MOST_FAILURES => false,
            Happening::PowerFailsAtUnlocking(steps) => {
                next.outside.steps_before_power_fails = Some(steps);
                next.unlock();
                next.restart();
                !self.outside.is_store_open
            }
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
                next.reach(|desk, reach| desk.lost_the_line(reach));
                true
            }
        };
        is_possible.then_some(next)
    }

    fn state(&self) -> Option<State> {
        self.desk.state_of(0)
    }

    fn broken_rule(&self) -> Option<&'static str> {
        if self.outside.accepted.iter().any(|count| *count > 1) {
            return Some("the network got a part twice");
        }
        let has_every_part = self.outside.accepted.iter().all(|count| *count == 1);
        if matches!(self.state(), Some(State::Sent | State::Delivered)) && !has_every_part {
            return Some("a text counts as sent, but the network lacks a part");
        }
        let is_lost = |(arrival, part): (u32, Encoded)| {
            !self.outside.waiting.contains_key(&arrival)
                && !self
                    .outside
                    .files
                    .values()
                    .chain(&self.outside.deposits)
                    .any(|kept| kept.ends_with(part.octets()))
                && self.seen.is_empty()
        };
        if (0..).zip(parts_of_incoming_text()).any(is_lost) {
            return Some("the network was told that a lost part is safe");
        }
        if self.seen.iter().any(|text| *text != incoming_text()) {
            return Some("the app got a changed text");
        }
        if self.seen.len() > 1 {
            return Some("the app got a text twice");
        }
        None
    }

    fn is_same_after_restart(&self) -> bool {
        let is_asking = self.outside.asked.is_some() || self.outside.answer.is_some();
        let mut restarted = self.clone();
        restarted.restart();
        restarted.unlock() && (is_asking || restarted.state() == self.state())
    }

    fn finishes(&self) -> bool {
        let mut world = self.clone();
        for _ in 0..20 {
            for happening in [
                Happening::Unlocks,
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
            && outside.deposits.is_empty()
            && world.desk.next_text(NOW + TWO_DAYS).is_none()
            && !world.seen.is_empty()
            && !matches!(world.state(), None | Some(State::Waiting))
    }
}

fn all_after(worlds: &[World], happenings: &[Happening]) -> HashSet<World> {
    let mut found = HashSet::new();
    for world in worlds {
        assert!(world.finishes(), "stuck in {world:?}");
        for happening in happenings {
            let Some(next) = world.after(*happening) else {
                continue;
            };
            let is_kept = !matches!(happening, Happening::Unlocks) || next.is_same_after_restart();
            assert!(
                is_kept,
                "unlocking left old progress on the disk in {world:?}"
            );
            if let Some(rule) = next.broken_rule() {
                panic!("{rule} after {happening:?} in {world:?}");
            }
            found.insert(next);
        }
    }
    found
}

fn try_every_order(locks: Option<Happening>, busy_answers: Option<u8>) {
    let happenings: Vec<Happening> = [
        Happening::Accepts,
        Happening::IsBusy,
        Happening::Refuses,
        Happening::Works,
        Happening::WorksWithFullDisk,
        Happening::AppTakes,
        Happening::AppStopsAfterSaving,
        Happening::Unlocks,
        Happening::UnlocksWithFullDisk,
        Happening::LineRestarts,
        Happening::OffersAgain,
    ]
    .into_iter()
    .chain(locks)
    .chain((0..MOST_STEPS_OF_WORK).map(Happening::PowerFailsAtWork))
    .chain((0..4).map(Happening::PowerFailsAtTaking))
    .chain((0..8).map(Happening::PowerFailsAtUnlocking))
    .collect();
    let first = World::first(busy_answers);
    let mut known = HashSet::from([first.clone()]);
    let mut newest = vec![first];
    let mut reached = HashSet::new();
    let workers = available_parallelism().map_or(1, NonZero::get);
    while !newest.is_empty() {
        reached.extend(newest.iter().map(World::state));
        let share = newest.len().div_ceil(workers);
        let found: Vec<World> = scope(|scope| {
            let running: Vec<_> = newest
                .chunks(share)
                .map(|worlds| scope.spawn(|| all_after(worlds, &happenings)))
                .collect();
            running
                .into_iter()
                .flat_map(|worker| worker.join().unwrap())
                .collect()
        });
        newest = found
            .into_iter()
            .filter(|world| known.insert(world.clone()))
            .collect();
    }
    println!("{} states", known.len());
    assert_eq!(reached.len(), 6, "only {reached:?} were reached");
}

#[test]
fn every_order_of_events_keeps_every_text() {
    try_every_order(None, None);
}

#[test]
fn every_order_with_locking_keeps_every_text() {
    try_every_order(Some(Happening::Locks), Some(1));
}
