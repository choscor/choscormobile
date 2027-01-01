use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_package::{Face, LiveCard, Widget};

use crate::preferences::MILLISECONDS_PER_MINUTE;
use crate::{App, AppError};

pub(crate) struct Shown {
    name: String,
    face: Face,
    since: Option<u32>,
}

impl App {
    pub fn show_widgets(&mut self, widgets: &[u8]) {
        for before in core::mem::take(&mut self.shown) {
            self.screen.remove_frame(&before.name);
        }
        let widgets = Widget::read_all(widgets).unwrap_or_default();
        let shown = widgets.into_iter().filter_map(|widget| {
            Some(Shown {
                face: widget.faces.into_iter().next()?,
                name: widget.name,
                since: None,
            })
        });
        self.shown = shown.collect();
        self.turn_widgets();
    }

    pub fn show_cards(&mut self, cards: Vec<LiveCard>) -> Result<(), AppError> {
        let before = core::mem::replace(&mut self.cards, cards);
        self.remove_cards(&before);
        for card in core::mem::take(&mut self.cards) {
            let mut views = card.views.iter();
            if views.all(|(name, view)| self.add_frame(name, view).is_ok()) {
                self.cards.push(card);
            } else {
                self.remove_cards(&[card]);
            }
        }
        self.tell_about_cards()
    }

    fn remove_cards(&mut self, cards: &[LiveCard]) {
        for (name, _) in cards.iter().flat_map(|card| &card.views) {
            self.screen.remove_frame(name);
        }
    }

    fn tell_about_cards(&mut self) -> Result<(), AppError> {
        let now = self.minute();
        let has_ended = |card: &mut LiveCard| card.ends.is_some_and(|ends| ends <= now);
        let ended: Vec<LiveCard> = self.cards.extract_if(.., has_ended).collect();
        self.remove_cards(&ended);
        let about: String = self.cards.iter().map(|card| card.about.as_str()).collect();
        self.tell("live", &about)
    }

    pub(crate) fn end_cards(&mut self) -> Result<(), AppError> {
        let now = self.minute();
        let mut ends = self.cards.iter().filter_map(|card| card.ends);
        if ends.any(|ends| ends <= now) {
            self.tell_about_cards()
        } else {
            Ok(())
        }
    }

    pub(crate) fn turn_widgets(&mut self) {
        let now = self.minute();
        let mut turned = Vec::new();
        for shown in &mut self.shown {
            let Some(moment) = shown.face.at(now) else {
                continue;
            };
            if shown.since.replace(moment.minute) != Some(moment.minute) {
                turned.push((shown.name.clone(), moment.view.clone()));
            }
        }
        for (name, view) in turned {
            if self.add_frame(&name, &view).is_err() {
                self.screen.remove_frame(&name);
            }
        }
    }

    pub(crate) fn until_widgets_turn(&self) -> Option<u32> {
        let now = self.minute();
        let next = self
            .shown
            .iter()
            .filter_map(|shown| shown.face.next_change(now))
            .chain(self.cards.iter().filter_map(|card| card.ends))
            .min()?;
        let wait = u64::from(next) * MILLISECONDS_PER_MINUTE;
        u32::try_from(wait.saturating_sub(self.clock.milliseconds)).ok()
    }

    #[must_use]
    pub fn minute(&self) -> u32 {
        u32::try_from(self.clock.milliseconds / MILLISECONDS_PER_MINUTE).unwrap_or(u32::MAX)
    }
}
