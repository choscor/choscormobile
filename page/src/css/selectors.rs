use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::tokens::{Cursor, Token};
use crate::dom::{AttributeSpace, Content, Document, Element, NodeId, Quirks, Space};
use crate::shadow::is_custom_name;

const DEEPEST: u8 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Weight(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pseudo {
    Before,
    After,
    Marker,
    Placeholder,
    FirstLine,
    FirstLetter,
    Selection,
    Backdrop,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Within,
    Child,
    Next,
    Later,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compare {
    Present,
    Equal,
    Word,
    Dash,
    Start,
    End,
    Contains,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttributeTest {
    name: Rc<str>,
    lower: Rc<str>,
    compare: Compare,
    value: Rc<str>,
    any_case: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Root,
    Scope,
    Empty,
    Hover,
    Active,
    Focus,
    FocusVisible,
    FocusWithin,
    Target,
    Link,
    Visited,
    Enabled,
    Disabled,
    Checked,
    Indeterminate,
    Default,
    Required,
    Optional,
    ReadOnly,
    ReadWrite,
    PlaceholderShown,
    Valid,
    Invalid,
    InRange,
    OutOfRange,
    Open,
    Modal,
    Defined,
    HasSlotted,
    Never,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Count {
    step: i32,
    offset: i32,
    from_end: bool,
    same_kind: bool,
    of: Option<List>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Any,
    Name(Rc<str>, Rc<str>),
    Id(Rc<str>),
    Class(Rc<str>),
    Attribute(Box<AttributeTest>),
    Is(List),
    Not(List),
    Has(List),
    Nth(Box<Count>),
    State(State),
    Language(Box<[Rc<str>]>),
    Direction(bool),
    Host(Option<List>),
    Around(List),
    Holds(Rc<str>),
    Slotted(List),
    Piece(Box<[Rc<str>]>, List),
    Join(Join),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selector {
    pub parts: Box<[Part]>,
    pub weight: Weight,
    pub pseudo: Option<Pseudo>,
}

pub type List = Rc<[Selector]>;

#[derive(Default)]
pub struct Situation {
    pub hovered: Option<NodeId>,
    pub active: Option<NodeId>,
    pub focused: Option<NodeId>,
    pub shows_focus: bool,
    pub target: Option<NodeId>,
    pub scope: Option<NodeId>,
    pub checked: BTreeMap<NodeId, bool>,
    pub values: BTreeMap<NodeId, String>,
    pub modal: Vec<NodeId>,
    pub sources: BTreeMap<NodeId, Rc<str>>,
    pub problems: BTreeMap<NodeId, String>,
    pub defined: BTreeSet<NodeId>,
    pub states: BTreeMap<NodeId, BTreeSet<String>>,
}

impl Weight {
    const ID: Self = Self(1 << 20);
    const CLASS: Self = Self(1 << 10);
    const NAME: Self = Self(1);

    const fn plus(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

pub struct Reader<'p> {
    pub parent: Option<&'p List>,
    pub document: Option<&'p str>,
    depth: u8,
    is_relative: bool,
    is_inside: bool,
}

impl<'p> Reader<'p> {
    #[must_use]
    pub const fn new(parent: Option<&'p List>) -> Self {
        Self {
            parent,
            document: None,
            depth: DEEPEST,
            is_relative: false,
            is_inside: false,
        }
    }

    pub fn list(&self, cursor: Cursor<'_>) -> Option<List> {
        cursor
            .by_commas()
            .map(|part| self.selector(part))
            .collect::<Option<Vec<_>>>()
            .map(Rc::from)
    }

    fn forgiving(&self, cursor: Cursor<'_>) -> List {
        cursor
            .by_commas()
            .filter_map(|part| self.selector(part))
            .filter(|selector| selector.pseudo.is_none())
            .collect()
    }

    fn deeper(&self, is_relative: bool) -> Option<Self> {
        Some(Self {
            depth: self.depth.checked_sub(1)?,
            is_relative,
            is_inside: true,
            ..*self
        })
    }

    fn parent(&self) -> Part {
        self.parent.map_or(Part::State(State::Scope), |parent| {
            Part::Is(Rc::clone(parent))
        })
    }

    fn selector(&self, mut cursor: Cursor<'_>) -> Option<Selector> {
        let mut groups: Vec<Vec<Part>> = Vec::new();
        let mut joins: Vec<Join> = Vec::new();
        let mut weight = Weight::default();
        let mut pseudo = None;
        let mut has_parent = false;
        cursor.skip_spaces();
        let first = join(&mut cursor);
        if let Some(first) = first.filter(|first| *first != Join::Within) {
            if self.is_relative {
                groups.push(Vec::from([Part::State(State::Scope)]));
            } else if self.parent.is_some() && !self.is_inside {
                groups.push(Vec::from([self.parent()]));
                weight = self.parent_weight();
                has_parent = true;
            } else {
                return None;
            }
            joins.push(first);
        } else if self.is_relative {
            groups.push(Vec::from([Part::State(State::Scope)]));
            joins.push(Join::Within);
        }
        loop {
            let mut group = Vec::new();
            let start = cursor.place();
            while pseudo.is_none()
                && self.part(&mut cursor, &mut group, &mut weight, &mut pseudo)?
            {}
            let source = cursor.since(start);
            has_parent |= source.contains('&');
            if source.is_empty() {
                return None;
            }
            if pseudo.is_some() {
                while let Some(Token::Mark(':')) = cursor.peek() {
                    let mut ignored = None;
                    self.part(&mut cursor, &mut group, &mut weight, &mut ignored)?;
                }
            }
            let is_last = matches!(group.first(), Some(Part::Slotted(_) | Part::Piece(..)));
            groups.push(group);
            let Some(next) = join(&mut cursor) else {
                break;
            };
            if cursor.is_finished() && next == Join::Within {
                break;
            }
            if pseudo.is_some() || is_last {
                return None;
            }
            joins.push(next);
        }
        if !cursor.is_finished() {
            return None;
        }
        if !has_parent && self.parent.is_some() && !self.is_inside {
            groups.insert(0, Vec::from([self.parent()]));
            joins.insert(0, Join::Within);
            weight = weight.plus(self.parent_weight());
        }
        let mut parts = Vec::new();
        let mut joins = joins.into_iter().rev();
        for group in groups.into_iter().rev() {
            parts.extend(group);
            parts.extend(joins.next().map(Part::Join));
        }
        Some(Selector {
            parts: parts.into(),
            weight,
            pseudo,
        })
    }

    fn parent_weight(&self) -> Weight {
        self.parent
            .map_or(Weight::default(), |parent| heaviest(parent))
    }

    fn part(
        &self,
        cursor: &mut Cursor<'_>,
        group: &mut Vec<Part>,
        weight: &mut Weight,
        pseudo: &mut Option<Pseudo>,
    ) -> Option<bool> {
        let mut ahead = *cursor;
        let is_first = group.is_empty();
        if is_first {
            for prefix in ["*|", "|"] {
                if ahead.rest().starts_with(prefix) {
                    for _ in prefix.chars() {
                        ahead.token();
                    }
                }
            }
        }
        let (part, more) = match ahead.token() {
            Some(Token::Word(name)) if is_first => {
                let lower = name.to_ascii_lowercase();
                (Part::Name(Rc::from(&*name), Rc::from(lower)), Weight::NAME)
            }
            Some(Token::Mark('*')) if is_first => (Part::Any, Weight::default()),
            Some(Token::Hash(name, true)) => (Part::Id(Rc::from(&*name)), Weight::ID),
            Some(Token::Mark('.')) => {
                let Some(Token::Word(name)) = ahead.token() else {
                    return None;
                };
                (Part::Class(Rc::from(&*name)), Weight::CLASS)
            }
            Some(Token::Mark('&')) => (self.parent(), self.parent_weight()),
            Some(Token::Open('[')) => {
                let test = attribute(ahead.inside('['))?;
                (Part::Attribute(Box::new(test)), Weight::CLASS)
            }
            Some(Token::Mark(':')) => {
                let is_element = ahead.rest().starts_with(':');
                if is_element {
                    ahead.token();
                }
                match ahead.token()? {
                    Token::Word(name) => {
                        let name = name.to_ascii_lowercase();
                        if let Some(found) = element_pseudo(&name, is_element) {
                            *pseudo = Some(found);
                            *weight = weight.plus(Weight::NAME);
                            *cursor = ahead;
                            return Some(true);
                        }
                        if is_element {
                            return None;
                        }
                        (simple_state(&name)?, Weight::CLASS)
                    }
                    Token::Function(name) => {
                        let inside = ahead.inside('(');
                        let name = name.to_ascii_lowercase();
                        if is_element && matches!(&*name, "slotted" | "part") {
                            let found = self.reaching(&name, inside, &mut ahead, pseudo)?;
                            *weight = weight.plus(found.1);
                            *cursor = ahead;
                            group.insert(0, found.0);
                            return Some(false);
                        }
                        if is_element {
                            matches!(&*name, "cue" | "highlight").then_some(())?;
                            *pseudo = Some(Pseudo::Other);
                            *cursor = ahead;
                            return Some(true);
                        }
                        self.function(&name, inside)?
                    }
                    _ => return None,
                }
            }
            _ => return Some(false),
        };
        *cursor = ahead;
        *weight = weight.plus(more);
        group.push(part);
        Some(true)
    }

    fn reaching(
        &self,
        name: &str,
        mut inside: Cursor<'_>,
        ahead: &mut Cursor<'_>,
        pseudo: &mut Option<Pseudo>,
    ) -> Option<(Part, Weight)> {
        (!self.is_inside).then_some(())?;
        let inner = self.deeper(false)?;
        let (mut states, mut weight) = (Vec::new(), Weight::NAME);
        while pseudo.is_none() && ahead.rest().starts_with(':') {
            self.part(ahead, &mut states, &mut weight, pseudo)?;
        }
        if name == "slotted" {
            let list = inner.list(inside)?;
            states.is_empty().then_some(())?;
            let weight = weight.plus(heaviest(&list));
            return Some((Part::Slotted(list), weight));
        }
        let mut names = Vec::new();
        while let Some(word) = inside.word() {
            names.push(Rc::from(&*word));
        }
        (inside.is_finished() && !names.is_empty()).then_some(())?;
        let states = Selector {
            parts: states.into(),
            weight: Weight::default(),
            pseudo: None,
        };
        Some((Part::Piece(names.into(), Rc::from([states])), weight))
    }

    fn function(&self, name: &str, mut inside: Cursor<'_>) -> Option<(Part, Weight)> {
        let inner = self.deeper(false)?;
        Some(match name {
            "is" | "matches" | "-webkit-any" | "-moz-any" => {
                let list = inner.forgiving(inside);
                let weight = heaviest(&list);
                (Part::Is(list), weight)
            }
            "where" => (Part::Is(inner.forgiving(inside)), Weight::default()),
            "not" => {
                let list = inner.list(inside)?;
                if list.iter().any(|selector| selector.pseudo.is_some()) {
                    return None;
                }
                let weight = heaviest(&list);
                (Part::Not(list), weight)
            }
            "has" => {
                let list = self.deeper(true)?.list(inside)?;
                let weight = heaviest(&list);
                (Part::Has(list), weight)
            }
            "nth-child" | "nth-last-child" | "nth-of-type" | "nth-last-of-type" => {
                let (step, offset) = formula(&mut inside)?;
                let same_kind = name.ends_with("type");
                let of =
                    (!same_kind && inside.eat_word("of")).then(|| inner.list(inside.until(&[])));
                let of = match of {
                    Some(list) => Some(list?),
                    None => None,
                };
                inside.is_finished().then_some(())?;
                let weight = of.as_ref().map_or(Weight::default(), |list| heaviest(list));
                let count = Count {
                    step,
                    offset,
                    from_end: name.starts_with("nth-last"),
                    same_kind,
                    of,
                };
                (Part::Nth(Box::new(count)), Weight::CLASS.plus(weight))
            }
            "lang" => {
                let mut languages = Vec::new();
                for mut part in inside.by_commas() {
                    languages.push(match part.solid()? {
                        Token::Word(word) | Token::Text(word) => {
                            Rc::from(word.to_ascii_lowercase())
                        }
                        _ => return None,
                    });
                }
                (Part::Language(languages.into()), Weight::CLASS)
            }
            "dir" => {
                let word = inside.word()?;
                let part = if word.eq_ignore_ascii_case("rtl") {
                    Part::Direction(true)
                } else if word.eq_ignore_ascii_case("ltr") {
                    Part::Direction(false)
                } else {
                    Part::State(State::Never)
                };
                (part, Weight::CLASS)
            }
            "host" => {
                let list = inner.list(inside)?;
                let weight = Weight::CLASS.plus(heaviest(&list));
                (Part::Host(Some(list)), weight)
            }
            "host-context" => {
                let list = inner.list(inside)?;
                let weight = Weight::CLASS.plus(heaviest(&list));
                (Part::Around(list), weight)
            }
            "state" => {
                let word = inside.word()?;
                (Part::Holds(Rc::from(&*word)), Weight::CLASS)
            }
            "active-view-transition-type" => (Part::State(State::Never), Weight::CLASS),
            _ => return None,
        })
    }
}

fn heaviest(list: &[Selector]) -> Weight {
    list.iter()
        .map(|selector| selector.weight)
        .max()
        .unwrap_or_default()
}

fn join(cursor: &mut Cursor<'_>) -> Option<Join> {
    let mut ahead = *cursor;
    let mut found = None;
    loop {
        let before = ahead;
        let join = match ahead.token() {
            Some(Token::Space) => {
                found = found.or(Some(Join::Within));
                continue;
            }
            Some(Token::Mark('>')) => Join::Child,
            Some(Token::Mark('+')) => Join::Next,
            Some(Token::Mark('~')) => Join::Later,
            _ => {
                if found.is_some() {
                    *cursor = before;
                }
                return found;
            }
        };
        if found.is_some_and(|found| found != Join::Within) {
            return None;
        }
        found = Some(join);
    }
}

fn attribute(mut cursor: Cursor<'_>) -> Option<AttributeTest> {
    if cursor.eat('*') {
        cursor.eat('|').then_some(())?;
    } else {
        cursor.eat('|');
    }
    let Some(Token::Word(name)) = cursor.solid() else {
        return None;
    };
    let compare = match cursor.solid() {
        None => Compare::Present,
        Some(Token::Mark('=')) => Compare::Equal,
        Some(Token::Mark(mark)) => {
            let Some(Token::Mark('=')) = cursor.token() else {
                return None;
            };
            match mark {
                '~' => Compare::Word,
                '|' => Compare::Dash,
                '^' => Compare::Start,
                '$' => Compare::End,
                '*' => Compare::Contains,
                _ => return None,
            }
        }
        _ => return None,
    };
    let value: Rc<str> = if compare == Compare::Present {
        Rc::from("")
    } else {
        match cursor.solid()? {
            Token::Word(value) | Token::Text(value) => Rc::from(&*value),
            _ => return None,
        }
    };
    let any_case = match cursor.word() {
        Some(word) if word.eq_ignore_ascii_case("i") => Some(true),
        Some(word) if word.eq_ignore_ascii_case("s") => Some(false),
        Some(_) => return None,
        None => None,
    };
    cursor.is_finished().then(|| AttributeTest {
        lower: Rc::from(name.to_ascii_lowercase()),
        name: Rc::from(&*name),
        compare,
        value,
        any_case,
    })
}

fn formula(cursor: &mut Cursor<'_>) -> Option<(i32, i32)> {
    if cursor.eat_word("odd") {
        return Some((2, 1));
    }
    if cursor.eat_word("even") {
        return Some((2, 0));
    }
    let start = cursor.place();
    loop {
        let before = *cursor;
        match cursor.token() {
            Some(Token::Word(word)) if word.eq_ignore_ascii_case("of") => {
                *cursor = before;
                break;
            }
            None => break,
            _ => {}
        }
    }
    let mut text = cursor.since(start).trim().to_ascii_lowercase();
    let Some(at) = text.find('n') else {
        return Some((0, text.parse().ok()?));
    };
    let offset = text.split_off(at);
    let step = match text.as_str() {
        "" | "+" => 1,
        "-" => -1,
        text => text.parse().ok()?,
    };
    let offset = offset.strip_prefix('n')?.trim_start();
    if offset.is_empty() {
        return Some((step, 0));
    }
    let sign = offset
        .chars()
        .next()
        .filter(|sign| matches!(sign, '+' | '-'))?;
    let digits = offset.strip_prefix(sign)?.trim_start();
    if !digits.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let offset: i32 = digits.parse().ok()?;
    Some((step, if sign == '-' { -offset } else { offset }))
}

#[must_use]
pub fn element_pseudo(name: &str, is_element: bool) -> Option<Pseudo> {
    Some(match name {
        "before" => Pseudo::Before,
        "after" => Pseudo::After,
        "first-line" => Pseudo::FirstLine,
        "first-letter" => Pseudo::FirstLetter,
        _ if !is_element => return None,
        "marker" => Pseudo::Marker,
        "placeholder" | "-webkit-input-placeholder" => Pseudo::Placeholder,
        "selection" => Pseudo::Selection,
        "backdrop" => Pseudo::Backdrop,
        "file-selector-button"
        | "details-content"
        | "grammar-error"
        | "spelling-error"
        | "target-text"
        | "cue" => Pseudo::Other,
        _ if name.starts_with("-webkit-") => Pseudo::Other,
        _ => return None,
    })
}

fn simple_state(name: &str) -> Option<Part> {
    let nth = |offset, from_end, same_kind| {
        Part::Nth(Box::new(Count {
            step: 0,
            offset,
            from_end,
            same_kind,
            of: None,
        }))
    };
    Some(Part::State(match name {
        "first-child" => return Some(nth(1, false, false)),
        "last-child" => return Some(nth(1, true, false)),
        "first-of-type" => return Some(nth(1, false, true)),
        "last-of-type" => return Some(nth(1, true, true)),
        "only-child" | "only-of-type" => {
            let same_kind = name == "only-of-type";
            let parts = Box::new([nth(1, false, same_kind), nth(1, true, same_kind)]);
            return Some(Part::Is(Rc::from([Selector {
                parts,
                weight: Weight::default(),
                pseudo: None,
            }])));
        }
        "root" => State::Root,
        "scope" => State::Scope,
        "host" => return Some(Part::Host(None)),
        "empty" => State::Empty,
        "hover" => State::Hover,
        "active" => State::Active,
        "focus" => State::Focus,
        "focus-visible" => State::FocusVisible,
        "focus-within" => State::FocusWithin,
        "target" => State::Target,
        "link" | "any-link" | "-webkit-any-link" => State::Link,
        "visited" => State::Visited,
        "enabled" => State::Enabled,
        "disabled" => State::Disabled,
        "checked" => State::Checked,
        "indeterminate" => State::Indeterminate,
        "default" => State::Default,
        "required" => State::Required,
        "optional" => State::Optional,
        "read-only" | "-moz-read-only" => State::ReadOnly,
        "read-write" | "-moz-read-write" => State::ReadWrite,
        "placeholder-shown" => State::PlaceholderShown,
        "valid" => State::Valid,
        "invalid" => State::Invalid,
        "user-valid"
        | "user-invalid"
        | "autofill"
        | "-webkit-autofill"
        | "fullscreen"
        | "-webkit-full-screen"
        | "popover-open"
        | "picture-in-picture"
        | "playing"
        | "paused"
        | "buffering"
        | "stalled"
        | "seeking"
        | "muted"
        | "volume-locked"
        | "current"
        | "past"
        | "future"
        | "target-within"
        | "active-view-transition"
        | "blank" => State::Never,
        "in-range" => State::InRange,
        "out-of-range" => State::OutOfRange,
        "open" => State::Open,
        "modal" => State::Modal,
        "defined" => State::Defined,
        "has-slotted" => State::HasSlotted,
        _ => return None,
    }))
}

#[derive(Clone, Copy)]
pub struct Matcher<'d> {
    pub document: &'d Document,
    pub situation: &'d Situation,
    pub host: Option<NodeId>,
    pub through: Option<NodeId>,
    pub pieces: &'d [String],
}

impl<'d> Matcher<'d> {
    #[must_use]
    pub const fn new(document: &'d Document, situation: &'d Situation) -> Self {
        Self {
            document,
            situation,
            host: None,
            through: None,
            pieces: &[],
        }
    }

    #[must_use]
    pub fn matches(&self, selector: &Selector, id: NodeId) -> bool {
        self.run(&selector.parts, id, self.situation.scope)
    }

    #[must_use]
    pub fn matches_from(&self, selector: &Selector, id: NodeId, scope: Option<NodeId>) -> bool {
        self.run(&selector.parts, id, scope)
    }

    #[must_use]
    pub fn any(&self, list: &[Selector], id: NodeId) -> bool {
        self.any_from(list, id, self.situation.scope)
    }

    fn any_from(&self, list: &[Selector], id: NodeId, scope: Option<NodeId>) -> bool {
        list.iter()
            .any(|selector| selector.pseudo.is_none() && self.run(&selector.parts, id, scope))
    }

    fn up(&self, id: NodeId) -> Option<NodeId> {
        if self.host == Some(id) {
            return None;
        }
        let parent = self.document.parent(id)?;
        if self.document.element(parent).is_some() {
            return Some(parent);
        }
        self.host
            .filter(|host| self.document.host_of(parent) == Some(*host))
    }

    fn is_top(&self, id: NodeId) -> bool {
        let parent = self.document.parent(id);
        parent.is_none_or(|parent| {
            self.document.element(parent).is_none() && self.document.host_of(parent).is_none()
        })
    }

    fn before(&self, id: NodeId) -> Option<NodeId> {
        core::iter::successors(self.document.node(id).previous, |at| {
            self.document.node(*at).previous
        })
        .find(|at| self.document.element(*at).is_some())
    }

    fn after(&self, id: NodeId) -> Option<NodeId> {
        core::iter::successors(self.document.node(id).next, |at| {
            self.document.node(*at).next
        })
        .find(|at| self.document.element(*at).is_some())
    }

    fn run(&self, parts: &[Part], mut id: NodeId, scope: Option<NodeId>) -> bool {
        for (index, part) in parts.iter().enumerate() {
            let Part::Join(join) = part else {
                if let Part::Slotted(list) | Part::Piece(_, list) = part {
                    let Some(through) = self.through else {
                        return false;
                    };
                    let has_names = match part {
                        Part::Piece(names, _) => names
                            .iter()
                            .all(|name| self.pieces.iter().any(|piece| **piece == **name)),
                        _ => self.pieces.is_empty(),
                    };
                    let outside = Self::new(self.document, self.situation);
                    if !has_names || !outside.any_from(list, id, scope) {
                        return false;
                    }
                    id = through;
                    continue;
                }
                if self.test(part, id, scope) {
                    continue;
                }
                return false;
            };
            let rest = parts.get(index + 1..).unwrap_or_default();
            if self.host == Some(id) {
                return false;
            }
            return match join {
                Join::Child => self
                    .up(id)
                    .is_some_and(|parent| self.run(rest, parent, scope)),
                Join::Next => self
                    .before(id)
                    .is_some_and(|before| self.run(rest, before, scope)),
                Join::Within => core::iter::successors(self.up(id), |at| self.up(*at))
                    .any(|above| self.run(rest, above, scope)),
                Join::Later => core::iter::successors(self.before(id), |at| self.before(*at))
                    .any(|before| self.run(rest, before, scope)),
            };
        }
        true
    }

    fn test(&self, part: &Part, id: NodeId, scope: Option<NodeId>) -> bool {
        let Some(element) = self.document.element(id) else {
            return false;
        };
        let is_loose = self.document.quirks == Quirks::Full;
        if self.host == Some(id) {
            let outside = Self::new(self.document, self.situation);
            return match part {
                Part::Host(None) => true,
                Part::Host(Some(list)) => outside.any_from(list, id, None),
                Part::Around(list) => self
                    .document
                    .shown_up(id)
                    .any(|at| outside.any_from(list, at, None)),
                Part::Is(list) => self.any_from(list, id, scope),
                Part::Not(list) => !self.any_from(list, id, scope),
                _ => false,
            };
        }
        match part {
            Part::Any => true,
            Part::Name(name, lower) => {
                let wanted = if element.space == Space::Html {
                    lower
                } else {
                    name
                };
                *element.name == **wanted
            }
            Part::Id(wanted) => element
                .attribute("id")
                .is_some_and(|id| same(id, wanted, is_loose)),
            Part::Class(wanted) => element.attribute("class").is_some_and(|classes| {
                classes
                    .split_ascii_whitespace()
                    .any(|class| same(class, wanted, is_loose))
            }),
            Part::Attribute(test) => test.matches(element),
            Part::Is(list) => self.any_from(list, id, scope),
            Part::Not(list) => !self.any_from(list, id, scope),
            Part::Has(list) => list.iter().any(|selector| self.has(selector, id)),
            Part::Nth(count) => self.counts(count, id, scope),
            Part::State(state) => self.state(*state, id, element, scope),
            Part::Language(wanted) => {
                let language = self.language(id);
                wanted.iter().any(|wanted| speaks(&language, wanted))
            }
            Part::Direction(is_right_to_left) => self.is_right_to_left(id) == *is_right_to_left,
            Part::Holds(name) => {
                let states = self.situation.states.get(&id);
                states.is_some_and(|states| states.contains(&**name))
            }
            Part::Join(_)
            | Part::Host(_)
            | Part::Around(_)
            | Part::Slotted(_)
            | Part::Piece(..) => false,
        }
    }

    fn has(&self, selector: &Selector, id: NodeId) -> bool {
        let scope = Some(id);
        let first = selector.parts.iter().rev().find_map(|part| match part {
            Part::Join(join) => Some(*join),
            _ => None,
        });
        let test = |at: NodeId| {
            self.document.element(at).is_some() && self.run(&selector.parts, at, scope)
        };
        if !matches!(first, Some(Join::Next | Join::Later)) {
            return self.document.descendants(id).any(test);
        }
        core::iter::successors(self.after(id), |at| self.after(*at))
            .any(|sibling| test(sibling) || self.document.descendants(sibling).any(test))
    }

    fn counts(&self, count: &Count, id: NodeId, scope: Option<NodeId>) -> bool {
        let Some(element) = self.document.element(id) else {
            return false;
        };
        let belongs = |at: &NodeId| {
            if count.same_kind {
                return self.document.element(*at).is_some_and(|other| {
                    other.name == element.name && other.space == element.space
                });
            }
            count
                .of
                .as_ref()
                .is_none_or(|list| self.any_from(list, *at, scope))
        };
        if count.of.is_some() && !belongs(&id) {
            return false;
        }
        let step = |at: &NodeId| {
            if count.from_end {
                self.after(*at)
            } else {
                self.before(*at)
            }
        };
        let most = if count.step == 0 {
            usize::try_from(count.offset).unwrap_or(0) + 1
        } else {
            usize::MAX
        };
        let others = core::iter::successors(step(&id), step)
            .filter(belongs)
            .take(most)
            .count();
        let place = i32::try_from(others + 1).unwrap_or(i32::MAX);
        let past = place - count.offset;
        if count.step == 0 {
            past == 0
        } else {
            past % count.step == 0 && past / count.step >= 0
        }
    }

    fn inherited<'a>(&'a self, id: NodeId, name: &str) -> Option<&'a str> {
        self.document
            .shown_up(id)
            .find_map(|at| self.document.element(at)?.attribute(name))
    }

    fn language(&self, id: NodeId) -> String {
        self.inherited(id, "lang")
            .unwrap_or_default()
            .to_ascii_lowercase()
    }

    #[must_use]
    pub fn is_right_to_left(&self, id: NodeId) -> bool {
        self.inherited(id, "dir")
            .is_some_and(|direction| direction.eq_ignore_ascii_case("rtl"))
    }

    #[must_use]
    pub fn is_disabled(&self, id: NodeId, element: &Element) -> bool {
        can_be_disabled(element)
            && (element.attribute("disabled").is_some()
                || core::iter::successors(self.up(id), |at| self.up(*at)).any(|above| {
                    self.document.element(above).is_some_and(|above| {
                        above.is("fieldset") && above.attribute("disabled").is_some()
                    })
                }))
    }

    #[must_use]
    pub fn is_checked(&self, id: NodeId, element: &Element) -> bool {
        if element.is("option") {
            let chosen = self.situation.checked.get(&id).copied();
            return chosen.unwrap_or_else(|| element.attribute("selected").is_some());
        }
        let kind = input_kind(element);
        matches!(kind.as_str(), "checkbox" | "radio")
            && self
                .situation
                .checked
                .get(&id)
                .copied()
                .unwrap_or_else(|| element.attribute("checked").is_some())
    }

    fn is_writable(&self, id: NodeId, element: &Element) -> bool {
        let is_field = element.is("textarea")
            || element.is("input")
                && !matches!(
                    input_kind(element).as_str(),
                    "checkbox"
                        | "radio"
                        | "button"
                        | "submit"
                        | "reset"
                        | "image"
                        | "hidden"
                        | "file"
                        | "range"
                        | "color"
                );
        if is_field {
            return element.attribute("readonly").is_none() && !self.is_disabled(id, element);
        }
        self.inherited(id, "contenteditable")
            .is_some_and(|value| !value.eq_ignore_ascii_case("false"))
    }

    #[must_use]
    pub fn value(&self, id: NodeId, element: &Element) -> String {
        if let Some(value) = self.situation.values.get(&id) {
            return value.clone();
        }
        if element.is("textarea") {
            return self.document.text(id);
        }
        String::from(element.attribute("value").unwrap_or_default())
    }

    #[must_use]
    pub fn is_valid(&self, id: NodeId, element: &Element) -> Option<bool> {
        if element.is("form") || element.is("fieldset") {
            return Some(self.document.descendants(id).all(|at| {
                self.document
                    .element(at)
                    .filter(|inner| !inner.is("fieldset"))
                    .and_then(|inner| self.is_valid(at, inner))
                    .unwrap_or(true)
            }));
        }
        if !is_field(element) || self.is_disabled(id, element) {
            return None;
        }
        let is_required = element.attribute("required").is_some();
        let is_missing = match input_kind(element).as_str() {
            "hidden" | "button" | "reset" => return None,
            "checkbox" | "radio" => !self.is_checked(id, element),
            _ if element.is("select") => false,
            _ => self.value(id, element).is_empty(),
        };
        let has_problem = self.situation.problems.contains_key(&id);
        Some(
            !(has_problem || is_required && is_missing)
                && self.is_in_range(id, element).unwrap_or(true),
        )
    }

    fn is_in_range(&self, id: NodeId, element: &Element) -> Option<bool> {
        if !matches!(input_kind(element).as_str(), "number" | "range") {
            return None;
        }
        let number = |name| element.attribute(name)?.trim().parse::<f64>().ok();
        let (least, most) = (number("min"), number("max"));
        if least.is_none() && most.is_none() {
            return None;
        }
        let Ok(value) = self.value(id, element).trim().parse::<f64>() else {
            return Some(true);
        };
        Some(least.is_none_or(|least| value >= least) && most.is_none_or(|most| value <= most))
    }

    fn state(&self, state: State, id: NodeId, element: &Element, scope: Option<NodeId>) -> bool {
        let situation = self.situation;
        let holds = |inner: Option<NodeId>| {
            inner.is_some_and(|inner| self.document.is_shown_within(inner, id))
        };
        let is_focused = || {
            let focused = situation.focused;
            focused.is_some_and(|focused| {
                focused == id || element.shadow.is_some() && self.document.told(focused, id) == id
            })
        };
        match state {
            State::Root => self.is_top(id),
            State::Scope => match scope {
                Some(scope) => scope == id,
                None => self.is_top(id),
            },
            State::Never | State::Visited => false,
            State::Empty => {
                self.document
                    .children(id)
                    .all(|child| match &self.document.node(child).content {
                        Content::Text(text) => text.is_empty(),
                        Content::Comment(_) | Content::Instruction { .. } => true,
                        _ => false,
                    })
            }
            State::Hover => holds(situation.hovered),
            State::Active => holds(situation.active),
            State::Focus => is_focused(),
            State::FocusVisible => situation.shows_focus && is_focused(),
            State::FocusWithin => holds(situation.focused),
            State::Target => situation.target == Some(id),
            State::Link => {
                (element.is("a") || element.is("area")) && element.attribute("href").is_some()
            }
            State::Enabled => can_be_disabled(element) && !self.is_disabled(id, element),
            State::Disabled => self.is_disabled(id, element),
            State::Checked => self.is_checked(id, element),
            State::Indeterminate => element.is("progress") && element.attribute("value").is_none(),
            State::Default => {
                element.attribute("checked").is_some() || element.attribute("selected").is_some()
            }
            State::Required => is_field(element) && element.attribute("required").is_some(),
            State::Optional => is_field(element) && element.attribute("required").is_none(),
            State::ReadWrite => self.is_writable(id, element),
            State::ReadOnly => !self.is_writable(id, element),
            State::PlaceholderShown => {
                element.attribute("placeholder").is_some() && self.value(id, element).is_empty()
            }
            State::Valid => self.is_valid(id, element) == Some(true),
            State::Invalid => self.is_valid(id, element) == Some(false),
            State::InRange => self.is_in_range(id, element) == Some(true),
            State::OutOfRange => self.is_in_range(id, element) == Some(false),
            State::Open => {
                (element.is("details") || element.is("dialog"))
                    && element.attribute("open").is_some()
            }
            State::Modal => situation.modal.contains(&id),
            State::HasSlotted => {
                element.is("slot")
                    && self.document.given_to(id).iter().any(|at| {
                        let slot = self.document.element(*at);
                        let slot = slot.filter(|element| element.is("slot"));
                        slot.is_none_or(|slot| self.state(state, *at, slot, scope))
                    })
            }
            State::Defined => {
                element.space != Space::Html
                    || situation.defined.contains(&id)
                    || !is_custom_name(&element.name) && element.attribute("is").is_none()
            }
        }
    }
}

fn same(one: &str, two: &str, is_loose: bool) -> bool {
    one == two || is_loose && one.eq_ignore_ascii_case(two)
}

fn speaks(language: &str, wanted: &str) -> bool {
    if wanted.is_empty() || language.is_empty() {
        return wanted == language;
    }
    let mut parts = language.split('-');
    let mut wanted = wanted.split('-');
    match (parts.next(), wanted.next()) {
        (_, Some("*")) => {}
        (one, two) if one == two => {}
        _ => return false,
    }
    wanted.all(|wanted| parts.any(|part| part == wanted))
}

fn is_field(element: &Element) -> bool {
    ["input", "select", "textarea"]
        .into_iter()
        .any(|name| element.is(name))
}

fn can_be_disabled(element: &Element) -> bool {
    is_field(element)
        || ["button", "option", "optgroup", "fieldset"]
            .into_iter()
            .any(|name| element.is(name))
}

#[must_use]
pub fn input_kind(element: &Element) -> String {
    if !element.is("input") {
        return String::new();
    }
    element
        .attribute("type")
        .unwrap_or("text")
        .to_ascii_lowercase()
}

impl AttributeTest {
    fn matches(&self, element: &Element) -> bool {
        let is_html = element.space == Space::Html;
        let name = if is_html { &self.lower } else { &self.name };
        let Some(attribute) = element.attributes.iter().find(|attribute| {
            matches!(attribute.space, AttributeSpace::None) && attribute.name == *name
        }) else {
            return false;
        };
        let any_case = self
            .any_case
            .unwrap_or_else(|| is_html && ignores_case(&self.lower));
        if any_case {
            self.holds(
                &attribute.value.to_ascii_lowercase(),
                &self.value.to_ascii_lowercase(),
            )
        } else {
            self.holds(&attribute.value, &self.value)
        }
    }

    fn holds(&self, value: &str, wanted: &str) -> bool {
        match self.compare {
            Compare::Present => true,
            Compare::Equal => value == wanted,
            Compare::Word => value.split_ascii_whitespace().any(|word| word == wanted),
            Compare::Dash => value
                .strip_prefix(wanted)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('-')),
            Compare::Start => !wanted.is_empty() && value.starts_with(wanted),
            Compare::End => !wanted.is_empty() && value.ends_with(wanted),
            Compare::Contains => !wanted.is_empty() && value.contains(wanted),
        }
    }
}

fn ignores_case(name: &str) -> bool {
    [
        "accept",
        "accept-charset",
        "align",
        "alink",
        "axis",
        "bgcolor",
        "charset",
        "checked",
        "clear",
        "codetype",
        "color",
        "compact",
        "declare",
        "defer",
        "dir",
        "direction",
        "disabled",
        "enctype",
        "face",
        "frame",
        "hreflang",
        "http-equiv",
        "lang",
        "language",
        "link",
        "media",
        "method",
        "multiple",
        "nohref",
        "noresize",
        "noshade",
        "nowrap",
        "readonly",
        "rel",
        "rev",
        "rules",
        "scope",
        "scrolling",
        "selected",
        "shape",
        "target",
        "text",
        "type",
        "valign",
        "valuetype",
        "vlink",
    ]
    .contains(&name)
}
