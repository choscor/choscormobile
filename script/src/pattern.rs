mod letters;
mod parse;
mod plan;
mod sets;

use crate::letters::Letters;
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use letters::{alike, canonical};
use sets::Set;

pub type Problem = &'static str;

pub use letters::is_word;

#[derive(Clone, Debug)]
enum Op {
    Letter(u32, bool),
    Any(bool),
    Set(Rc<Set>, bool),
    Start(bool),
    End(bool),
    Edge {
        is_not: bool,
        is_loose: bool,
    },
    Save(usize),
    Put(usize, usize),
    Clear(usize, usize),
    Split {
        first: usize,
        second: usize,
    },
    Jump(usize),
    Loop(Loop),
    Count(usize),
    Mark(usize),
    Moved {
        start: usize,
        counter: Option<(usize, usize)>,
    },
    Many {
        min: usize,
        max: usize,
        is_lazy: bool,
    },
    Back(Vec<u32>, bool),
    Look {
        is_not: bool,
        end: usize,
    },
    Behind(bool),
    Matched,
}

#[derive(Clone, Copy, Debug)]
struct Loop {
    counter: usize,
    min: usize,
    max: usize,
    is_lazy: bool,
    exit: usize,
}

pub struct Program {
    ops: Vec<Op>,
    slots: usize,
    pub groups: usize,
    pub names: Vec<(Letters, u32)>,
    is_unicode: bool,
}

pub type Span = Option<(usize, usize)>;

pub struct TooSlow;

const NOWHERE: usize = usize::MAX;
const MOST_WAITING: usize = 2_000_000;

enum Waiting {
    Branch {
        at: usize,
        place: usize,
    },
    Shrink {
        at: usize,
        low: usize,
        high: usize,
    },
    Grow {
        at: usize,
        place: usize,
        left: usize,
    },
    Restore {
        slot: usize,
        value: usize,
    },
}

struct Runner<'a> {
    program: &'a Program,
    text: &'a Letters,
    slots: Vec<usize>,
    waiting: Vec<Waiting>,
    steps: &'a mut u64,
}

pub fn check(body: &Letters, flags: &Letters) -> Result<(), Problem> {
    parse::read(body, flags, true).map(|_| ())
}

impl Program {
    pub fn new(body: &Letters, flags: &Letters) -> Result<Self, Problem> {
        let parsed = parse::read(body, flags, false)?;
        Ok(plan::plan(parsed))
    }

    pub fn run(
        &self,
        text: &Letters,
        from: usize,
        is_sticky: bool,
        steps: &mut u64,
    ) -> Result<Option<Vec<Span>>, TooSlow> {
        let mut runner = Runner {
            program: self,
            text,
            slots: vec![NOWHERE; self.slots],
            waiting: Vec::new(),
            steps,
        };
        let first = match self.ops.get(1) {
            Some(Op::Letter(letter, false)) => u16::try_from(*letter)
                .ok()
                .filter(|unit| !(0xD800..0xE000).contains(unit)),
            _ => None,
        };
        let is_fixed = matches!(self.ops.get(1), Some(Op::Start(false)));
        let mut place = from;
        loop {
            if !is_sticky && let Some(first) = first {
                let found = (place..text.len()).find(|place| text.at(*place) == Some(first));
                let Some(found) = found else {
                    return Ok(None);
                };
                place = found;
            }
            runner.slots.fill(NOWHERE);
            runner.waiting.clear();
            if runner.run(0, place)?.is_some() {
                let spans = runner.slots[..self.groups * 2].chunks(2);
                let spans = spans.map(|span| match *span {
                    [start, end] if start != NOWHERE && end != NOWHERE => Some((start, end)),
                    _ => None,
                });
                return Ok(Some(spans.collect()));
            }
            if is_sticky || is_fixed || place >= text.len() {
                return Ok(None);
            }
            place += 1;
            if self.is_unicode && is_inside(text, place) {
                place += 1;
            }
        }
    }
}

fn is_inside(text: &Letters, place: usize) -> bool {
    place > 0
        && matches!(text.at(place), Some(0xDC00..=0xDFFF))
        && matches!(text.at(place - 1), Some(0xD800..=0xDBFF))
}

impl Runner<'_> {
    fn next(&self, place: usize) -> Option<(u32, usize)> {
        if self.program.is_unicode {
            let (letter, size) = self.text.letter_at(place)?;
            return Some((letter, place + size));
        }
        self.text.at(place).map(|unit| (u32::from(unit), place + 1))
    }

    fn before(&self, place: usize) -> Option<(u32, usize)> {
        let last = place.checked_sub(1)?;
        if self.program.is_unicode && is_inside(self.text, last) {
            let (letter, _) = self.text.letter_at(last - 1)?;
            return Some((letter, last - 1));
        }
        self.text.at(last).map(|unit| (u32::from(unit), last))
    }

    fn single(&self, op: &Op, place: usize, is_back: bool) -> Option<usize> {
        let (letter, after) = if is_back {
            self.before(place)?
        } else {
            self.next(place)?
        };
        let is_unicode = self.program.is_unicode;
        let is_match = match op {
            Op::Letter(wanted, false) => *wanted == letter,
            Op::Letter(wanted, true) => canonical(letter, is_unicode) == *wanted,
            Op::Any(is_all) => *is_all || !letters::is_line_end(letter),
            Op::Set(set, false) => set.has(letter),
            Op::Set(set, true) => {
                alike(letter, is_unicode).any(|letter| set.ranges.has(letter)) != set.is_not
            }
            _ => false,
        };
        is_match.then_some(after)
    }

    fn put(&mut self, slot: usize, value: usize) {
        let old = core::mem::replace(&mut self.slots[slot], value);
        if old != value {
            self.waiting.push(Waiting::Restore { slot, value: old });
        }
    }

    fn fail(&mut self, base: usize, is_back: bool) -> Option<(usize, usize)> {
        while self.waiting.len() > base {
            match self.waiting.pop()? {
                Waiting::Branch { at, place } => return Some((at, place)),
                Waiting::Restore { slot, value } => self.slots[slot] = value,
                Waiting::Shrink { at, low, high } => {
                    let next = if is_back {
                        self.next(high).map(|(_, after)| after)
                    } else {
                        self.before(high).map(|(_, before)| before)
                    };
                    let high = next?;
                    if high != low {
                        self.waiting.push(Waiting::Shrink { at, low, high });
                    }
                    return Some((at, high));
                }
                Waiting::Grow { at, place, left } => {
                    let op = &self.program.ops[at - 1];
                    if let Some(place) = self.single(op, place, is_back) {
                        if left > 1 {
                            let left = left - 1;
                            self.waiting.push(Waiting::Grow { at, place, left });
                        }
                        return Some((at, place));
                    }
                }
            }
        }
        None
    }

    fn look(&mut self, at: usize, place: usize, is_not: bool) -> Result<bool, TooSlow> {
        let base = self.waiting.len();
        let is_found = self.run(at, place)?.is_some();
        if is_not && is_found {
            while self.waiting.len() > base {
                if let Some(Waiting::Restore { slot, value }) = self.waiting.pop() {
                    self.slots[slot] = value;
                }
            }
        } else if is_found {
            let mut kept = base;
            for place in base..self.waiting.len() {
                if matches!(self.waiting[place], Waiting::Restore { .. }) {
                    self.waiting.swap(kept, place);
                    kept += 1;
                }
            }
            self.waiting.truncate(kept);
        }
        Ok(is_found != is_not)
    }

    fn many(&mut self, at: usize, place: usize, is_back: bool) -> Option<usize> {
        let program = self.program;
        let Op::Many { min, max, is_lazy } = program.ops[at] else {
            return None;
        };
        let op = &program.ops[at + 1];
        let mut here = place;
        let mut count = 0;
        while count < min {
            here = self.single(op, here, is_back)?;
            count += 1;
        }
        let low = here;
        if is_lazy {
            if max > min {
                self.waiting.push(Waiting::Grow {
                    at: at + 2,
                    place: here,
                    left: max - min,
                });
            }
            return Some(here);
        }
        while count < max
            && let Some(after) = self.single(op, here, is_back)
        {
            here = after;
            count += 1;
        }
        *self.steps = self.steps.saturating_sub(here.abs_diff(place) as u64 / 8);
        if here != low {
            self.waiting.push(Waiting::Shrink {
                at: at + 2,
                low,
                high: here,
            });
        }
        Some(here)
    }

    fn back(&self, groups: &[u32], is_loose: bool, place: usize, is_back: bool) -> Option<usize> {
        let mut spans = groups.iter().map(|group| {
            let slot = *group as usize * 2;
            (self.slots[slot], self.slots[slot + 1])
        });
        let span = spans.find(|(start, end)| *start != NOWHERE && *end != NOWHERE);
        let Some((start, end)) = span else {
            return Some(place);
        };
        let length = end - start;
        let from = if is_back {
            place.checked_sub(length)?
        } else {
            place
        };
        if from + length > self.text.len() {
            return None;
        }
        let is_unicode = self.program.is_unicode;
        let is_same = (0..length).all(|step| {
            let (one, two) = (self.text.at(start + step), self.text.at(from + step));
            one == two
                || is_loose
                    && canonical(one.unwrap_or(0).into(), is_unicode)
                        == canonical(two.unwrap_or(0).into(), is_unicode)
        });
        is_same.then_some(if is_back { from } else { from + length })
    }

    fn is_edge(&self, place: usize, is_loose: bool) -> bool {
        let is_loose = is_loose && self.program.is_unicode;
        let before = place.checked_sub(1).and_then(|place| self.text.at(place));
        let is_word = |unit: Option<u16>| {
            unit.is_some_and(|unit| {
                is_word(unit.into()) || is_loose && matches!(unit, 0x17F | 0x212A)
            })
        };
        is_word(before) != is_word(self.text.at(place))
    }

    fn is_line(&self, place: Option<usize>, is_many: bool) -> bool {
        let unit = place.and_then(|place| self.text.at(place));
        unit.is_none_or(|unit| is_many && letters::is_line_end(unit.into()))
    }

    fn run(&mut self, mut at: usize, mut place: usize) -> Result<Option<usize>, TooSlow> {
        let base = self.waiting.len();
        let program = self.program;
        let mut is_back = false;
        loop {
            *self.steps = self.steps.saturating_sub(1);
            if *self.steps == 0 || self.waiting.len() > MOST_WAITING {
                return Err(TooSlow);
            }
            let next = match &program.ops[at] {
                op @ (Op::Letter(..) | Op::Any(_) | Op::Set(..)) => {
                    self.single(op, place, is_back).map(|place| (at + 1, place))
                }
                Op::Start(is_many) => self
                    .is_line(place.checked_sub(1), *is_many)
                    .then_some((at + 1, place)),
                Op::End(is_many) => self
                    .is_line(Some(place), *is_many)
                    .then_some((at + 1, place)),
                Op::Edge { is_not, is_loose } => {
                    (self.is_edge(place, *is_loose) != *is_not).then_some((at + 1, place))
                }
                Op::Save(slot) | Op::Mark(slot) => {
                    self.put(*slot, place);
                    Some((at + 1, place))
                }
                Op::Put(slot, value) => {
                    self.put(*slot, *value);
                    Some((at + 1, place))
                }
                Op::Count(slot) => {
                    self.put(*slot, self.slots[*slot] + 1);
                    Some((at + 1, place))
                }
                Op::Clear(first, last) => {
                    for slot in first * 2..last * 2 {
                        self.put(slot, NOWHERE);
                    }
                    Some((at + 1, place))
                }
                Op::Split { first, second } => {
                    let at = *second;
                    self.waiting.push(Waiting::Branch { at, place });
                    Some((*first, place))
                }
                Op::Jump(to) => Some((*to, place)),
                Op::Loop(here) => Some((self.turn(here, at, place), place)),
                Op::Moved { start, counter } => {
                    let is_needed = counter.is_some_and(|(slot, min)| self.slots[slot] <= min);
                    (self.slots[*start] != place || is_needed).then_some((at + 1, place))
                }
                Op::Many { .. } => self.many(at, place, is_back).map(|place| (at + 2, place)),
                Op::Back(groups, is_loose) => self
                    .back(groups, *is_loose, place, is_back)
                    .map(|place| (at + 1, place)),
                Op::Look { is_not, end } => {
                    let is_right = self.look(at + 1, place, *is_not)?;
                    is_right.then_some((*end, place))
                }
                Op::Behind(is_behind) => {
                    is_back = *is_behind;
                    Some((at + 1, place))
                }
                Op::Matched => return Ok(Some(place)),
            };
            match next.or_else(|| self.fail(base, is_back)) {
                Some(next) => (at, place) = next,
                None => return Ok(None),
            }
        }
    }

    fn turn(&mut self, here: &Loop, at: usize, place: usize) -> usize {
        let count = self.slots[here.counter];
        if count >= here.max {
            return here.exit;
        }
        if count >= here.min {
            if here.is_lazy {
                self.waiting.push(Waiting::Branch { at: at + 1, place });
                return here.exit;
            }
            self.waiting.push(Waiting::Branch {
                at: here.exit,
                place,
            });
        }
        at + 1
    }
}
