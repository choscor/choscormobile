use alloc::string::String;
use alloc::vec::Vec;

use super::{Tab, Wish};
use crate::css::selectors::input_kind;
use crate::dom::NodeId;
use crate::forms::{self, Sending};
use crate::scripts::is_typed;

impl Tab {
    fn typing_wish(&self, id: NodeId) -> Option<Wish> {
        let element = self.page.document.element(id)?;
        if element.attribute("readonly").is_some() || !is_typed(element) {
            return None;
        }
        let kind = input_kind(element);
        Some(Wish::Type {
            text: self.page.matcher().value(id, element),
            is_secret: kind == "password",
            is_long: element.is("textarea"),
            kind: element.attribute("inputmode").map_or(kind, String::from),
        })
    }

    pub(super) fn focus(&mut self, id: NodeId) {
        let Some(wish) = self.typing_wish(id) else {
            return;
        };
        if self.stage.is_some() {
            self.with_stage(|stage, now| stage.focus(Some(id), now));
        } else {
            self.page.situation.focused = Some(id);
        }
        if self.page.situation.focused == Some(id) {
            self.page.situation.shows_focus = true;
            self.page.touch();
            self.type_in(id, wish);
        }
    }

    pub(super) fn show_typing(&mut self, id: NodeId) {
        if let Some(wish) = self.typing_wish(id) {
            self.type_in(id, wish);
        }
    }

    fn type_in(&mut self, id: NodeId, wish: Wish) {
        if let Wish::Type { text, .. } = &wish {
            self.typing = Some((id, text.clone()));
        }
        self.typing_in = None;
        self.wishes.push(wish);
    }

    pub(super) fn show_written(&mut self, id: NodeId) {
        let now = self.page.value_of(id);
        if self
            .typing
            .as_ref()
            .is_some_and(|(known, text)| *known == id && *text != now)
            && let Some(wish) = self.typing_wish(id)
        {
            self.type_in(id, wish);
        }
    }

    pub fn stop_typing(&mut self) {
        if let Some(tab) = self.typing_child() {
            tab.stop_typing();
            self.typing_in = None;
            return;
        }
        self.stop_typing_here();
    }

    fn stop_typing_here(&mut self) {
        self.typing = None;
        if self.stage.is_some() {
            self.with_stage(|stage, now| stage.focus(None, now));
        } else if self.page.situation.focused.take().is_some() {
            self.page.touch();
        }
    }

    pub(super) fn unfocus(&mut self) {
        if let Some(tab) = self.typing_child() {
            tab.unfocus();
            self.typing_in = None;
            self.wishes.push(Wish::StopTyping);
        }
        self.unfocus_here();
    }

    pub(super) fn unfocus_here(&mut self) {
        if self.page.situation.focused.is_some() {
            self.hide_typing();
            self.stop_typing_here();
        }
    }

    pub(super) fn hide_typing(&mut self) {
        if self.typing.take().is_some() {
            self.wishes.push(Wish::StopTyping);
        }
    }

    pub fn write(&mut self, text: &str) {
        if let Some(tab) = self.typing_child() {
            tab.write(text);
            return;
        }
        let Some(id) = self.page.situation.focused else {
            return;
        };
        let most = self.page.document.element(id).and_then(|element| {
            let most = element.attribute("maxlength")?;
            most.trim().parse::<usize>().ok()
        });
        let text = text.chars().take(most.unwrap_or(usize::MAX)).collect();
        let text: String = text;
        if let Some((_, known)) = &mut self.typing {
            known.clone_from(&text);
        }
        if self.stage.is_some() {
            self.with_stage(|stage, now| stage.changed(id, Some(&text), now));
        } else {
            self.page.write(id, &text);
            self.page.touch();
        }
    }

    pub fn enter(&mut self) {
        if let Some(tab) = self.typing_child() {
            tab.enter();
            return;
        }
        let Some(id) = self.page.situation.focused else {
            return;
        };
        let goes_on = self.with_stage(|stage, now| stage.enter(id, now));
        self.unfocus();
        if goes_on == Some(false) {
            return;
        }
        let is_input = self.page.document.element(id);
        if is_input.is_some_and(|element| element.is("input")) {
            let button = forms::form_of(&self.page.document, id).and_then(|form| {
                let mut controls = forms::controls(&self.page.document, form).into_iter();
                controls.find(|control| forms::submits(&self.page.document, *control))
            });
            self.submit(button.unwrap_or(id));
        }
    }

    pub(super) fn offer(&mut self, id: NodeId) {
        let document = &self.page.document;
        let options = forms::options(document, id).into_iter();
        let options: Vec<String> = options.map(|id| forms::words(document, id)).collect();
        let chosen = self.page.picked(id).unwrap_or(0);
        self.choosing = Some(id);
        self.typing_in = None;
        self.wishes.push(Wish::Choose { options, chosen });
    }

    pub fn choose(&mut self, place: usize) {
        if let Some(tab) = self.typing_child() {
            tab.choose(place);
            return;
        }
        if let Some(id) = self.choosing.take() {
            self.page.pick(id, Some(place));
            self.page.touch();
            self.with_stage(|stage, now| stage.changed(id, None, now));
        }
    }

    pub(super) fn reset(&mut self, button: NodeId) {
        if let Some(form) = forms::form_of(&self.page.document, button) {
            self.page.reset(form);
            self.page.touch();
        }
    }

    pub(super) fn submit(&mut self, button: NodeId) {
        let Some(form) = forms::form_of(&self.page.document, button) else {
            return;
        };
        if self.stage.is_some() {
            self.with_stage(|stage, now| stage.submit(form, button, now));
            return;
        }
        let skips = self.page.setting(form, button, "novalidate").is_some();
        if !skips && let Some(wrong) = self.page.first_wrong(form) {
            self.reveal(wrong);
            self.focus(wrong);
            return;
        }
        self.send(form, button);
    }

    pub(super) fn send(&mut self, form: NodeId, button: NodeId) {
        if !self.page.family.freedom.sends_forms {
            return;
        }
        let aim = self.aim(form);
        let wish = match self.page.sending(form, button, &self.address) {
            Some(Sending::Open(address)) => Wish::Open(address),
            Some(Sending::Send {
                address,
                kind,
                body,
            }) => Wish::Send {
                address,
                kind,
                body,
            },
            None => return,
        };
        self.leave_for(wish, &aim);
    }
}
