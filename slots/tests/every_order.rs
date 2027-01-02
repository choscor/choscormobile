use choscormobile_slots::Slot;
use choscormobile_slots::counter::{OneWayBits, WORDS, least_age, raise};
use choscormobile_slots::marks::{MOST_TRIES, Marks, count_try, mark_as_working};
use choscormobile_slots::order::{Copy, order_to_try};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct System {
    version: u32,
    age: u32,
    is_good: bool,
}

const SYSTEMS: [System; 5] = [
    system(1, 0, true),
    system(2, 0, false),
    system(3, 1, true),
    system(4, 1, false),
    system(5, 2, true),
];

const fn system(version: u32, age: u32, is_good: bool) -> System {
    System {
        version,
        age,
        is_good,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Stored {
    system: System,
    is_whole: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Bits<const COUNT: usize>([u32; COUNT]);

impl<const COUNT: usize> Bits<COUNT> {
    const ERASED: Self = Self([u32::MAX; COUNT]);
}

impl<const COUNT: usize> OneWayBits for Bits<COUNT> {
    fn read(&self, word: usize) -> u32 {
        self.0[word]
    }

    fn clear(&mut self, word: usize, kept: u32) {
        self.0[word] &= kept;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Phone {
    stored: [Option<Stored>; 2],
    marks: [Bits<2>; 2],
    counter: Bits<WORDS>,
    running: Option<Slot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Event {
    TurnOn,
    TurnOnAndLosePowerBeforeTheTryCounts,
    TurnOff,
    OpenTheStorage,
    LosePowerWhileMarking,
    PutInOtherSlot(System),
    Damage(Slot),
}

const EVENTS: [Event; 12] = [
    Event::TurnOn,
    Event::TurnOnAndLosePowerBeforeTheTryCounts,
    Event::TurnOff,
    Event::OpenTheStorage,
    Event::LosePowerWhileMarking,
    Event::PutInOtherSlot(SYSTEMS[0]),
    Event::PutInOtherSlot(SYSTEMS[1]),
    Event::PutInOtherSlot(SYSTEMS[2]),
    Event::PutInOtherSlot(SYSTEMS[3]),
    Event::PutInOtherSlot(SYSTEMS[4]),
    Event::Damage(Slot::First),
    Event::Damage(Slot::Second),
];

const fn has_not_failed(marks: Marks) -> bool {
    marks.works || marks.tries < MOST_TRIES
}

impl Phone {
    const fn new() -> Self {
        let first = Stored {
            system: SYSTEMS[0],
            is_whole: true,
        };
        Self {
            stored: [Some(first), None],
            marks: [Bits::ERASED; 2],
            counter: Bits::ERASED,
            running: None,
        }
    }

    fn can_start(&self, slot: Slot) -> bool {
        self.stored[slot.number()]
            .is_some_and(|stored| stored.is_whole && stored.system.age >= least_age(&self.counter))
    }

    fn marks_of(&self, slot: Slot) -> Marks {
        Marks::read(&self.marks[slot.number()])
    }

    fn turn_on(&mut self, loses_power: bool) {
        let copies = Slot::EVERY.map(|slot| {
            self.stored[slot.number()].map(|stored| Copy {
                version: stored.system.version,
                marks: self.marks_of(slot),
            })
        });
        let chosen = order_to_try(copies)
            .into_iter()
            .find(|slot| self.can_start(*slot));
        let Some(slot) = chosen.filter(|_| !loses_power) else {
            return;
        };
        if self.marks_of(slot).works {
            let age = self.stored[slot.number()].unwrap().system.age;
            assert!(raise(&mut self.counter, age));
        } else {
            count_try(&mut self.marks[slot.number()]);
        }
        self.running = Some(slot);
    }

    fn after(mut self, event: Event) -> Option<Self> {
        let running = self.running;
        let system_in = |slot: Slot| self.stored[slot.number()].unwrap().system;
        match (event, running) {
            (Event::TurnOn, None) => self.turn_on(false),
            (Event::TurnOnAndLosePowerBeforeTheTryCounts, None) => self.turn_on(true),
            (Event::TurnOff, Some(_)) => self.running = None,
            (Event::OpenTheStorage, Some(slot)) if system_in(slot).is_good => {
                assert!(mark_as_working(&mut self.marks[slot.number()]));
            }
            (Event::LosePowerWhileMarking, Some(slot)) if system_in(slot).is_good => {
                self.marks[slot.number()].0[1] &= 0x00FF_FFFF;
                self.running = None;
            }
            (Event::PutInOtherSlot(system), Some(slot))
                if self.marks_of(slot).works && system.version > system_in(slot).version =>
            {
                let other = slot.other().number();
                self.stored[other] = Some(Stored {
                    system,
                    is_whole: true,
                });
                self.marks[other] = Bits::ERASED;
            }
            (Event::Damage(slot), None) => self.stored[slot.number()].as_mut()?.is_whole = false,
            _ => return None,
        }
        Some(self)
    }

    fn broken_rule(&self, event: Event, after: &Self) -> Option<&'static str> {
        let least = least_age(&self.counter);
        if least_age(&after.counter) < least {
            return Some("the least age went back");
        }
        if event != Event::TurnOn {
            return None;
        }
        let can_start = Slot::EVERY.map(|slot| self.can_start(slot));
        let Some(started) = after.running else {
            return can_start
                .contains(&true)
                .then_some("a whole copy was there, and nothing started");
        };
        if !can_start[started.number()] {
            return Some("a damaged or too old copy started");
        }
        let other = started.other();
        if !can_start[other.number()] {
            return None;
        }
        let [marks, other_marks] = [started, other].map(|slot| self.marks_of(slot));
        if !has_not_failed(marks) && has_not_failed(other_marks) {
            return Some("a copy that failed started again");
        }
        let [version, other_version] =
            [started, other].map(|slot| self.stored[slot.number()].unwrap().system.version);
        (has_not_failed(marks) == has_not_failed(other_marks) && version < other_version)
            .then_some("the older of two copies started")
    }

    fn ends_up_working(mut self) -> bool {
        let good = |slot: &Slot| {
            self.can_start(*slot)
                && self.stored[slot.number()].is_some_and(|stored| stored.system.is_good)
                && has_not_failed(self.marks_of(*slot))
        };
        if !Slot::EVERY.iter().any(good) {
            return true;
        }
        for _ in 0..=MOST_TRIES {
            self.running = None;
            self.turn_on(false);
            if let Some(next) = self.after(Event::OpenTheStorage) {
                return next.marks_of(next.running.unwrap()).works;
            }
        }
        false
    }
}

#[test]
fn every_order_of_events_keeps_the_phone_startable_and_never_goes_back() {
    let start = Phone::new();
    let mut seen = HashMap::from([(start, None)]);
    let mut waiting = VecDeque::from([start]);
    let mut started = HashSet::new();
    while let Some(phone) = waiting.pop_front() {
        assert!(
            phone.ends_up_working(),
            "the phone is stuck in {phone:?} after {:?}",
            seen[&phone]
        );
        for event in EVENTS {
            let Some(after) = phone.after(event) else {
                continue;
            };
            assert_eq!(
                phone.broken_rule(event, &after),
                None,
                "{event:?} in {phone:?}"
            );
            if event == Event::TurnOn {
                let system = after
                    .running
                    .map(|slot| after.stored[slot.number()].unwrap().system.version);
                let works = after.running.map(|slot| after.marks_of(slot).works);
                started.insert((system, works, least_age(&after.counter)));
            }
            if after
                .marks
                .iter()
                .all(|marks| Marks::read(marks).tries <= MOST_TRIES + 1)
            {
                seen.entry(after).or_insert_with(|| {
                    waiting.push_back(after);
                    Some(event)
                });
            }
        }
    }
    println!("{} states", seen.len());
    for system in SYSTEMS {
        let ways = |works| {
            started.iter().any(|(version, marked, _)| {
                *version == Some(system.version) && *marked == Some(works)
            })
        };
        assert!(ways(false), "{system:?} never had a try");
        assert_eq!(ways(true), system.is_good, "{system:?}");
    }
    assert!(started.iter().any(|(system, _, _)| system.is_none()));
    assert!((0..=2).all(|age| started.iter().any(|(_, _, least)| *least == age)));
}

#[test]
fn marks_written_by_anyone_never_keep_a_whole_copy_from_starting() {
    let words = [0, 1, 0xFF, u32::MAX << 3, u32::MAX << 2, u32::MAX];
    let marks: Vec<_> = words
        .iter()
        .flat_map(|tries| words.map(|works| Marks::read(&Bits([*tries, works]))))
        .collect();
    for first in &marks {
        for second in &marks {
            for versions in [[1, 2], [2, 2], [2, 1]] {
                let copies =
                    [(versions[0], first), (versions[1], second)].map(|(version, marks)| {
                        Some(Copy {
                            version,
                            marks: *marks,
                        })
                    });
                let mut order = order_to_try(copies);
                order.sort_by_key(|slot| slot.number());
                assert_eq!(order, Slot::EVERY);
            }
        }
    }
}

#[test]
fn a_copy_that_works_goes_before_the_same_version_on_trial() {
    let copy = |works| {
        Some(Copy {
            version: 7,
            marks: Marks { tries: 1, works },
        })
    };
    assert_eq!(
        order_to_try([copy(false), copy(true)]),
        [Slot::Second, Slot::First]
    );
    assert_eq!(order_to_try([copy(true), copy(false)]), Slot::EVERY);
    assert_eq!(
        order_to_try([None, copy(false)]),
        [Slot::Second, Slot::First]
    );
}
