use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use super::{Tab, Wish};
use crate::address;
use crate::css::selectors::{Matcher, input_kind};
use crate::dom::{Document, Element, NodeId};

const SPLIT: &str = "----ChoscorMobileForm7d1f0c5a9e";

fn lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

fn escaped(text: &str) -> String {
    let mut out = String::new();
    for byte in lines(text).bytes() {
        match byte {
            b' ' => out.push('+'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(char::from(byte));
            }
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

fn joined(entries: &[(String, String)]) -> String {
    let pairs: Vec<String> = entries
        .iter()
        .map(|(name, value)| format!("{}={}", escaped(name), escaped(value)))
        .collect();
    pairs.join("&")
}

fn parts(entries: &[(String, String)]) -> Vec<u8> {
    let quoted = |name: &str| lines(name).replace("\r\n", "%0D%0A").replace('"', "%22");
    let mut out = String::new();
    for (name, value) in entries {
        let _ = write!(
            out,
            "--{SPLIT}\r\nContent-Disposition: form-data; name=\"{}\"\r\n\r\n{}\r\n",
            quoted(name),
            lines(value)
        );
    }
    let _ = write!(out, "--{SPLIT}--\r\n");
    out.into_bytes()
}

impl Tab {
    const fn matcher(&self) -> Matcher<'_> {
        Matcher {
            document: &self.page.document,
            situation: &self.page.situation,
        }
    }

    pub(super) fn focus(&mut self, id: NodeId) {
        let Some(element) = self.page.document.element(id) else {
            return;
        };
        if element.attribute("readonly").is_some() {
            return;
        }
        let kind = input_kind(element);
        let wish = Wish::Type {
            text: self.matcher().value(id, element),
            is_secret: kind == "password",
            is_long: element.is("textarea"),
            kind: element.attribute("inputmode").map_or(kind, String::from),
        };
        self.page.situation.focused = Some(id);
        self.page.situation.shows_focus = true;
        self.wishes.push(wish);
        self.is_stale = true;
    }

    pub const fn stop_typing(&mut self) {
        if self.page.situation.focused.take().is_some() {
            self.is_stale = true;
        }
    }

    pub(super) fn unfocus(&mut self) {
        if self.page.situation.focused.take().is_some() {
            self.wishes.push(Wish::StopTyping);
            self.is_stale = true;
        }
    }

    pub fn write(&mut self, text: &str) {
        let Some(id) = self.page.situation.focused else {
            return;
        };
        let most = self.page.document.element(id).and_then(|element| {
            let most = element.attribute("maxlength")?;
            most.trim().parse::<usize>().ok()
        });
        let text = text.chars().take(most.unwrap_or(usize::MAX)).collect();
        self.page.situation.values.insert(id, text);
        self.is_stale = true;
    }

    pub fn enter(&mut self) {
        let Some(id) = self.page.situation.focused else {
            return;
        };
        self.unfocus();
        let is_input = self.page.document.element(id);
        if is_input.is_some_and(|element| element.is("input")) {
            let button = self.form(id).and_then(|form| {
                let mut controls = self.controls(form).into_iter();
                controls.find(|control| self.submits(*control))
            });
            self.submit(button.unwrap_or(id));
        }
    }

    fn submits(&self, id: NodeId) -> bool {
        self.page.document.element(id).is_some_and(|element| {
            element.is("button") && element.attribute("type").unwrap_or("submit") == "submit"
                || matches!(input_kind(element).as_str(), "submit" | "image")
        })
    }

    pub(super) fn labelled(&self, id: NodeId, label: &Element) -> Option<NodeId> {
        let document = &self.page.document;
        if let Some(name) = label.attribute("for") {
            return document.descendants(Document::ROOT).find(|id| {
                document
                    .element(*id)
                    .is_some_and(|element| element.attribute("id") == Some(name))
            });
        }
        document.descendants(id).find(|id| {
            document.element(*id).is_some_and(|element| {
                ["input", "select", "textarea", "button"]
                    .iter()
                    .any(|name| element.is(name))
            })
        })
    }

    fn form(&self, id: NodeId) -> Option<NodeId> {
        let document = &self.page.document;
        let is_form = |id: &NodeId| {
            document
                .element(*id)
                .is_some_and(|element| element.is("form"))
        };
        if let Some(name) = document.element(id)?.attribute("form") {
            return document.descendants(Document::ROOT).find(|id| {
                is_form(id)
                    && document
                        .element(*id)
                        .is_some_and(|element| element.attribute("id") == Some(name))
            });
        }
        let mut up = core::iter::successors(document.parent(id), |at| document.parent(*at));
        up.find(is_form)
    }

    fn controls(&self, form: NodeId) -> Vec<NodeId> {
        let document = &self.page.document;
        let all = document.descendants(Document::ROOT).filter(|id| {
            document.element(*id).is_some_and(|element| {
                ["input", "select", "textarea", "button"]
                    .iter()
                    .any(|name| element.is(name))
            })
        });
        all.filter(|id| self.form(*id) == Some(form)).collect()
    }

    pub(super) fn check(&mut self, id: NodeId, element: &Element) {
        let is_radio = input_kind(element) == "radio";
        let is_on = is_radio || !self.matcher().is_checked(id, element);
        if is_radio && let Some(name) = element.attribute("name") {
            let form = self.form(id);
            let document = &self.page.document;
            let others: Vec<NodeId> = document
                .descendants(Document::ROOT)
                .filter(|other| {
                    document.element(*other).is_some_and(|other| {
                        input_kind(other) == "radio" && other.attribute("name") == Some(name)
                    }) && self.form(*other) == form
                })
                .collect();
            for other in others {
                self.page.situation.checked.insert(other, false);
            }
        }
        self.page.situation.checked.insert(id, is_on);
        self.is_stale = true;
    }

    fn options(&self, select: NodeId) -> Vec<NodeId> {
        let document = &self.page.document;
        let options = document.descendants(select).filter(|id| {
            document
                .element(*id)
                .is_some_and(|element| element.is("option"))
        });
        options.collect()
    }

    fn picked(&self, options: &[NodeId]) -> Option<usize> {
        options.iter().position(|id| {
            let element = self.page.document.element(*id);
            element.is_some_and(|element| self.matcher().is_checked(*id, element))
        })
    }

    fn words(&self, option: NodeId) -> String {
        let text = self.page.document.text(option);
        let words: Vec<&str> = text.split_whitespace().collect();
        words.join(" ")
    }

    pub(super) fn offer(&mut self, id: NodeId) {
        let options = self.options(id);
        let chosen = self.picked(&options).unwrap_or(0);
        let options = options.iter().map(|option| self.words(*option)).collect();
        self.choosing = Some(id);
        self.wishes.push(Wish::Choose { options, chosen });
    }

    pub fn choose(&mut self, place: usize) {
        let Some(id) = self.choosing.take() else {
            return;
        };
        let options = self.options(id);
        let Some(chosen) = options.get(place).copied() else {
            return;
        };
        for option in options {
            let is_chosen = option == chosen;
            self.page.situation.checked.insert(option, is_chosen);
        }
        self.is_stale = true;
    }

    pub(super) fn reset(&mut self, button: NodeId) {
        let Some(form) = self.form(button) else {
            return;
        };
        for id in self.controls(form) {
            self.page.situation.values.remove(&id);
            self.page.situation.checked.remove(&id);
            for option in self.options(id) {
                self.page.situation.checked.remove(&option);
            }
        }
        self.is_stale = true;
    }

    fn entries(&self, form: NodeId, button: NodeId) -> Vec<(String, String)> {
        let mut entries = Vec::new();
        let matcher = self.matcher();
        for id in self.controls(form) {
            let Some(element) = self.page.document.element(id) else {
                continue;
            };
            let name = element.attribute("name").unwrap_or_default();
            if name.is_empty() || matcher.is_disabled(id, element) {
                continue;
            }
            let name = String::from(name);
            if element.is("select") {
                let options = self.options(id);
                let is_many = element.attribute("multiple").is_some();
                let first = self.picked(&options);
                let first = first.or((!is_many && !options.is_empty()).then_some(0));
                for (place, option) in options.iter().enumerate() {
                    let Some(element) = self.page.document.element(*option) else {
                        continue;
                    };
                    let is_picked = if is_many {
                        matcher.is_checked(*option, element)
                    } else {
                        Some(place) == first
                    };
                    if is_picked {
                        let value = element.attribute("value").map(String::from);
                        let value = value.unwrap_or_else(|| self.words(*option));
                        entries.push((name.clone(), value));
                    }
                }
                continue;
            }
            let value = matcher.value(id, element);
            match input_kind(element).as_str() {
                "checkbox" | "radio" => {
                    if matcher.is_checked(id, element) {
                        let has_value = element.attribute("value").is_some();
                        entries.push((name, if has_value { value } else { "on".into() }));
                    }
                }
                "submit" if id != button => {}
                "image" if id == button => {
                    entries.push((format!("{name}.x"), "0".into()));
                    entries.push((format!("{name}.y"), "0".into()));
                }
                "image" | "button" | "reset" | "file" => {}
                _ if element.is("button") && id != button => {}
                _ => entries.push((name, value)),
            }
        }
        entries
    }

    fn first_wrong(&self, form: NodeId) -> Option<NodeId> {
        let matcher = self.matcher();
        self.controls(form).into_iter().find(|id| {
            let element = self.page.document.element(*id);
            element.is_some_and(|element| {
                !matcher.is_disabled(*id, element) && matcher.is_valid(*id, element) == Some(false)
            })
        })
    }

    pub(super) fn submit(&mut self, button: NodeId) {
        let Some(form) = self.form(button) else {
            return;
        };
        let setting = |name: &str| {
            let own = self.page.document.element(button);
            let own = own.and_then(|element| element.attribute(&format!("form{name}")));
            let shared = self.page.document.element(form);
            own.or_else(|| shared?.attribute(name)).map(String::from)
        };
        let skips = setting("novalidate").is_some();
        if !skips && let Some(wrong) = self.first_wrong(form) {
            self.reveal(wrong);
            self.focus(wrong);
            return;
        }
        let action = setting("action").filter(|action| !action.trim().is_empty());
        let target = match action {
            Some(action) => address::join(&self.page.address, &action),
            None => Some(self.address.clone()),
        };
        let Some(target) = target else {
            return;
        };
        let target = String::from(target.split('#').next().unwrap_or_default());
        let entries = self.entries(form, button);
        let is_post = setting("method").is_some_and(|name| name.eq_ignore_ascii_case("post"));
        if !is_post {
            let place = target.split('?').next().unwrap_or_default();
            let address = format!("{place}?{}", joined(&entries));
            self.wishes.push(Wish::Open(address));
            return;
        }
        let is_split =
            setting("enctype").is_some_and(|kind| kind.eq_ignore_ascii_case("multipart/form-data"));
        self.wishes.push(if is_split {
            Wish::Send {
                address: target,
                kind: format!("multipart/form-data; boundary={SPLIT}"),
                body: parts(&entries),
            }
        } else {
            Wish::Send {
                address: target,
                kind: "application/x-www-form-urlencoded".into(),
                body: joined(&entries).into_bytes(),
            }
        });
    }
}
