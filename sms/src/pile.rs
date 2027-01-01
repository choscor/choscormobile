use crate::body::Place;
use crate::time::Moment;
use crate::transfer::Deliver;
use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;

pub const MOST_KEPT: usize = 500;
pub const SECONDS_UNTIL_SHOWN_WITH_GAPS: i64 = 24 * 60 * 60;
const MOST_SECONDS_BETWEEN_PARTS: u64 = 60 * 60;
pub const MOST_REMEMBERED: usize = 16;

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
    taken: VecDeque<Kept>,
    next_record: u32,
}

impl Text {
    pub fn key(&self) -> Option<u32> {
        self.parts.first().map(|part| part.record)
    }
}

impl Pile {
    pub fn new(kept: Vec<Kept>, taken: VecDeque<Kept>, first_unused: u32) -> Self {
        let known = kept.iter().chain(&taken);
        let after_kept = known.map(|kept| kept.record + 1).max();
        Self {
            next_record: after_kept.unwrap_or(0).max(first_unused),
            kept,
            taken,
        }
    }

    pub fn hide(&mut self) {
        self.kept = Vec::new();
        self.taken = VecDeque::new();
    }

    pub fn show(&mut self, kept: Vec<Kept>, taken: VecDeque<Kept>, first_unused: u32) {
        *self = Self::new(kept, taken, first_unused.max(self.next_record));
    }

    pub fn knows(&self, message: &Deliver) -> bool {
        let mut known = self.kept.iter().chain(&self.taken);
        known.any(|known| known.message == *message)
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

    pub fn waiting(&self) -> usize {
        self.whole().count()
    }

    fn next_whole(&self) -> Option<Text> {
        self.whole().next()
    }

    fn whole(&self) -> impl Iterator<Item = Text> {
        self.kept
            .iter()
            .filter(|kept| {
                kept.message
                    .body
                    .place()
                    .is_none_or(|place| place.number == 1)
            })
            .map(|first| self.text_with(first))
            .filter(|text| text.is_whole)
    }

    pub fn make_room_to_remember(&mut self, text: &Text) -> Vec<u32> {
        let extra = (self.taken.len() + text.parts.len()).saturating_sub(MOST_REMEMBERED);
        let oldest = extra.min(self.taken.len());
        self.taken.drain(..oldest).map(|kept| kept.record).collect()
    }

    pub fn taken_with(&self, text: &Text) -> Vec<u32> {
        let taken = self.taken.iter().chain(&text.parts);
        taken.map(|kept| kept.record).collect()
    }

    pub fn forget(&mut self, text: &Text) {
        self.kept
            .retain(|kept| text.parts.iter().all(|part| part.record != kept.record));
        self.taken.extend(&text.parts);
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
