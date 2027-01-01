use alloc::vec::Vec;

use choscormobile_package::{Face, Widget};

use crate::App;
use crate::preferences::MILLISECONDS_PER_MINUTE;

pub(crate) struct Shown {
    name: alloc::string::String,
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
            .min()?;
        let wait = u64::from(next) * MILLISECONDS_PER_MINUTE;
        u32::try_from(wait.saturating_sub(self.clock.milliseconds)).ok()
    }

    #[must_use]
    pub fn minute(&self) -> u32 {
        u32::try_from(self.clock.milliseconds / MILLISECONDS_PER_MINUTE).unwrap_or(u32::MAX)
    }
}
