use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::dom::{Content, Document, Element, NodeId, Space};

#[expect(clippy::struct_excessive_bools)]
#[derive(Clone, Debug)]
pub struct Shadow {
    pub host: NodeId,
    pub is_open: bool,
    pub is_manual: bool,
    pub delegates_focus: bool,
    pub is_clonable: bool,
    pub is_serializable: bool,
    pub is_declared: bool,
    pub sheets: Vec<NodeId>,
    pub chosen: BTreeMap<NodeId, Vec<NodeId>>,
}

#[derive(Debug, Default)]
pub struct Given {
    to: BTreeMap<NodeId, Vec<NodeId>>,
    slot_of: BTreeMap<NodeId, NodeId>,
}

const HOLDERS: &[&str] = &[
    "article",
    "aside",
    "blockquote",
    "body",
    "div",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "main",
    "nav",
    "p",
    "section",
    "span",
];

const TAKEN: &[&str] = &[
    "annotation-xml",
    "color-profile",
    "font-face",
    "font-face-src",
    "font-face-uri",
    "font-face-format",
    "font-face-name",
    "missing-glyph",
];

#[must_use]
pub fn is_custom_name(name: &str) -> bool {
    name.starts_with(|letter: char| letter.is_ascii_lowercase())
        && name.contains('-')
        && !name.contains(|letter: char| {
            letter.is_ascii_uppercase()
                || matches!(letter, '\t' | '\n' | '\x0C' | '\r' | ' ' | '/' | '>' | '\0')
        })
        && !TAKEN.contains(&name)
}

impl Shadow {
    #[must_use]
    pub const fn new(host: NodeId, is_open: bool) -> Self {
        Self {
            host,
            is_open,
            is_manual: false,
            delegates_focus: false,
            is_clonable: false,
            is_serializable: false,
            is_declared: false,
            sheets: Vec::new(),
            chosen: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn fits(element: &Element) -> bool {
        element.space == Space::Html
            && (HOLDERS.contains(&&*element.name) || is_custom_name(&element.name))
    }
}

impl Document {
    pub fn attach(&mut self, shadow: Shadow) -> Option<NodeId> {
        let host = shadow.host;
        self.element(host).filter(|host| host.shadow.is_none())?;
        let root = self.create(Content::Fragment);
        self.element_mut(host)?.shadow = Some(root);
        self.shadows.insert(root, shadow);
        Some(root)
    }

    #[must_use]
    pub fn shadow_of(&self, host: NodeId) -> Option<NodeId> {
        self.element(host)?.shadow
    }

    #[must_use]
    pub fn host_of(&self, root: NodeId) -> Option<NodeId> {
        self.shadows.get(&root).map(|shadow| shadow.host)
    }

    #[must_use]
    pub fn outward(&self, id: NodeId) -> Option<NodeId> {
        self.parent(id).or_else(|| self.host_of(id))
    }

    #[must_use]
    pub fn top_of(&self, id: NodeId) -> NodeId {
        core::iter::successors(Some(id), |at| self.outward(*at))
            .last()
            .unwrap_or(id)
    }

    #[must_use]
    pub fn is_deep_within(&self, id: NodeId, ancestor: NodeId) -> bool {
        core::iter::successors(Some(id), |at| self.outward(*at)).any(|at| at == ancestor)
    }

    #[must_use]
    pub fn deep(&self, within: NodeId) -> Vec<NodeId> {
        if self.shadows.is_empty() {
            return self.descendants(within).collect();
        }
        let mut found = Vec::new();
        let mut waiting: Vec<NodeId> = self.children(within).collect();
        waiting.reverse();
        waiting.extend(self.shadow_of(within));
        while let Some(id) = waiting.pop() {
            if self.host_of(id).is_none() {
                found.push(id);
            }
            let start = waiting.len();
            waiting.extend(self.children(id));
            waiting[start..].reverse();
            waiting.extend(self.shadow_of(id));
        }
        found
    }

    #[must_use]
    pub fn given(&self) -> Rc<Given> {
        let now = self.changes();
        if let Some((at, known)) = &*self.given.borrow()
            && *at == now
        {
            return Rc::clone(known);
        }
        let mut given = Given::default();
        for (root, shadow) in &self.shadows {
            self.give_out(*root, shadow, &mut given);
        }
        let given = Rc::new(given);
        *self.given.borrow_mut() = Some((now, Rc::clone(&given)));
        given
    }

    #[must_use]
    pub fn given_in(&self, root: NodeId) -> BTreeMap<NodeId, Vec<NodeId>> {
        let mut given = Given::default();
        if let Some(shadow) = self.shadows.get(&root) {
            self.give_out(root, shadow, &mut given);
        }
        given.to
    }

    fn give_out(&self, root: NodeId, shadow: &Shadow, given: &mut Given) {
        let mut named: BTreeMap<&str, NodeId> = BTreeMap::new();
        for id in self.descendants(root) {
            let Some(slot) = self.element(id).filter(|element| element.is("slot")) else {
                continue;
            };
            given.to.insert(id, Vec::new());
            named
                .entry(slot.attribute("name").unwrap_or_default())
                .or_insert(id);
            if !shadow.is_manual {
                continue;
            }
            for chosen in shadow.chosen.get(&id).into_iter().flatten() {
                if self.parent(*chosen) == Some(shadow.host) {
                    given.slot_of.insert(*chosen, id);
                    given.to.entry(id).or_default().push(*chosen);
                }
            }
        }
        if shadow.is_manual {
            return;
        }
        for child in self.children(shadow.host) {
            let name = match &self.node(child).content {
                Content::Element(element) => element.attribute("slot").unwrap_or_default(),
                Content::Text(_) => "",
                _ => continue,
            };
            if let Some(slot) = named.get(name) {
                given.slot_of.insert(child, *slot);
                given.to.entry(*slot).or_default().push(child);
            }
        }
    }

    #[must_use]
    pub fn slot_of(&self, id: NodeId) -> Option<NodeId> {
        self.shadow_of(self.parent(id)?)?;
        self.given().slot_of.get(&id).copied()
    }

    #[must_use]
    pub fn given_to(&self, slot: NodeId) -> Vec<NodeId> {
        if self.shadows.is_empty() {
            return Vec::new();
        }
        self.given().to.get(&slot).cloned().unwrap_or_default()
    }

    #[must_use]
    pub fn flat_parent(&self, id: NodeId) -> Option<NodeId> {
        if self.shadows.is_empty() {
            return self.parent(id);
        }
        let parent = self.parent(id)?;
        if let Some(host) = self.host_of(parent) {
            return Some(host);
        }
        let element = self.element(parent);
        if element.is_some_and(|element| element.shadow.is_some()) {
            return self.slot_of(id);
        }
        let is_replaced =
            element.is_some_and(|element| element.is("slot")) && !self.given_to(parent).is_empty();
        (!is_replaced).then_some(parent)
    }

    #[must_use]
    pub fn flat_children(&self, id: NodeId) -> Vec<NodeId> {
        if self.shadows.is_empty() {
            return self.children(id).collect();
        }
        if let Some(root) = self.shadow_of(id) {
            return self.children(root).collect();
        }
        if self.element(id).is_some_and(|element| element.is("slot")) {
            let given = self.given_to(id);
            if !given.is_empty() {
                return given;
            }
        }
        self.children(id).collect()
    }

    #[must_use]
    pub fn flat(&self, within: NodeId) -> Vec<NodeId> {
        if self.shadows.is_empty() {
            return self.descendants(within).collect();
        }
        let mut found = Vec::new();
        let mut waiting = self.flat_children(within);
        waiting.reverse();
        while let Some(id) = waiting.pop() {
            found.push(id);
            let start = waiting.len();
            waiting.extend(self.flat_children(id));
            waiting[start..].reverse();
        }
        found
    }

    #[must_use]
    pub fn is_shown_within(&self, id: NodeId, ancestor: NodeId) -> bool {
        self.shown_up(id).any(|at| at == ancestor)
    }

    pub fn shown_up(&self, id: NodeId) -> impl Iterator<Item = NodeId> {
        core::iter::successors(Some(id), |at| {
            self.flat_parent(*at).or_else(|| self.outward(*at))
        })
    }

    #[must_use]
    pub fn told(&self, id: NodeId, hearer: NodeId) -> NodeId {
        let mut at = id;
        while let Some(host) = self.host_of(self.root_of(at))
            && !self.is_deep_within(hearer, self.root_of(at))
        {
            at = host;
        }
        at
    }
}
