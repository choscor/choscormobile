use crate::address::Address;
use crate::outgoing::MOST_PARTS;
use crate::reader::Reader;
use crate::transfer::{Delivery, Report};

pub const MOST_TRIES: u8 = 8;
pub const SENDING_BYTES: usize = 7 + 2 * MOST_PARTS as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Answer {
    Accepted { reference: u8 },
    TryLater,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Progress {
    Waiting { part: u8, tries: u8 },
    Asked { part: u8, tries: u8 },
    Sent,
    Failed,
    Unsure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sending {
    to: Address,
    parts: u8,
    progress: Progress,
    references: [Option<u8>; MOST_PARTS as usize],
    delivered: u16,
    is_undeliverable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    Waiting,
    Sent,
    Delivered,
    Failed,
    Unsure,
}

impl State {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Sent => "sent",
            Self::Delivered => "delivered",
            Self::Failed => "failed",
            Self::Unsure => "unsure",
        }
    }
}

impl Sending {
    pub fn new(to: Address, parts: u8) -> Option<Self> {
        (1..=MOST_PARTS).contains(&parts).then_some(Self {
            to,
            parts,
            progress: Progress::Waiting { part: 0, tries: 0 },
            references: [None; MOST_PARTS as usize],
            delivered: 0,
            is_undeliverable: false,
        })
    }

    pub(crate) fn to_bytes(self) -> [u8; SENDING_BYTES] {
        let (kind, part, tries) = match self.progress {
            Progress::Waiting { part, tries } => (0, part, tries),
            Progress::Asked { part, tries } => (1, part, tries),
            Progress::Sent => (2, 0, 0),
            Progress::Failed => (3, 0, 0),
            Progress::Unsure => (4, 0, 0),
        };
        let [low, high] = self.delivered.to_le_bytes();
        let first = [
            self.parts,
            kind,
            part,
            tries,
            low,
            high,
            self.is_undeliverable.into(),
        ];
        let references = self
            .references
            .iter()
            .flat_map(|reference| [reference.is_some().into(), reference.unwrap_or(0)]);
        let mut bytes = [0; SENDING_BYTES];
        for (place, byte) in bytes.iter_mut().zip(first.into_iter().chain(references)) {
            *place = byte;
        }
        bytes
    }

    pub(crate) fn from_bytes(to: Address, bytes: &[u8; SENDING_BYTES]) -> Option<Self> {
        let mut reader = Reader(bytes);
        let [parts, kind, part, tries, low, high, is_undeliverable] = reader.array()?;
        let mut sending = Self::new(to, parts).filter(|_| part < parts)?;
        sending.progress = match kind {
            0 => Progress::Waiting { part, tries },
            1 => Progress::Asked { part, tries },
            2 => Progress::Sent,
            3 => Progress::Failed,
            4 => Progress::Unsure,
            _ => return None,
        };
        sending.delivered = u16::from_le_bytes([low, high]);
        sending.is_undeliverable = is_undeliverable != 0;
        for place in &mut sending.references {
            let [is_known, reference] = reader.array()?;
            *place = (is_known != 0).then_some(reference);
        }
        Some(sending)
    }

    pub const fn progress(&self) -> Progress {
        self.progress
    }

    pub const fn state(&self) -> State {
        match self.progress {
            Progress::Failed => State::Failed,
            _ if self.is_undeliverable => State::Failed,
            Progress::Waiting { .. } | Progress::Asked { .. } => State::Waiting,
            Progress::Unsure => State::Unsure,
            Progress::Sent if self.delivered.count_ones() == self.parts as u32 => State::Delivered,
            Progress::Sent => State::Sent,
        }
    }

    #[must_use]
    pub const fn asking(mut self) -> Option<(Self, u8)> {
        let Progress::Waiting { part, tries } = self.progress else {
            return None;
        };
        self.progress = Progress::Asked { part, tries };
        Some((self, part))
    }

    pub fn answered(&mut self, answer: Answer) {
        let Progress::Asked { part, tries } = self.progress else {
            return;
        };
        self.progress = match answer {
            Answer::Accepted { reference } => {
                if let Some(place) = self.references.get_mut(usize::from(part)) {
                    *place = Some(reference);
                }
                if part + 1 == self.parts {
                    Progress::Sent
                } else {
                    Progress::Waiting {
                        part: part + 1,
                        tries: 0,
                    }
                }
            }
            Answer::TryLater if tries + 1 < MOST_TRIES => Progress::Waiting {
                part,
                tries: tries + 1,
            },
            Answer::TryLater | Answer::Refused => Progress::Failed,
        };
    }

    pub const fn lost_the_answer(&mut self) {
        if matches!(self.progress, Progress::Asked { .. }) {
            self.progress = Progress::Unsure;
        }
    }

    pub fn reported(&mut self, report: &Report) -> bool {
        if report.to != self.to {
            return false;
        }
        let part = (0_u32..).zip(self.references).find(|&(part, reference)| {
            reference == Some(report.reference) && self.delivered & 1 << part == 0
        });
        let Some((part, _)) = part else {
            return false;
        };
        match report.delivery {
            Delivery::Delivered => self.delivered |= 1 << part,
            Delivery::Failed => self.is_undeliverable = true,
            Delivery::Unconfirmed | Delivery::StillTrying => {}
        }
        true
    }
}
