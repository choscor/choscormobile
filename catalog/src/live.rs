use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use choscormobile_package::{LiveCard, MOST_LIVE_BYTES, Widget};

pub const MOST_LIVE_APPS: usize = 3;
const LONGEST_HEAD: usize = 8;
pub const MOST_LIVE_SET_BYTES: usize = MOST_LIVE_APPS * (LONGEST_HEAD + MOST_LIVE_BYTES);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Live(Vec<(u32, Vec<u8>)>);

impl Live {
    pub fn show(&mut self, app: u32, cards: &[u8]) -> bool {
        if self
            .0
            .iter()
            .any(|(known, shown)| *known == app && shown == cards)
        {
            return false;
        }
        let was_shown = self.forget(app);
        let is_shown = read(cards).is_some_and(|cards| cards.iter().any(has_face));
        if is_shown {
            self.0.truncate(MOST_LIVE_APPS - 1);
            self.0.insert(0, (app, cards.to_vec()));
        }
        was_shown || is_shown
    }

    pub fn forget(&mut self, app: u32) -> bool {
        let before = self.0.len();
        self.0.retain(|(known, _)| *known != app);
        self.0.len() < before
    }

    #[must_use]
    pub fn pack(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for (app, cards) in &self.0 {
            bytes.extend(app.to_le_bytes());
            bytes.extend(u32::try_from(cards.len()).unwrap_or(u32::MAX).to_le_bytes());
            bytes.extend(cards);
        }
        bytes
    }

    #[must_use]
    pub fn unpack(mut bytes: &[u8]) -> Option<Self> {
        let mut live = Self::default();
        while !bytes.is_empty() {
            let (app, rest) = bytes.split_first_chunk()?;
            let (length, rest) = rest.split_first_chunk()?;
            let (app, length) = (u32::from_le_bytes(*app), u32::from_le_bytes(*length));
            let (cards, rest) = rest.split_at_checked(usize::try_from(length).ok()?)?;
            let is_known = live.0.iter().any(|(known, _)| *known == app);
            if is_known || live.0.len() >= MOST_LIVE_APPS || !read(cards)?.iter().any(has_face) {
                return None;
            }
            live.0.push((app, cards.to_vec()));
            bytes = rest;
        }
        Some(live)
    }

    #[must_use]
    pub fn cards(&self) -> Vec<LiveCard> {
        let mut all = Vec::new();
        for (app, cards) in &self.0 {
            for (index, card) in read(cards).unwrap_or_default().into_iter().enumerate() {
                let mut views = Vec::new();
                let mut extents = String::new();
                let mut ends = None;
                for face in card.faces {
                    let Some(moment) = face.moments.into_iter().next() else {
                        continue;
                    };
                    let extent = face.extent.name();
                    let comma = if extents.is_empty() { "" } else { "," };
                    extents.extend([comma, extent]);
                    ends = ends.max(Some(moment.minute));
                    views.push((format!("{app} {index} {extent}"), moment.view));
                }
                if !views.is_empty() {
                    all.push(LiveCard {
                        about: format!("{app}\t{index}\t{}\t{extents}\n", card.title),
                        ends: ends.filter(|minute| *minute > 0),
                        views,
                    });
                }
            }
        }
        all
    }
}

fn read(cards: &[u8]) -> Option<Vec<Widget>> {
    Widget::read_live(cards)
}

fn has_face(card: &Widget) -> bool {
    card.faces.iter().any(|face| !face.moments.is_empty())
}
