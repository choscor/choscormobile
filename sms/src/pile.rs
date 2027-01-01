use crate::body::Place;
use crate::time::Moment;
use crate::transfer::Deliver;
use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;

pub const MOST_KEPT: usize = 500;
pub const SECONDS_UNTIL_SHOWN_WITH_GAPS: i64 = 24 * 60 * 60;
const MOST_SECONDS_BETWEEN_PARTS: u64 = 60 * 60;
const REMEMBERED: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Kept {
    pub record: u32,
    pub message: Deliver,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Text {
    pub parts: Vec<Kept>,
    pub is_whole: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pile {
    kept: Vec<Kept>,
    taken: VecDeque<Deliver>,
    next_record: u32,
}

impl Pile {
    pub fn new(kept: Vec<Kept>, first_unused: u32) -> Self {
        let after_kept = kept.iter().map(|kept| kept.record + 1).max();
        Self {
            next_record: after_kept.unwrap_or(0).max(first_unused),
            kept,
            taken: VecDeque::new(),
        }
    }

    pub fn knows(&self, message: &Deliver) -> bool {
        let kept = self.kept.iter().map(|kept| &kept.message);
        kept.chain(&self.taken).any(|known| known == message)
    }

    pub const fn has_room(&self) -> bool {
        self.kept.len() < MOST_KEPT
    }

    pub const fn next_record(&self) -> u32 {
        self.next_record
    }

    pub fn add(&mut self, kept: Kept) {
        self.next_record = kept.record + 1;
        self.kept.push(kept);
    }

    pub fn next_text(&self, now: i64) -> Option<Text> {
        self.next_whole().or_else(|| {
            let late = self.kept.iter().find(|kept| {
                kept.message.sent_at.is_none_or(|sent_at| {
                    now - sent_at.unix_seconds >= SECONDS_UNTIL_SHOWN_WITH_GAPS
                })
            })?;
            Some(self.text_with(late))
        })
    }

    fn next_whole(&self) -> Option<Text> {
        self.kept
            .iter()
            .filter(|kept| {
                kept.message
                    .body
                    .place()
                    .is_none_or(|place| place.number == 1)
            })
            .map(|first| self.text_with(first))
            .find(|text| text.is_whole)
    }

    pub fn forget(&mut self, text: &Text) {
        self.kept
            .retain(|kept| text.parts.iter().all(|part| part.record != kept.record));
        for part in &text.parts {
            if self.taken.len() == REMEMBERED {
                self.taken.pop_front();
            }
            self.taken.push_back(part.message);
        }
    }

    fn text_with(&self, one: &Kept) -> Text {
        let Some(wanted) = one.message.body.place() else {
            return Text {
                parts: vec![*one],
                is_whole: true,
            };
        };
        let mut parts = vec![None; usize::from(wanted.parts)];
        for kept in &self.kept {
            let Some(place) = kept.message.body.place() else {
                continue;
            };
            let belongs = kept.message.from == one.message.from
                && place
                    == (Place {
                        number: place.number,
                        ..wanted
                    })
                && are_close(kept.message.sent_at, one.message.sent_at);
            if belongs && let Some(part) = parts.get_mut(usize::from(place.number) - 1) {
                part.get_or_insert(*kept);
            }
        }
        if let Some(part) = parts.get_mut(usize::from(wanted.number) - 1) {
            *part = Some(*one);
        }
        Text {
            is_whole: parts.iter().all(Option::is_some),
            parts: parts.into_iter().flatten().collect(),
        }
    }
}

const fn are_close(one: Option<Moment>, other: Option<Moment>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => {
            one.unix_seconds.abs_diff(other.unix_seconds) <= MOST_SECONDS_BETWEEN_PARTS
        }
        _ => true,
    }
}
