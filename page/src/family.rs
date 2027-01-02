use alloc::collections::{BTreeMap, VecDeque};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;

use crate::address;
use crate::dom::{Document, Element, NodeId};
use crate::page::{Page, data_of};
use crate::scripts::Parcel;

pub const TOP: u32 = 0;
const DEEPEST: u8 = 3;
const MOST_MAIL: usize = 1000;
const OWN_NUMBERS: u32 = 1 << 31;

#[expect(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Freedom {
    pub runs_scripts: bool,
    pub keeps_origin: bool,
    pub sends_forms: bool,
    pub leaves: bool,
}

impl Freedom {
    pub const WHOLE: Self = Self {
        runs_scripts: true,
        keeps_origin: true,
        sends_forms: true,
        leaves: true,
    };

    fn of(element: &Element, above: Self) -> Self {
        let Some(words) = element.attribute("sandbox") else {
            return above;
        };
        let has = |wanted: &str| {
            words
                .split_ascii_whitespace()
                .any(|word| word.eq_ignore_ascii_case(wanted))
        };
        Self {
            runs_scripts: above.runs_scripts && has("allow-scripts"),
            keeps_origin: above.keeps_origin && has("allow-same-origin"),
            sends_forms: above.sends_forms && has("allow-forms"),
            leaves: above.leaves
                && (has("allow-top-navigation")
                    || has("allow-top-navigation-by-user-activation")
                    || has("allow-popups")),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Mail {
    pub to: u32,
    pub from: u32,
    pub origin: String,
    pub wanted: String,
    pub port: Option<u32>,
    pub parcel: Rc<Parcel>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Nothing,
    Written { text: String, is_strange: bool },
    At(String),
}

#[derive(Clone, Debug)]
pub struct Family {
    pub id: u32,
    pub parent: Option<u32>,
    pub document: u32,
    pub speaker: u32,
    pub origin: Option<String>,
    pub base: Option<String>,
    pub name: String,
    pub depth: u8,
    pub freedom: Freedom,
    pub is_waiting: bool,
    pub mail: VecDeque<Mail>,
    last: Rc<Cell<u32>>,
    known: BTreeMap<NodeId, u32>,
}

impl Default for Family {
    fn default() -> Self {
        Self {
            id: TOP,
            parent: None,
            document: TOP,
            speaker: TOP,
            origin: None,
            base: None,
            name: String::new(),
            depth: 0,
            freedom: Freedom::WHOLE,
            is_waiting: false,
            mail: VecDeque::new(),
            last: Rc::new(Cell::new(0)),
            known: BTreeMap::new(),
        }
    }
}

impl Family {
    pub fn new_number(&self) -> u32 {
        let next = self.last.get() + 1;
        self.last.set(next);
        next
    }

    pub fn id_of(&mut self, frame: NodeId) -> u32 {
        if let Some(known) = self.known.get(&frame) {
            return *known;
        }
        let id = self.new_number();
        self.known.insert(frame, id);
        id
    }

    #[must_use]
    pub fn frame_of(&self, id: u32) -> Option<NodeId> {
        let mut known = self.known.iter();
        known.find_map(|(node, known)| (*known == id).then_some(*node))
    }

    pub fn forget(&mut self, is_alive: &dyn Fn(NodeId) -> bool) {
        self.known.retain(|id, _| is_alive(*id));
    }

    #[must_use]
    pub fn is_opaque(&self) -> bool {
        !self.freedom.keeps_origin || self.origin.as_deref() == Some("null")
    }

    pub fn post(&mut self, mail: Mail) {
        if self.mail.len() < MOST_MAIL {
            self.mail.push_back(mail);
        }
    }
}

impl Page {
    #[must_use]
    pub fn origin(&self) -> String {
        if self.family.is_opaque() {
            return "null".into();
        }
        let given = self.family.origin.clone();
        given.unwrap_or_else(|| address::Parts::of(self.own_address()).origin())
    }

    #[must_use]
    pub fn frames(&self) -> Vec<NodeId> {
        let document = &self.document;
        let is_frame = |id: &NodeId| {
            document
                .element(*id)
                .is_some_and(|element| element.is("iframe"))
        };
        let all = document.deep(Document::ROOT).into_iter();
        all.filter(is_frame).collect()
    }

    #[must_use]
    pub fn frame_source(&self, frame: NodeId) -> Source {
        let Some(element) = self.document.element(frame) else {
            return Source::Nothing;
        };
        if self.family.depth >= DEEPEST {
            return Source::Nothing;
        }
        if let Some(text) = element.attribute("srcdoc") {
            return Source::Written {
                text: text.into(),
                is_strange: false,
            };
        }
        let source = element.attribute("src").unwrap_or_default().trim();
        self.place_of(source)
    }

    #[must_use]
    pub fn place_of(&self, target: &str) -> Source {
        if target.is_empty() {
            return Source::Nothing;
        }
        let Some(address) = address::join(&self.address, target) else {
            return Source::Nothing;
        };
        if let Some(data) = address.strip_prefix("data:") {
            let is_page = data.trim_start().starts_with("text/html");
            return match data_of(data).filter(|_| is_page) {
                Some(data) => Source::Written {
                    text: String::from_utf8_lossy(&data).into(),
                    is_strange: true,
                },
                None => Source::Nothing,
            };
        }
        if let Some((kind, data)) = self.files.get(&address) {
            return if kind.starts_with("text/html") {
                Source::Written {
                    text: String::from_utf8_lossy(data).into(),
                    is_strange: false,
                }
            } else {
                Source::Nothing
            };
        }
        if address.starts_with("https:") || address.starts_with("http:") {
            Source::At(address)
        } else {
            Source::Nothing
        }
    }

    pub fn child(&mut self, frame: NodeId, document: Option<u32>, is_strange: bool) -> Family {
        let id = self.family.id_of(frame);
        let element = self.document.element(frame);
        let mut freedom = element.map_or(self.family.freedom, |element| {
            Freedom::of(element, self.family.freedom)
        });
        freedom.keeps_origin &= !is_strange;
        let name = element.and_then(|element| element.attribute("name"));
        let name = name.unwrap_or_default().into();
        let is_written = document.is_none();
        Family {
            id,
            parent: Some(self.family.id),
            document: document.unwrap_or_else(|| self.family.new_number() | OWN_NUMBERS),
            speaker: document.unwrap_or(self.family.speaker),
            origin: is_written.then(|| self.origin()),
            base: is_written.then(|| self.address.clone()),
            name,
            depth: self.family.depth + 1,
            freedom,
            is_waiting: false,
            mail: VecDeque::new(),
            last: Rc::clone(&self.family.last),
            known: BTreeMap::new(),
        }
    }
}
