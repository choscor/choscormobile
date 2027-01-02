use alloc::collections::{BTreeMap, BTreeSet};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::shadow::{Given, Shadow};

pub type Name = Rc<str>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Quirks {
    #[default]
    None,
    Limited,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Space {
    Html,
    Svg,
    MathMl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AttributeSpace {
    None,
    XLink,
    Xml,
    XmlNs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub space: AttributeSpace,
    pub name: Name,
    pub value: Rc<str>,
}

#[derive(Clone, Debug)]
pub struct Element {
    pub space: Space,
    pub name: Name,
    pub attributes: Vec<Attribute>,
    pub contents: Option<NodeId>,
    pub shadow: Option<NodeId>,
}

#[derive(Clone, Debug)]
pub enum Content {
    Document,
    Fragment,
    Doctype {
        name: String,
        public: String,
        system: String,
    },
    Element(Element),
    Text(String),
    Comment(String),
    Instruction {
        target: String,
        data: String,
    },
}

#[derive(Clone, Debug)]
pub struct Node {
    pub parent: Option<NodeId>,
    pub first: Option<NodeId>,
    pub last: Option<NodeId>,
    pub previous: Option<NodeId>,
    pub next: Option<NodeId>,
    pub content: Content,
}

pub struct Document {
    nodes: Vec<Node>,
    names: BTreeSet<Name>,
    free: Vec<NodeId>,
    changes: u64,
    pub quirks: Quirks,
    pub shadows: BTreeMap<NodeId, Shadow>,
    pub(crate) given: RefCell<Option<(u64, Rc<Given>)>>,
}

impl NodeId {
    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }

    pub(crate) const fn number(self) -> u64 {
        self.0 as u64
    }

    pub(crate) fn of_number(number: u64) -> Self {
        Self(u32::try_from(number).unwrap_or(0))
    }
}

impl Element {
    #[must_use]
    pub fn is(&self, name: &str) -> bool {
        self.space == Space::Html && *self.name == *name
    }

    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&str> {
        let mut attributes = self.attributes.iter();
        attributes
            .find(|attribute| attribute.space == AttributeSpace::None && *attribute.name == *name)
            .map(|attribute| &*attribute.value)
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    pub const ROOT: NodeId = NodeId(0);

    #[must_use]
    pub fn new() -> Self {
        let mut document = Self {
            nodes: Vec::new(),
            names: BTreeSet::new(),
            free: Vec::new(),
            changes: 0,
            quirks: Quirks::None,
            shadows: BTreeMap::new(),
            given: RefCell::default(),
        };
        document.create(Content::Document);
        document
    }

    pub fn name(&mut self, name: &str) -> Name {
        if let Some(known) = self.names.get(name) {
            return Name::clone(known);
        }
        let new = Name::from(name);
        self.names.insert(Name::clone(&new));
        new
    }

    pub fn create(&mut self, content: Content) -> NodeId {
        let node = Node {
            parent: None,
            first: None,
            last: None,
            previous: None,
            next: None,
            content,
        };
        if let Some(id) = self.free.pop() {
            self.nodes[id.index()] = node;
            return id;
        }
        let id = NodeId(u32::try_from(self.nodes.len()).unwrap_or(u32::MAX));
        self.nodes.push(node);
        id
    }

    pub fn keep_only(&mut self, is_alive: impl Fn(NodeId) -> bool) {
        self.shadows.retain(|root, _| is_alive(*root));
        self.given.take();
        self.free.clear();
        for place in (0..u32::try_from(self.nodes.len()).unwrap_or(0)).rev() {
            let id = NodeId(place);
            if !is_alive(id) {
                self.nodes[id.index()] = Node {
                    parent: None,
                    first: None,
                    last: None,
                    previous: None,
                    next: None,
                    content: Content::Fragment,
                };
                self.free.push(id);
            }
        }
    }

    #[must_use]
    pub const fn changes(&self) -> u64 {
        self.changes
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.nodes.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    #[must_use]
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    pub fn content_mut(&mut self, id: NodeId) -> &mut Content {
        self.changes += 1;
        &mut self.nodes[id.index()].content
    }

    fn node_mut(&mut self, id: NodeId) -> &mut Node {
        self.changes += 1;
        &mut self.nodes[id.index()]
    }

    #[must_use]
    pub fn element(&self, id: NodeId) -> Option<&Element> {
        match &self.node(id).content {
            Content::Element(element) => Some(element),
            _ => None,
        }
    }

    pub fn element_mut(&mut self, id: NodeId) -> Option<&mut Element> {
        match self.content_mut(id) {
            Content::Element(element) => Some(element),
            _ => None,
        }
    }

    #[must_use]
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).parent
    }

    pub fn up(&self, id: NodeId) -> impl Iterator<Item = NodeId> {
        core::iter::successors(Some(id), |at| self.parent(*at))
    }

    #[must_use]
    pub fn root_of(&self, id: NodeId) -> NodeId {
        self.up(id).last().unwrap_or(id)
    }

    pub fn children(&self, id: NodeId) -> impl Iterator<Item = NodeId> {
        core::iter::successors(self.node(id).first, |child| self.node(*child).next)
    }

    #[must_use]
    pub fn following(&self, id: NodeId, within: NodeId) -> Option<NodeId> {
        if let Some(first) = self.node(id).first {
            return Some(first);
        }
        let mut at = id;
        while at != within {
            if let Some(next) = self.node(at).next {
                return Some(next);
            }
            at = self.parent(at)?;
        }
        None
    }

    pub fn descendants(&self, within: NodeId) -> impl Iterator<Item = NodeId> {
        core::iter::successors(self.following(within, within), move |id| {
            self.following(*id, within)
        })
    }

    #[must_use]
    pub fn is_within(&self, id: NodeId, ancestor: NodeId) -> bool {
        core::iter::successors(Some(id), |at| self.parent(*at)).any(|at| at == ancestor)
    }

    pub fn detach(&mut self, id: NodeId) {
        let Node {
            parent,
            previous,
            next,
            ..
        } = *self.node(id);
        let Some(parent) = parent else {
            return;
        };
        match previous {
            Some(previous) => self.node_mut(previous).next = next,
            None => self.node_mut(parent).first = next,
        }
        match next {
            Some(next) => self.node_mut(next).previous = previous,
            None => self.node_mut(parent).last = previous,
        }
        let node = self.node_mut(id);
        node.parent = None;
        node.previous = None;
        node.next = None;
    }

    pub fn append(&mut self, parent: NodeId, child: NodeId) {
        self.insert(parent, child, None);
    }

    pub fn insert(&mut self, parent: NodeId, child: NodeId, before: Option<NodeId>) {
        if self.is_deep_within(parent, child) || before == Some(child) {
            return;
        }
        self.detach(child);
        let before = before.filter(|before| self.parent(*before) == Some(parent));
        let previous = match before {
            Some(before) => self.node(before).previous,
            None => self.node(parent).last,
        };
        match previous {
            Some(previous) => self.node_mut(previous).next = Some(child),
            None => self.node_mut(parent).first = Some(child),
        }
        match before {
            Some(before) => self.node_mut(before).previous = Some(child),
            None => self.node_mut(parent).last = Some(child),
        }
        let node = self.node_mut(child);
        node.parent = Some(parent);
        node.previous = previous;
        node.next = before;
    }

    #[must_use]
    pub fn is_contents(&self, fragment: NodeId) -> bool {
        self.nodes.iter().any(|node| match &node.content {
            Content::Element(element) => element.contents == Some(fragment),
            _ => false,
        })
    }

    pub fn take_in(
        &mut self,
        other: &Self,
        from: NodeId,
        to: NodeId,
        scripts: &mut BTreeSet<NodeId>,
    ) {
        let mut waiting = Vec::from([(from, to)]);
        while let Some((from, to)) = waiting.pop() {
            for child in other.children(from) {
                let mut content = other.node(child).content.clone();
                let mut contents = None;
                let mut shadow = None;
                let mut is_script = false;
                if let Content::Element(element) = &mut content {
                    element.name = self.name(&element.name);
                    is_script = &*element.name == "script";
                    shadow = element.shadow.take();
                    contents = element.contents.take();
                    if contents.is_some() {
                        element.contents = Some(self.create(Content::Fragment));
                    }
                }
                let inner = match &content {
                    Content::Element(element) => element.contents,
                    _ => None,
                };
                let new = self.create(content);
                self.append(to, new);
                if is_script {
                    scripts.insert(new);
                }
                waiting.push((child, new));
                let known = shadow.and_then(|root| Some((root, other.shadows.get(&root)?.clone())));
                if let Some((root, mut shadow)) = known {
                    shadow.host = new;
                    waiting.extend(self.attach(shadow).map(|to| (root, to)));
                }
                waiting.extend(contents.zip(inner));
            }
        }
    }

    #[must_use]
    pub fn text(&self, within: NodeId) -> String {
        let mut text = String::new();
        if let Content::Text(own) = &self.node(within).content {
            text.push_str(own);
        }
        for id in self.descendants(within) {
            if let Content::Text(part) = &self.node(id).content {
                text.push_str(part);
            }
        }
        text
    }
}
