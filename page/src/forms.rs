use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use crate::address;
use crate::css::selectors::{Matcher, input_kind};
use crate::dom::{Document, Element, NodeId};
use crate::page::Page;
use crate::shadow::is_custom_name;

const SPLIT: &str = "----ChoscorMobileForm7d1f0c5a9e";

fn lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

pub fn escaped(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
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

pub fn unescaped(text: &str) -> String {
    address::plain(&text.replace('+', " "))
}

fn joined(entries: &[(String, String)]) -> String {
    let pairs: Vec<String> = entries
        .iter()
        .map(|(name, value)| format!("{}={}", escaped(&lines(name)), escaped(&lines(value))))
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

pub enum Sending {
    Open(String),
    Send {
        address: String,
        kind: String,
        body: Vec<u8>,
    },
}

const CONTROLS: [&str; 4] = ["input", "select", "textarea", "button"];

fn is_one_of(element: Option<&Element>, names: &[&str]) -> bool {
    element.is_some_and(|element| names.iter().any(|name| element.is(name)))
}

fn with_id(document: &Document, root: NodeId, name: &str) -> Option<NodeId> {
    document.descendants(root).find(|id| {
        document
            .element(*id)
            .is_some_and(|element| element.attribute("id") == Some(name))
    })
}

#[must_use]
pub fn labelled(document: &Document, label: NodeId) -> Option<NodeId> {
    const NAMES: [&str; 7] = [
        "input", "select", "textarea", "button", "meter", "output", "progress",
    ];
    let fits = |id: &NodeId| {
        let element = document.element(*id);
        is_one_of(element, &NAMES) && element.is_some_and(|element| input_kind(element) != "hidden")
    };
    match document.element(label)?.attribute("for") {
        Some(name) => with_id(document, document.root_of(label), name).filter(fits),
        None => document.descendants(label).find(fits),
    }
}

#[must_use]
pub fn form_of(document: &Document, id: NodeId) -> Option<NodeId> {
    let is_form = |id: &NodeId| is_one_of(document.element(*id), &["form"]);
    if let Some(name) = document.element(id)?.attribute("form") {
        return with_id(document, document.root_of(id), name).filter(is_form);
    }
    document.up(id).skip(1).find(is_form)
}

#[must_use]
pub fn controls(document: &Document, form: NodeId) -> Vec<NodeId> {
    let all = document.descendants(document.root_of(form));
    all.filter(|id| {
        let element = document.element(*id);
        let is_custom = element.is_some_and(|element| is_custom_name(&element.name));
        (is_custom || is_one_of(element, &CONTROLS)) && form_of(document, *id) == Some(form)
    })
    .collect()
}

#[must_use]
pub fn options(document: &Document, select: NodeId) -> Vec<NodeId> {
    let all = document.descendants(select);
    all.filter(|id| is_one_of(document.element(*id), &["option"]))
        .collect()
}

#[must_use]
pub fn words(document: &Document, option: NodeId) -> String {
    let text = document.text(option);
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ")
}

#[must_use]
pub fn option_value(document: &Document, option: NodeId) -> String {
    let element = document.element(option);
    let value = element.and_then(|element| element.attribute("value"));
    value.map_or_else(|| words(document, option), String::from)
}

#[must_use]
pub fn submits(document: &Document, id: NodeId) -> bool {
    document.element(id).is_some_and(|element| {
        element.is("button") && !matches!(element.attribute("type"), Some("button" | "reset"))
            || matches!(input_kind(element).as_str(), "submit" | "image")
    })
}

impl Page {
    #[must_use]
    pub const fn matcher(&self) -> Matcher<'_> {
        Matcher::new(&self.document, &self.situation)
    }

    #[must_use]
    pub fn is_checked(&self, id: NodeId) -> bool {
        let element = self.document.element(id);
        element.is_some_and(|element| self.matcher().is_checked(id, element))
    }

    #[must_use]
    pub fn value_of(&self, id: NodeId) -> String {
        let element = self.document.element(id);
        element.map_or_else(String::new, |element| self.matcher().value(id, element))
    }

    pub fn check(&mut self, id: NodeId, is_on: bool) {
        let Some(element) = self.document.element(id) else {
            return;
        };
        if is_on
            && input_kind(element) == "radio"
            && let Some(name) = element.attribute("name").filter(|name| !name.is_empty())
        {
            let document = &self.document;
            let form = form_of(document, id);
            let others: Vec<NodeId> = document
                .descendants(document.root_of(id))
                .filter(|other| {
                    document.element(*other).is_some_and(|other| {
                        input_kind(other) == "radio" && other.attribute("name") == Some(name)
                    }) && form_of(document, *other) == form
                })
                .collect();
            for other in others {
                self.situation.checked.insert(other, false);
            }
        }
        self.situation.checked.insert(id, is_on);
        self.touch();
    }

    #[must_use]
    pub fn picked(&self, select: NodeId) -> Option<usize> {
        let options = options(&self.document, select);
        let is_many = self.document.element(select).is_some_and(|element| {
            element.attribute("multiple").is_some()
                || element
                    .attribute("size")
                    .and_then(|size| size.trim().parse::<u32>().ok())
                    .is_some_and(|size| size > 1)
        });
        let mut chosen = (0..options.len()).filter(|place| self.is_checked(options[*place]));
        if is_many {
            return chosen.next();
        }
        chosen.last().or_else(|| {
            options.iter().position(|id| {
                let element = self.document.element(*id);
                element.is_some_and(|element| !self.matcher().is_disabled(*id, element))
            })
        })
    }

    pub fn pick(&mut self, select: NodeId, place: Option<usize>) {
        for (at, option) in options(&self.document, select).into_iter().enumerate() {
            self.situation.checked.insert(option, Some(at) == place);
        }
        self.touch();
    }

    pub fn write(&mut self, id: NodeId, text: &str) {
        self.situation.values.insert(id, text.into());
        self.touch();
    }

    pub fn reset(&mut self, form: NodeId) {
        for id in controls(&self.document, form) {
            self.situation.values.remove(&id);
            self.situation.checked.remove(&id);
            for option in options(&self.document, id) {
                self.situation.checked.remove(&option);
            }
        }
        self.touch();
    }

    #[must_use]
    pub fn first_wrong(&self, form: NodeId) -> Option<NodeId> {
        let matcher = self.matcher();
        controls(&self.document, form).into_iter().find(|id| {
            let element = self.document.element(*id);
            element.is_some_and(|element| {
                !matcher.is_disabled(*id, element) && matcher.is_valid(*id, element) == Some(false)
            })
        })
    }

    #[must_use]
    pub fn entries(&self, form: NodeId, button: NodeId) -> Vec<(String, String)> {
        let mut entries = Vec::new();
        let matcher = self.matcher();
        for id in controls(&self.document, form) {
            let Some(element) = self.document.element(id) else {
                continue;
            };
            let name = element.attribute("name").unwrap_or_default();
            if name.is_empty() || matcher.is_disabled(id, element) {
                continue;
            }
            let name = String::from(name);
            if is_custom_name(&element.name) {
                let value = self.situation.values.get(&id).cloned();
                entries.extend(value.map(|value| (name, value)));
                continue;
            }
            if element.is("select") {
                let options = options(&self.document, id);
                let is_many = element.attribute("multiple").is_some();
                let first = self.picked(id);
                for (place, option) in options.iter().enumerate() {
                    let is_picked = if is_many {
                        self.is_checked(*option)
                    } else {
                        Some(place) == first
                    };
                    let is_open = self
                        .document
                        .element(*option)
                        .is_some_and(|element| !matcher.is_disabled(*option, element));
                    if is_picked && is_open {
                        entries.push((name.clone(), option_value(&self.document, *option)));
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

    #[must_use]
    pub fn setting(&self, form: NodeId, button: NodeId, name: &str) -> Option<String> {
        let own = self.document.element(button).filter(|_| button != form);
        let own = own.and_then(|element| element.attribute(&format!("form{name}")));
        let shared = self.document.element(form);
        own.or_else(|| shared?.attribute(name)).map(String::from)
    }

    #[must_use]
    pub fn sending(&self, form: NodeId, button: NodeId, here: &str) -> Option<Sending> {
        let action = self
            .setting(form, button, "action")
            .filter(|action| !action.trim().is_empty());
        let target = match action {
            Some(action) => address::join(&self.address, &action)?,
            None => here.into(),
        };
        let target = String::from(target.split('#').next().unwrap_or_default());
        let entries = self.entries(form, button);
        let is_post = self
            .setting(form, button, "method")
            .is_some_and(|name| name.eq_ignore_ascii_case("post"));
        if !is_post {
            let place = target.split('?').next().unwrap_or_default();
            return Some(Sending::Open(format!("{place}?{}", joined(&entries))));
        }
        let is_split = self
            .setting(form, button, "enctype")
            .is_some_and(|kind| kind.eq_ignore_ascii_case("multipart/form-data"));
        let (kind, body) = if is_split {
            (
                format!("multipart/form-data; boundary={SPLIT}"),
                parts(&entries),
            )
        } else {
            (
                "application/x-www-form-urlencoded".into(),
                joined(&entries).into_bytes(),
            )
        };
        Some(Sending::Send {
            address: target,
            kind,
            body,
        })
    }
}
