mod hints;
mod variables;
mod wardrobe;

use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use choscormobile_ui::Rgba;

use crate::css::color::Palette;
use crate::css::conditions::{self, Surroundings};
use crate::css::kinds::{
    Bidi, Context, Display, Float, LineHeight, LineStyle, Names, Overflow, Position, TextAlign,
};
use crate::css::properties::{Property, Style};
use crate::css::selectors::{List, Matcher, Part, Pseudo, Selector, Situation, Weight};
use crate::css::sheet::{self, Face, Gate, Gated, Keyframe, Sheet};
use crate::css::shorthands::{self, Declaration, Stated, Wide, mirrored};
use crate::css::tokens::Cursor;
use crate::css::values::Scale;
use crate::dom::{Document, Element, NodeId};

pub use wardrobe::plain_sheet;

const X_HEIGHT: f32 = 0.53;
const DIGIT: f32 = 0.6;
const CAPITAL: f32 = 0.7;
const NORMAL_LINE: f32 = 1.2;
const INLINE: u32 = u32::MAX;
const OWN: i16 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    Browser,
    Hint,
    Author,
}

#[derive(Clone)]
pub struct Worn {
    pub origin: Origin,
    pub sheet: Rc<Sheet>,
    pub media: Rc<str>,
    pub layer: Option<Rc<str>>,
}

struct Entry {
    selectors: List,
    index: usize,
    declarations: Rc<[Declaration]>,
    gates: Option<Rc<Gated>>,
    origin: Origin,
    layer: u32,
}

#[derive(Default)]
pub struct Rules {
    entries: Vec<Entry>,
    by_id: BTreeMap<String, Vec<usize>>,
    by_class: BTreeMap<String, Vec<usize>>,
    by_name: BTreeMap<Rc<str>, Vec<usize>>,
    rest: Vec<usize>,
    hosts: Vec<usize>,
    slotted: Vec<usize>,
    pieces: Vec<usize>,
    plain: usize,
    pub keyframes: BTreeMap<Rc<str>, Rc<[Keyframe]>>,
    pub faces: Vec<Face>,
    pub has_containers: bool,
}

#[derive(Default)]
pub struct Wardrobe {
    pub main: Rules,
    pub shadows: BTreeMap<NodeId, Rc<Rules>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Spot {
    rank: i16,
    home: Option<NodeId>,
    place: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Container {
    pub size: (Option<f32>, Option<f32>),
    pub names: Names,
    pub custom: Rc<Customs>,
}

pub struct Styles {
    nodes: Vec<Option<Rc<Style>>>,
    pseudo: BTreeMap<(NodeId, Pseudo), Rc<Style>>,
    root_font: f32,
}

#[derive(Clone)]
struct Item {
    stated: Stated,
    is_logical: bool,
    origin: Origin,
    layer: u32,
}

struct Found<'r> {
    declarations: &'r Rc<[Declaration]>,
    origin: Origin,
    layer: u32,
    rank: i16,
    weight: Weight,
    order: usize,
}

fn layer_ranks(worn: &[Worn]) -> BTreeMap<String, u32> {
    let mut first: BTreeMap<String, u32> = BTreeMap::new();
    let mut names = Vec::new();
    for (index, sheet) in worn.iter().enumerate() {
        for layer in sheet.layer.iter().chain(&sheet.sheet.layers) {
            let full = full_layer(index, sheet, layer);
            let mut end = 0;
            for part in full.split('.') {
                end += part.len();
                let name = String::from(full.get(..end).unwrap_or_default());
                end += 1;
                let next = u32::try_from(first.len()).unwrap_or(0);
                first.entry(name.clone()).or_insert_with(|| {
                    names.push(name);
                    next
                });
            }
        }
    }
    let mut keyed: Vec<(Vec<u32>, String)> = names
        .into_iter()
        .map(|name| {
            let mut key = Vec::new();
            let mut end = 0;
            for part in name.split('.') {
                end += part.len();
                key.push(first.get(name.get(..end).unwrap_or_default()).copied());
                end += 1;
            }
            let mut key: Vec<u32> = key.into_iter().flatten().collect();
            key.push(u32::MAX);
            (key, name)
        })
        .collect();
    keyed.sort();
    (0..)
        .zip(keyed)
        .map(|(rank, (_, name))| (name, rank))
        .collect()
}

fn full_layer(index: usize, worn: &Worn, layer: &str) -> String {
    let name = match &worn.layer {
        Some(outer) if **outer != *layer => [outer, ".", layer].concat(),
        _ => String::from(layer),
    };
    if name.contains('(') {
        return name.replace('(', &alloc::format!("({index}:"));
    }
    name
}

impl Rules {
    #[must_use]
    pub fn new(worn: &[Worn], around: &Surroundings) -> Self {
        let ranks = layer_ranks(worn);
        let mut rules = Self::default();
        for (index, sheet) in worn.iter().enumerate() {
            if !conditions::media(Cursor::new(&sheet.media), around) {
                continue;
            }
            for rule in &sheet.sheet.rules {
                let Some(gates) = open_gates(rule.gates.as_ref(), around) else {
                    continue;
                };
                let layer = rule.layer.as_ref().or(sheet.layer.as_ref());
                let layer = layer.map_or(u32::MAX - 1, |layer| {
                    let full = full_layer(index, sheet, layer);
                    ranks.get(&full).copied().unwrap_or(0)
                });
                rules.has_containers |= has_container(gates.as_ref());
                for selector in 0..rule.selectors.len() {
                    rules.plain += usize::from(sheet.origin == Origin::Browser);
                    rules.add(Entry {
                        selectors: Rc::clone(&rule.selectors),
                        index: selector,
                        declarations: Rc::clone(&rule.declarations),
                        gates: gates.clone(),
                        origin: sheet.origin,
                        layer,
                    });
                }
            }
            for (name, frames) in &sheet.sheet.keyframes {
                rules.keyframes.insert(Rc::clone(name), Rc::clone(frames));
            }
            rules.faces.extend(sheet.sheet.faces.iter().cloned());
        }
        rules
    }

    fn add(&mut self, entry: Entry) {
        let place = self.entries.len();
        let special = entry.selector().parts.iter().find(|part| {
            matches!(
                part,
                Part::Join(_)
                    | Part::Host(_)
                    | Part::Around(_)
                    | Part::Slotted(_)
                    | Part::Piece(..)
            )
        });
        let list = match special {
            Some(Part::Host(_) | Part::Around(_)) => Some(&mut self.hosts),
            Some(Part::Slotted(_)) => Some(&mut self.slotted),
            Some(Part::Piece(..)) => Some(&mut self.pieces),
            _ => None,
        };
        if let Some(list) = list {
            list.push(place);
            self.entries.push(entry);
            return;
        }
        let (mut id, mut class, mut name) = (None, None, None);
        for part in &entry.selector().parts {
            match part {
                Part::Id(found) => id = Some(found.to_ascii_lowercase()),
                Part::Class(found) => class = Some(found.to_ascii_lowercase()),
                Part::Name(_, lower) => name = Some(Rc::clone(lower)),
                Part::Join(_) => break,
                _ => {}
            }
        }
        let list = if let Some(id) = id {
            self.by_id.entry(id).or_default()
        } else if let Some(class) = class {
            self.by_class.entry(class).or_default()
        } else if let Some(name) = name {
            self.by_name.entry(name).or_default()
        } else {
            &mut self.rest
        };
        list.push(place);
        self.entries.push(entry);
    }

    fn candidates(&self, element: &Element) -> Vec<usize> {
        let mut found = self.rest.clone();
        let name = element.name.to_ascii_lowercase();
        found.extend(self.by_name.get(name.as_str()).into_iter().flatten());
        if let Some(id) = element.attribute("id") {
            let id = id.to_ascii_lowercase();
            found.extend(self.by_id.get(&id).into_iter().flatten());
        }
        if let Some(classes) = element.attribute("class") {
            for class in classes.split_ascii_whitespace() {
                let class = class.to_ascii_lowercase();
                found.extend(self.by_class.get(&class).into_iter().flatten());
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}

fn exported(pieces: &[String], sent: &str) -> Vec<String> {
    let pairs = sent.split(',').map(|pair| {
        let (inner, outer) = pair.split_once(':').unwrap_or((pair, pair));
        (inner.trim(), outer.trim())
    });
    pairs
        .filter(|(inner, _)| pieces.iter().any(|piece| *piece == *inner))
        .map(|(_, outer)| String::from(outer))
        .collect()
}

impl Entry {
    fn selector(&self) -> &Selector {
        &self.selectors[self.index]
    }
}

fn has_container(gates: Option<&Rc<Gated>>) -> bool {
    core::iter::successors(gates, |gated| gated.outer.as_ref())
        .any(|gated| matches!(gated.gate, Gate::Container(..)))
}

#[expect(clippy::option_option)]
fn open_gates(gates: Option<&Rc<Gated>>, around: &Surroundings) -> Option<Option<Rc<Gated>>> {
    let mut is_plain = true;
    for gated in core::iter::successors(gates, |gated| gated.outer.as_ref()) {
        match &gated.gate {
            Gate::Media(media) => {
                conditions::media(Cursor::new(media), around).then_some(())?;
            }
            _ => is_plain = false,
        }
    }
    Some(gates.filter(|_| !is_plain).cloned())
}

impl Default for Styles {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            pseudo: BTreeMap::new(),
            root_font: 16.0,
        }
    }
}

impl Styles {
    #[must_use]
    pub fn of(&self, id: NodeId) -> Option<&Rc<Style>> {
        self.nodes.get(id.index())?.as_ref()
    }

    #[must_use]
    pub fn pseudo(&self, id: NodeId, pseudo: Pseudo) -> Option<&Rc<Style>> {
        self.pseudo.get(&(id, pseudo))
    }
}

type Shared = BTreeMap<(usize, Vec<Spot>), (Rc<Style>, Rc<Style>)>;

pub struct Styler<'s> {
    pub document: &'s Document,
    pub rules: &'s Wardrobe,
    pub situation: &'s Situation,
    pub around: Surroundings,
    pub containers: &'s BTreeMap<NodeId, Container>,
    initial: Rc<Style>,
    shared: RefCell<Shared>,
}

impl<'s> Styler<'s> {
    #[must_use]
    pub fn new(
        document: &'s Document,
        rules: &'s Wardrobe,
        situation: &'s Situation,
        around: Surroundings,
        containers: &'s BTreeMap<NodeId, Container>,
    ) -> Self {
        Self {
            document,
            rules,
            situation,
            around,
            containers,
            initial: Rc::new(Style::initial()),
            shared: RefCell::default(),
        }
    }

    #[must_use]
    pub fn all(&self) -> Styles {
        let mut styles = Styles {
            nodes: alloc::vec![None; self.document.len()],
            ..Styles::default()
        };
        for id in self.document.flat(Document::ROOT) {
            let Some(element) = self.document.element(id) else {
                continue;
            };
            let parent = self.document.flat_parent(id);
            let above = parent.and_then(|parent| styles.of(parent)).cloned();
            let is_root = parent == Some(Document::ROOT);
            let parent = match above {
                Some(above) if above.shape.display == Display::None => continue,
                Some(above) => above,
                None if is_root => Rc::clone(&self.initial),
                None => continue,
            };
            let style = self.one(id, element, &parent, styles.root_font, &mut styles.pseudo);
            if is_root {
                styles.root_font = style.text.font_size;
            }
            styles.nodes[id.index()] = Some(style);
        }
        styles
    }

    #[must_use]
    pub fn under(
        &self,
        id: NodeId,
        parent: Option<&Rc<Style>>,
        styles: &Styles,
    ) -> Option<Rc<Style>> {
        let element = self.document.element(id)?;
        let above = self.document.flat_parent(id);
        let known = above.and_then(|above| styles.of(above));
        let is_home =
            parent.is_none_or(|parent| known.is_some_and(|known| Rc::ptr_eq(known, parent)));
        if is_home && let Some(known) = styles.of(id) {
            return Some(Rc::clone(known));
        }
        let parent = parent.cloned().or_else(|| self.under(above?, None, styles));
        let parent = parent.unwrap_or_else(|| Rc::clone(&self.initial));
        let mut pseudo = BTreeMap::new();
        Some(self.one(id, element, &parent, styles.root_font, &mut pseudo))
    }

    fn rules_in(&self, home: Option<NodeId>) -> Option<&Rules> {
        match home {
            Some(root) => self.rules.shadows.get(&root).map(|rules| &**rules),
            None => Some(&self.rules.main),
        }
    }

    fn entry(&self, spot: Spot) -> Option<&Entry> {
        self.rules_in(spot.home)?.entries.get(spot.place)
    }

    fn home_of(&self, id: NodeId) -> Option<NodeId> {
        if self.document.shadows.is_empty() {
            return None;
        }
        let root = self.document.root_of(id);
        self.document.host_of(root).map(|_| root)
    }

    fn matched(&self, id: NodeId, element: &Element) -> Vec<(Spot, Option<Pseudo>)> {
        let matcher = Matcher::new(self.document, self.situation);
        let mut found = Vec::new();
        let mut keep = |home, rank, matcher: &Matcher<'_>, places: &[usize]| {
            let Some(rules) = self.rules_in(home) else {
                return;
            };
            for place in places.iter().copied() {
                let entry = &rules.entries[place];
                let selector = entry.selector();
                if matcher.matches(selector, id) && self.passes(entry.gates.as_ref(), id, selector)
                {
                    found.push((Spot { rank, home, place }, selector.pseudo));
                }
            }
        };
        let home = self.home_of(id);
        let mut plain = self.rules.main.candidates(element);
        if home.is_some() {
            plain.retain(|place| *place < self.rules.main.plain);
        }
        keep(None, OWN, &matcher, &plain);
        if self.document.shadows.is_empty() {
            return found;
        }
        if let Some(root) = home
            && let Some(rules) = self.rules_in(home)
        {
            let host = self.document.host_of(root);
            keep(
                home,
                OWN,
                &Matcher { host, ..matcher },
                &rules.candidates(element),
            );
        }
        if let Some(root) = element.shadow
            && let Some(rules) = self.rules_in(Some(root))
        {
            let host = Some(id);
            keep(Some(root), 0, &Matcher { host, ..matcher }, &rules.hosts);
        }
        let mut rank = OWN - 1;
        let mut slot = self.document.slot_of(id);
        while let Some(through) = slot {
            let root = self.document.root_of(through);
            if let Some(rules) = self.rules_in(Some(root)) {
                let host = self.document.host_of(root);
                let inside = Matcher {
                    host,
                    through: slot,
                    ..matcher
                };
                keep(Some(root), rank, &inside, &rules.slotted);
            }
            rank -= 1;
            slot = self.document.slot_of(through);
        }
        if let (Some(root), Some(names)) = (home, element.attribute("part")) {
            let mut pieces: Vec<String> =
                names.split_ascii_whitespace().map(String::from).collect();
            let (mut root, mut rank) = (root, OWN + 1);
            while let Some(host) = self.document.host_of(root)
                && !pieces.is_empty()
            {
                let home = self.home_of(host);
                if let Some(rules) = self.rules_in(home) {
                    let outside = Matcher {
                        host: home.and_then(|home| self.document.host_of(home)),
                        through: Some(host),
                        pieces: &pieces,
                        ..matcher
                    };
                    keep(home, rank, &outside, &rules.pieces);
                }
                let sent = self.document.element(host);
                let sent = sent.and_then(|host| host.attribute("exportparts"));
                pieces = exported(&pieces, sent.unwrap_or_default());
                let Some(home) = home else {
                    break;
                };
                root = home;
                rank += 1;
            }
        }
        found
    }

    fn passes(&self, gates: Option<&Rc<Gated>>, id: NodeId, selector: &Selector) -> bool {
        core::iter::successors(gates, |gated| gated.outer.as_ref()).all(|gated| match &gated.gate {
            Gate::Media(_) => true,
            Gate::Container(name, query) => self.in_container(id, name.as_deref(), query),
            Gate::Scope(start, end) => self.in_scope(id, start, end.as_ref(), selector),
        })
    }

    fn in_container(&self, id: NodeId, name: Option<&str>, query: &str) -> bool {
        let found = self
            .document
            .shown_up(id)
            .skip(1)
            .filter_map(|at| self.containers.get(&at))
            .find(|container| {
                name.is_none_or(|name| container.names.iter().any(|known| **known == *name))
            });
        found.is_some_and(|container| {
            conditions::container(
                Cursor::new(query),
                container.size,
                &self.scale(16.0),
                &|name| {
                    container
                        .custom
                        .get(name)
                        .map(|value| String::from(&**value))
                },
            )
        })
    }

    fn in_scope(&self, id: NodeId, start: &List, end: Option<&List>, selector: &Selector) -> bool {
        let matcher = Matcher::new(self.document, self.situation);
        let mut is_ended = false;
        for at in core::iter::successors(Some(id), |at| self.document.parent(*at)) {
            is_ended |= end.is_some_and(|end| matcher.any(end, at));
            if matcher.any(start, at) {
                return !is_ended && matcher.matches_from(selector, id, Some(at));
            }
        }
        false
    }

    const fn scale(&self, root_font: f32) -> Scale {
        Scale {
            font: root_font,
            root_font,
            x_height: X_HEIGHT,
            digit: DIGIT,
            capital: CAPITAL,
            line: root_font * NORMAL_LINE,
            root_line: root_font * NORMAL_LINE,
            view: self.around.view,
            container: self.around.view,
        }
    }

    fn one(
        &self,
        id: NodeId,
        element: &Element,
        parent: &Rc<Style>,
        root_font: f32,
        pseudo: &mut BTreeMap<(NodeId, Pseudo), Rc<Style>>,
    ) -> Rc<Style> {
        let matched = self.matched(id, element);
        let own: Vec<Spot> = matched
            .iter()
            .filter(|(_, pseudo)| pseudo.is_none())
            .map(|(place, _)| *place)
            .collect();
        let hints = hints::of(self.document, id, element);
        let inline = element.attribute("style").map(sheet::declarations);
        let is_plain = hints.is_empty() && inline.is_none();
        let key = (Rc::as_ptr(parent).addr(), own);
        let known = is_plain.then(|| {
            let shared = self.shared.borrow();
            shared.get(&key).map(|(_, style)| Rc::clone(style))
        });
        let style = if let Some(Some(known)) = known {
            known
        } else {
            let hints: Rc<[Declaration]> = hints.into();
            let inline: Rc<[Declaration]> = inline.unwrap_or_default().into();
            let extra = [(&hints, Origin::Hint), (&inline, Origin::Author)];
            let is_root = self.document.parent(id) == Some(Document::ROOT);
            let style = Rc::new(self.dress(&key.1, &extra, parent, root_font, is_root));
            if is_plain {
                let held = (Rc::clone(parent), Rc::clone(&style));
                self.shared.borrow_mut().insert(key, held);
            }
            style
        };
        for (_, kind) in &matched {
            let Some(kind) = *kind else {
                continue;
            };
            if pseudo.contains_key(&(id, kind)) {
                continue;
            }
            let places: Vec<Spot> = matched
                .iter()
                .filter(|(_, other)| *other == Some(kind))
                .map(|(place, _)| *place)
                .collect();
            let dressed = self.dress(&places, &[], &style, root_font, false);
            pseudo.insert((id, kind), Rc::new(dressed));
        }
        style
    }

    fn dress(
        &self,
        places: &[Spot],
        extra: &[(&Rc<[Declaration]>, Origin)],
        parent: &Rc<Style>,
        root_font: f32,
        is_root: bool,
    ) -> Style {
        let mut found: Vec<Found<'_>> = places
            .iter()
            .filter_map(|spot| {
                let entry = self.entry(*spot)?;
                Some(Found {
                    declarations: &entry.declarations,
                    origin: entry.origin,
                    layer: entry.layer,
                    rank: spot.rank,
                    weight: entry.selector().weight,
                    order: spot.place,
                })
            })
            .collect();
        found.extend(extra.iter().map(|(declarations, origin)| Found {
            declarations,
            origin: *origin,
            layer: INLINE,
            rank: OWN,
            weight: Weight::default(),
            order: 0,
        }));
        found.sort_by_key(|found| {
            let order = (found.weight, found.order);
            (found.origin, found.rank, found.layer, order)
        });
        let items = Self::ordered(&found, parent);
        self.worn(&items, parent, root_font, is_root)
    }

    fn ordered(found: &[Found<'_>], parent: &Style) -> (Vec<Item>, Rc<Customs>) {
        let mut ranked: Vec<(&Declaration, &Found<'_>)> = Vec::new();
        for found in found {
            let plain = found.declarations.iter();
            let plain = plain.filter(|declaration| !declaration.is_important);
            ranked.extend(plain.map(|declaration| (declaration, found)));
        }
        let mut groups: Vec<(Origin, i16, u32)> = found
            .iter()
            .map(|found| (found.origin, found.rank, found.layer))
            .collect();
        groups.dedup();
        let strength = |(origin, rank, layer): &(Origin, i16, u32)| {
            let is_inline = *layer == INLINE;
            (*origin, *rank, if is_inline { 0 } else { *layer + 1 })
        };
        groups.sort_by_key(strength);
        for group in groups.iter().rev() {
            let same = found
                .iter()
                .filter(|found| (found.origin, found.rank, found.layer) == *group);
            for found in same {
                let strong = found.declarations.iter();
                let strong = strong.filter(|declaration| declaration.is_important);
                ranked.extend(strong.map(|declaration| (declaration, found)));
            }
        }
        let customs =
            variables::resolve(ranked.iter().map(|(declaration, _)| *declaration), parent);
        let mut items = Vec::new();
        for (declaration, found) in ranked {
            let item = |stated| Item {
                stated,
                is_logical: declaration.is_logical,
                origin: found.origin,
                layer: found.layer,
            };
            match &declaration.stated {
                Stated::Custom(..) => {}
                Stated::Later(name, source) => {
                    let stated =
                        variables::substitute(source, &|name| customs.get(name).map(Rc::clone))
                            .and_then(|source| shorthands::read(name, Cursor::new(&source)))
                            .or_else(|| shorthands::read(name, Cursor::new("unset")));
                    items.extend(stated.into_iter().flatten().map(item));
                }
                stated => items.push(item(stated.clone())),
            }
        }
        (items, customs)
    }

    fn worn(
        &self,
        (items, customs): &(Vec<Item>, Rc<Customs>),
        parent: &Style,
        root_font: f32,
        is_root: bool,
    ) -> Style {
        let mut style = parent.child(&self.initial);
        style.custom = Rc::clone(customs);
        let mut context = Context {
            scale: self.scale(root_font),
            palette: Palette::new(parent.text.color, self.is_dark(parent)),
            parent,
            initial: &self.initial,
        };
        context.scale.font = parent.text.font_size;
        let early = |property| {
            matches!(
                property,
                Property::FontSize
                    | Property::Direction
                    | Property::ColorScheme
                    | Property::LineHeight
            )
        };
        let run = |wanted: &dyn Fn(Property) -> bool, style: &mut Style, context: &Context<'_>| {
            for index in 0..items.len() {
                self.wear(items, index, wanted, style, context);
            }
        };
        run(
            &|property| property == Property::FontSize,
            &mut style,
            &context,
        );
        context.scale.font = style.text.font_size;
        if is_root {
            context.scale.root_font = style.text.font_size;
        }
        run(
            &|property| early(property) && property != Property::FontSize,
            &mut style,
            &context,
        );
        context.scale.line = match style.text.line_height {
            LineHeight::Normal => style.text.font_size * NORMAL_LINE,
            LineHeight::Times(times) => style.text.font_size * times,
            LineHeight::Length(length) => length,
        };
        context.palette = Palette::new(parent.text.color, self.is_dark(&style));
        run(
            &|property| property == Property::Color,
            &mut style,
            &context,
        );
        context.palette = Palette::new(style.text.color, self.is_dark(&style));
        run(
            &|property| !early(property) && property != Property::Color,
            &mut style,
            &context,
        );
        settle(&mut style, parent, is_root);
        style
    }

    fn is_dark(&self, style: &Style) -> bool {
        self.around.is_dark && style.text.schemes.dark
    }

    fn wear(
        &self,
        items: &[Item],
        index: usize,
        wanted: &dyn Fn(Property) -> bool,
        style: &mut Style,
        context: &Context<'_>,
    ) {
        let item = &items[index];
        match &item.stated {
            Stated::Value(declared) => {
                if !wanted(declared.property()) {
                    return;
                }
                if item.is_logical && is_right_to_left(style) {
                    mirrored(declared.clone()).apply(style, context);
                } else {
                    declared.apply(style, context);
                }
            }
            Stated::Wide(property, wide) => {
                if !wanted(*property) {
                    return;
                }
                self.reset(items, index, *property, *wide, style, context);
            }
            Stated::Custom(..) | Stated::Later(..) => {}
        }
    }

    fn reset(
        &self,
        items: &[Item],
        index: usize,
        property: Property,
        wide: Wide,
        style: &mut Style,
        context: &Context<'_>,
    ) {
        let item = &items[index];
        let unset = if property.inherits() {
            context.parent
        } else {
            context.initial
        };
        let is_earlier = |other: &Item| match wide {
            Wide::Revert => other.origin < item.origin,
            _ => (other.origin, other.layer) < (item.origin, item.layer),
        };
        match wide {
            Wide::Inherit => property.copy(style, context.parent),
            Wide::Initial => property.copy(style, context.initial),
            Wide::Unset => property.copy(style, unset),
            Wide::Revert | Wide::RevertLayer => {
                property.copy(style, unset);
                let earlier = items.get(..index).unwrap_or_default();
                let found = earlier.iter().rposition(|other| {
                    let same = match &other.stated {
                        Stated::Value(declared) => declared.property() == property,
                        Stated::Wide(other, _) => *other == property,
                        _ => false,
                    };
                    same && is_earlier(other)
                });
                if let Some(found) = found {
                    self.wear(items, found, &|_| true, style, context);
                }
            }
        }
    }
}

pub type Customs = BTreeMap<Rc<str>, Rc<str>>;

fn is_right_to_left(style: &Style) -> bool {
    style.text.direction == crate::css::kinds::Direction::RightToLeft
}

fn settle(style: &mut Style, parent: &Style, is_root: bool) {
    let shape = Rc::clone(&style.shape);
    let is_taken_out = matches!(shape.position, Position::Absolute | Position::Fixed);
    let is_item = matches!(
        parent.shape.display,
        Display::Flex
            | Display::InlineFlex
            | Display::OldFlex
            | Display::InlineOldFlex
            | Display::Grid
            | Display::InlineGrid
    );
    let must_be_block = is_root || is_taken_out || is_item || shape.float != Float::None;
    let hides = |overflow: Overflow| !matches!(overflow, Overflow::Visible | Overflow::Clip);
    let widths = [
        (shape.border_top_style, shape.border_top_width),
        (shape.border_right_style, shape.border_right_width),
        (shape.border_bottom_style, shape.border_bottom_width),
        (shape.border_left_style, shape.border_left_width),
    ];
    let has_hidden_line = widths
        .into_iter()
        .any(|(line, width)| matches!(line, LineStyle::None | LineStyle::Hidden) && width != 0.0);
    let is_uneven = hides(shape.overflow_x) != hides(shape.overflow_y);
    let is_floating = shape.float != Float::None && (is_taken_out || is_item);
    if must_be_block && shape.display.blockified() != shape.display
        || has_hidden_line
        || is_uneven
        || is_floating
    {
        let shape = Rc::make_mut(&mut style.shape);
        if must_be_block {
            shape.display = shape.display.blockified();
        }
        let width_of = |(line, width)| {
            if matches!(line, LineStyle::None | LineStyle::Hidden) {
                0.0
            } else {
                width
            }
        };
        let [top, right, bottom, left] = widths.map(width_of);
        shape.border_top_width = top;
        shape.border_right_width = right;
        shape.border_bottom_width = bottom;
        shape.border_left_width = left;
        if is_uneven {
            let settled = |overflow| match overflow {
                Overflow::Visible => Overflow::Auto,
                Overflow::Clip => Overflow::Hidden,
                other => other,
            };
            shape.overflow_x = settled(shape.overflow_x);
            shape.overflow_y = settled(shape.overflow_y);
        }
        if is_floating {
            shape.float = Float::None;
        }
    }
    if matches!(
        style.paint.outline_style,
        LineStyle::None | LineStyle::Hidden
    ) && style.paint.outline_width != 0.0
    {
        Rc::make_mut(&mut style.paint).outline_width = 0.0;
    }
    if style.text.text_align == TextAlign::Parent {
        let align = match (parent.text.text_align, is_right_to_left(parent)) {
            (TextAlign::Start, false) | (TextAlign::End, true) => TextAlign::Left,
            (TextAlign::Start, true) | (TextAlign::End, false) => TextAlign::Right,
            (align, _) => align,
        };
        Rc::make_mut(&mut style.text).text_align = align;
    }
}

#[must_use]
pub const fn overrides_order(bidi: Bidi) -> bool {
    matches!(bidi, Bidi::Override | Bidi::IsolateOverride)
}

#[must_use]
pub fn lettered(text: &str, size: f32, view: (f32, f32)) -> Option<Style> {
    let stated = shorthands::read("font", Cursor::new(text))?;
    let mut initial = Style::initial();
    Rc::make_mut(&mut initial.text).font_size = size;
    let mut style = initial.clone();
    let context = Context {
        scale: Scale {
            font: size,
            root_font: size,
            x_height: X_HEIGHT,
            digit: DIGIT,
            capital: CAPITAL,
            line: size * NORMAL_LINE,
            root_line: size * NORMAL_LINE,
            view,
            container: view,
        },
        palette: Palette::new(initial.text.color, false),
        parent: &initial,
        initial: &initial,
    };
    for stated in stated {
        match stated {
            Stated::Value(declared) => declared.apply(&mut style, &context),
            Stated::Wide(_, Wide::Initial) => {}
            _ => return None,
        }
    }
    Some(style)
}

#[must_use]
pub fn side_color(color: Option<Rgba>, style: &Style) -> Rgba {
    color.unwrap_or(style.text.color)
}
