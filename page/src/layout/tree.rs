use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::counting::{self, Counters};
use crate::css::kinds::{
    Align, ContentPart, Contents, Display, FlexDirection, Float, Image, ListPlace, Position,
    SpaceCollapse, WrapMode,
};
use crate::css::properties::Style;
use crate::css::selectors::{Matcher, Pseudo, Situation, input_kind};
use crate::css::values::{Extent, Length};
use crate::dom::{Content, Document, Element, NodeId, Space};
use crate::style::Styles;

pub type BoxId = usize;

const EMPTY: &str = "\u{200B}";
const DEEPEST: u16 = 400;

#[derive(Clone, Debug, PartialEq)]
pub enum Replaced {
    Picture(Rc<str>),
    Drawing,
    Blank,
    Check,
    Radio,
    Range,
    Progress,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Element,
    Text(Rc<str>),
    Break,
    Replaced(Replaced),
}

pub struct LayoutBox {
    pub style: Rc<Style>,
    pub source: Option<NodeId>,
    pub pseudo: Option<Pseudo>,
    pub kind: Kind,
    pub children: Vec<BoxId>,
    pub marker: Option<(Rc<str>, Rc<Style>)>,
    pub natural: Natural,
    pub spans: (u16, u16),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Natural {
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub ratio: Option<f32>,
}

pub struct Tree {
    pub boxes: Vec<LayoutBox>,
    pub root: BoxId,
    pub order: Vec<u32>,
}

pub struct Builder<'b> {
    pub document: &'b Document,
    pub styles: &'b Styles,
    pub situation: &'b Situation,
    pub pictures: &'b dyn Fn(&str) -> Option<(f32, f32)>,
    initial: Style,
    boxes: Vec<LayoutBox>,
    counters: Counters,
    quotes: usize,
}

impl LayoutBox {
    #[must_use]
    pub fn is_out(&self) -> bool {
        matches!(self.kind, Kind::Element | Kind::Replaced(_))
            && matches!(
                self.style.shape.position,
                Position::Absolute | Position::Fixed
            )
    }

    #[must_use]
    pub fn is_floating(&self) -> bool {
        matches!(self.kind, Kind::Element | Kind::Replaced(_))
            && self.style.shape.float != Float::None
            && !self.is_out()
    }

    #[must_use]
    pub fn is_inline(&self) -> bool {
        match self.kind {
            Kind::Text(_) | Kind::Break => true,
            Kind::Element | Kind::Replaced(_) => self.style.shape.display.is_inline_level(),
        }
    }

    const fn is_element(&self) -> bool {
        matches!(self.kind, Kind::Element)
    }
}

impl Tree {
    #[must_use]
    pub fn is_blank(&self, id: BoxId) -> bool {
        let found = &self.boxes[id];
        let collapse = found.style.text.space_collapse;
        matches!(&found.kind, Kind::Text(text) if is_blank(text, collapse))
    }
}

fn is_blank(text: &str, collapse: SpaceCollapse) -> bool {
    match collapse {
        SpaceCollapse::Collapse => text
            .trim_matches([' ', '\n', '\t', '\r', '\u{C}'])
            .is_empty(),
        SpaceCollapse::PreserveBreaks => text.trim_matches([' ', '\t', '\r']).is_empty(),
        _ => false,
    }
}

impl<'b> Builder<'b> {
    #[must_use]
    pub fn new(
        document: &'b Document,
        styles: &'b Styles,
        situation: &'b Situation,
        pictures: &'b dyn Fn(&str) -> Option<(f32, f32)>,
    ) -> Self {
        let mut initial = Style::initial();
        let shape = Rc::make_mut(&mut initial.shape);
        shape.border_top_width = 0.0;
        shape.border_right_width = 0.0;
        shape.border_bottom_width = 0.0;
        shape.border_left_width = 0.0;
        Self {
            document,
            styles,
            situation,
            pictures,
            initial,
            boxes: Vec::new(),
            counters: Counters::default(),
            quotes: 0,
        }
    }

    #[must_use]
    pub fn build(mut self) -> Tree {
        let initial = Rc::new(self.initial.clone());
        let mut top = Vec::new();
        for id in self.document.children(Document::ROOT) {
            self.node(id, &initial, &mut top, DEEPEST);
        }
        let mut style = Style::clone(&initial);
        Rc::make_mut(&mut style.shape).display = Display::FlowRoot;
        let root = self.add(Rc::new(style), None, Kind::Element, top);
        let mut order = alloc::vec![0; self.boxes.len()];
        let mut open = alloc::vec![root];
        let mut count = 0;
        while let Some(id) = open.pop() {
            order[id] = count;
            count += 1;
            open.extend(self.boxes[id].children.iter().rev());
        }
        Tree {
            boxes: self.boxes,
            root,
            order,
        }
    }

    fn add(
        &mut self,
        style: Rc<Style>,
        source: Option<NodeId>,
        kind: Kind,
        children: Vec<BoxId>,
    ) -> BoxId {
        self.boxes.push(LayoutBox {
            style,
            source,
            pseudo: None,
            kind,
            children,
            marker: None,
            natural: Natural::default(),
            spans: (1, 1),
        });
        self.boxes.len() - 1
    }

    fn nameless(&mut self, parent: &Style, display: Display, children: Vec<BoxId>) -> BoxId {
        let mut style = parent.child(&self.initial);
        Rc::make_mut(&mut style.shape).display = display;
        self.add(Rc::new(style), None, Kind::Element, children)
    }

    fn text(&mut self, parent: &Rc<Style>, source: Option<NodeId>, text: &str) -> BoxId {
        let text = Kind::Text(Rc::from(text));
        self.add(Rc::clone(parent), source, text, Vec::new())
    }

    fn node(&mut self, id: NodeId, parent: &Rc<Style>, out: &mut Vec<BoxId>, depth: u16) {
        let Some(depth) = depth.checked_sub(1) else {
            return;
        };
        let element = match &self.document.node(id).content {
            Content::Text(text) => {
                if !text.is_empty() {
                    let text = self.text(parent, Some(id), text);
                    out.push(text);
                }
                return;
            }
            Content::Element(element) => element,
            _ => return,
        };
        let Some(style) = self.styles.of(id) else {
            return;
        };
        let style = Rc::clone(style);
        if style.shape.display == Display::None {
            return;
        }
        if element.is("br") {
            let line = self.add(style, Some(id), Kind::Break, Vec::new());
            out.push(line);
            return;
        }
        if element.is("wbr") {
            let text = self.text(&style, Some(id), EMPTY);
            out.push(text);
            return;
        }
        let level = self.counters.enter(&style);
        if element.is("ol") {
            let start = element
                .attribute("start")
                .and_then(|start| start.trim().parse().ok());
            self.counters.set("list-item", start.unwrap_or(1) - 1);
        }
        if element.is("li")
            && let Some(value) = element
                .attribute("value")
                .and_then(|value| value.trim().parse().ok())
        {
            self.counters.set("list-item", value);
        }
        if let Some((kind, natural)) = self.replaced(id, element, &style) {
            let found = self.add(style, Some(id), Kind::Replaced(kind), Vec::new());
            self.boxes[found].natural = natural;
            out.push(found);
            self.counters.leave(level);
            return;
        }
        let mut children = Vec::new();
        let marker = self.marker(id, &style, &mut children);
        self.generated(id, Pseudo::Before, &style, &mut children);
        let style = if let Some(style) = self.field(id, element, &style, &mut children) {
            style
        } else {
            for child in self.document.children(id) {
                self.node(child, &style, &mut children, depth);
            }
            style
        };
        self.generated(id, Pseudo::After, &style, &mut children);
        self.counters.leave(level);
        if style.shape.display == Display::Contents {
            out.append(&mut children);
            return;
        }
        if let Some(own) = self.styles.pseudo(id, Pseudo::FirstLetter).cloned()
            && matches!(
                style.shape.display,
                Display::Block
                    | Display::FlowRoot
                    | Display::ListItem
                    | Display::InlineBlock
                    | Display::Cell
                    | Display::Caption
            )
        {
            self.first_letter(&mut children, &own, DEEPEST);
        }
        let children = self.arranged(&style, children);
        let found = self.add(style, Some(id), Kind::Element, children);
        let span = |name| {
            let count = element.attribute(name)?.trim().parse::<u16>().ok()?;
            Some(count.clamp(1, 1000))
        };
        self.boxes[found].spans = if element.is("col") || element.is("colgroup") {
            (span("span").unwrap_or(1), 1)
        } else {
            (span("colspan").unwrap_or(1), span("rowspan").unwrap_or(1))
        };
        self.boxes[found].marker = marker;
        out.push(found);
    }

    fn first_letter(&mut self, children: &mut Vec<BoxId>, own: &Rc<Style>, depth: u16) -> bool {
        let Some(depth) = depth.checked_sub(1) else {
            return true;
        };
        let mut index = 0;
        while let Some(child) = children.get(index).copied() {
            let found = &self.boxes[child];
            if found.is_out() || found.is_floating() || self.is_empty_text(child) {
                index += 1;
                continue;
            }
            if let Kind::Text(text) = &found.kind {
                let (source, style) = (found.source, Rc::clone(&found.style));
                let Some((before, letter, after)) = split_letter(text) else {
                    return true;
                };
                let (before, letter, after): (Rc<str>, Rc<str>, Rc<str>) =
                    (before.into(), letter.into(), after.into());
                let mut new = Vec::new();
                if !before.is_empty() {
                    new.push(self.text(&style, source, &before));
                }
                let inside = self.text(own, source, &letter);
                let wrapper = self.add(Rc::clone(own), source, Kind::Element, alloc::vec![inside]);
                self.boxes[wrapper].pseudo = Some(Pseudo::FirstLetter);
                new.push(wrapper);
                if !after.is_empty() {
                    new.push(self.text(&style, source, &after));
                }
                children.splice(index..=index, new);
                return true;
            }
            let goes_in = found.is_element()
                && matches!(
                    found.style.shape.display,
                    Display::Inline | Display::Block | Display::ListItem | Display::FlowRoot
                );
            if !goes_in {
                return true;
            }
            let mut inside = core::mem::take(&mut self.boxes[child].children);
            let is_done = self.first_letter(&mut inside, own, depth);
            self.boxes[child].children = inside;
            if is_done {
                return true;
            }
            index += 1;
        }
        false
    }

    fn marker(
        &mut self,
        id: NodeId,
        style: &Rc<Style>,
        children: &mut Vec<BoxId>,
    ) -> Option<(Rc<str>, Rc<Style>)> {
        if style.shape.display != Display::ListItem {
            return None;
        }
        let own = self.styles.pseudo(id, Pseudo::Marker).cloned();
        let text = match own.as_ref().map(|own| &own.shape.contents) {
            Some(Contents::None) => return None,
            Some(Contents::Parts(parts)) => self.written(id, parts),
            _ => counting::marker(&style.text.list_type, self.counters.get("list-item")),
        };
        let own = own.unwrap_or_else(|| Rc::new(style.child(&self.initial)));
        if let Image::Address(address) = &style.text.list_image
            && (self.pictures)(address).is_some()
        {
            let picture = self.picture(address, &own);
            children.push(picture);
            return None;
        }
        if text.is_empty() {
            return None;
        }
        if style.text.list_place == ListPlace::Inside {
            let text = self.text(&own, None, &format!("{text}\u{A0}"));
            children.push(text);
            return None;
        }
        Some((Rc::from(text), own))
    }

    fn picture(&mut self, address: &Rc<str>, style: &Rc<Style>) -> BoxId {
        let size = (self.pictures)(address);
        let kind = Kind::Replaced(Replaced::Picture(Rc::clone(address)));
        let mut inline = style.child(&self.initial);
        Rc::make_mut(&mut inline.shape).display = Display::InlineBlock;
        let picture = self.add(Rc::new(inline), None, kind, Vec::new());
        self.boxes[picture].natural = natural_of(size);
        picture
    }

    fn written(&mut self, id: NodeId, parts: &[ContentPart]) -> String {
        let mut text = String::new();
        for part in parts {
            match part {
                ContentPart::Text(part) => text.push_str(part),
                ContentPart::Attribute(name, fallback) => {
                    let element = self.document.element(id);
                    let value = element.and_then(|element| element.attribute(name));
                    text.push_str(value.unwrap_or(fallback));
                }
                ContentPart::Counter(name, None, style) => {
                    text.push_str(&counting::written(style, self.counters.get(name)));
                }
                ContentPart::Counter(name, Some(between), style) => {
                    let all = self.counters.all(name);
                    let all: Vec<String> = all
                        .into_iter()
                        .map(|value| counting::written(style, value))
                        .collect();
                    text.push_str(&all.join(between));
                }
                ContentPart::OpenQuote => {
                    text.push_str(self.quote(id, false));
                    self.quotes += 1;
                }
                ContentPart::CloseQuote => {
                    self.quotes = self.quotes.saturating_sub(1);
                    text.push_str(self.quote(id, true));
                }
                ContentPart::NoQuote(true) => self.quotes += 1,
                ContentPart::NoQuote(false) => self.quotes = self.quotes.saturating_sub(1),
                ContentPart::Image(_) => {}
            }
        }
        text
    }

    fn quote(&self, id: NodeId, is_end: bool) -> &'b str {
        let plain = ["“", "”", "‘", "’"];
        let stated = self
            .styles
            .of(id)
            .and_then(|style| style.text.quotes.as_ref());
        let pick = |count: usize| {
            let pair = self.quotes.min((count / 2).saturating_sub(1));
            pair * 2 + usize::from(is_end)
        };
        match stated {
            Some(quotes) => quotes.get(pick(quotes.len())).map_or("", |quote| &**quote),
            None => plain[pick(plain.len())],
        }
    }

    fn generated(&mut self, id: NodeId, pseudo: Pseudo, parent: &Rc<Style>, out: &mut Vec<BoxId>) {
        let Some(style) = self.styles.pseudo(id, pseudo).cloned() else {
            return;
        };
        let Contents::Parts(parts) = &style.shape.contents else {
            return;
        };
        if style.shape.display == Display::None {
            return;
        }
        let _ = parent;
        let level = self.counters.enter(&style);
        let mut children = Vec::new();
        for part in parts.iter() {
            if let ContentPart::Image(address) = part {
                let picture = self.picture(address, &style);
                children.push(picture);
            } else {
                let text = self.written(id, core::slice::from_ref(part));
                if !text.is_empty() {
                    let text = self.text(&style, None, &text);
                    children.push(text);
                }
            }
        }
        self.counters.leave(level);
        if let Some(own) = self.styles.pseudo(id, Pseudo::FirstLetter).cloned()
            && matches!(
                style.shape.display,
                Display::Block
                    | Display::FlowRoot
                    | Display::ListItem
                    | Display::InlineBlock
                    | Display::Cell
                    | Display::Caption
            )
        {
            self.first_letter(&mut children, &own, DEEPEST);
        }
        let children = self.arranged(&style, children);
        let found = self.add(style, Some(id), Kind::Element, children);
        self.boxes[found].pseudo = Some(pseudo);
        out.push(found);
    }

    fn replaced(
        &self,
        id: NodeId,
        element: &Element,
        style: &Style,
    ) -> Option<(Replaced, Natural)> {
        if element.space == Space::Svg {
            let size = |name| {
                element
                    .attribute(name)?
                    .trim()
                    .trim_end_matches("px")
                    .parse()
                    .ok()
            };
            let view = element.attribute("viewBox").and_then(|view| {
                let mut parts = view
                    .split([' ', ','])
                    .filter(|part| !part.is_empty())
                    .skip(2)
                    .map(str::parse::<f32>);
                Some(parts.next()?.ok()? / parts.next()?.ok()?)
            });
            let (width, height): (Option<f32>, Option<f32>) = (size("width"), size("height"));
            let ratio = view.or_else(|| Some(width? / height?));
            let ratio = ratio.filter(|ratio| ratio.is_finite() && *ratio > 0.0);
            let natural = Natural {
                width,
                height,
                ratio,
            };
            return Some((Replaced::Drawing, natural));
        }
        if let Contents::Parts(parts) = &style.shape.contents
            && let [ContentPart::Image(address)] = &**parts
        {
            let size = (self.pictures)(address);
            return Some((Replaced::Picture(Rc::clone(address)), natural_of(size)));
        }
        let fixed = |kind, width, height| {
            let natural = Natural {
                width: Some(width),
                height: Some(height),
                ratio: None,
            };
            Some((kind, natural))
        };
        match &*element.name {
            "img" => self.image(id, element, style),
            "input" => match input_kind(element).as_str() {
                "checkbox" => fixed(Replaced::Check, 13.0, 13.0),
                "radio" => fixed(Replaced::Radio, 13.0, 13.0),
                "range" => fixed(Replaced::Range, 129.0, 16.0),
                "image" => self.image(id, element, style),
                _ => None,
            },
            "progress" | "meter" => fixed(Replaced::Progress, 160.0, 16.0),
            "video" | "iframe" | "canvas" | "embed" | "object" => {
                if element.is("object") && self.document.node(id).first.is_some() {
                    return None;
                }
                let size = |name| element.attribute(name)?.trim().parse::<f32>().ok();
                let (width, height) = (size("width"), size("height"));
                let (width, height) = (width.unwrap_or(300.0), height.unwrap_or(150.0));
                let mut natural = natural_of(Some((width, height)));
                if element.is("iframe") {
                    natural.ratio = None;
                }
                Some((Replaced::Blank, natural))
            }
            _ => None,
        }
    }

    fn image(&self, id: NodeId, element: &Element, style: &Style) -> Option<(Replaced, Natural)> {
        let address = self
            .situation
            .sources
            .get(&id)
            .map(|source| &**source)
            .or_else(|| element.attribute("src"))
            .unwrap_or_default();
        let size = (self.pictures)(address);
        if size.is_some() {
            return Some((Replaced::Picture(Rc::from(address)), natural_of(size)));
        }
        let is_sized = !matches!(style.shape.width, Extent::Auto)
            || !matches!(style.shape.height, Extent::Auto);
        let has_words = element.attribute("alt").is_some_and(|alt| !alt.is_empty());
        (is_sized || !has_words).then(|| {
            let natural = Natural {
                width: Some(0.0),
                height: Some(0.0),
                ratio: style.shape.ratio.value,
            };
            (Replaced::Picture(Rc::from(address)), natural)
        })
    }

    fn field(
        &mut self,
        id: NodeId,
        element: &Element,
        style: &Rc<Style>,
        children: &mut Vec<BoxId>,
    ) -> Option<Rc<Style>> {
        let is_area = element.is("textarea");
        if element.is("img") {
            let words = element.attribute("alt").unwrap_or_default();
            let text = self.text(style, Some(id), words);
            children.push(text);
            return Some(Rc::clone(style));
        }
        if element.is("button") {
            return None;
        }
        let text = if element.is("select") {
            self.chosen(id)
        } else if element.is("input") || is_area {
            self.typed(id, element)
        } else {
            return None;
        };
        let mut words = style.child(&self.initial);
        let is_empty = text.is_empty();
        let text = if is_empty {
            let placeholder = element.attribute("placeholder").unwrap_or_default();
            if !placeholder.is_empty()
                && let Some(pale) = self.styles.pseudo(id, Pseudo::Placeholder)
            {
                words = Style::clone(pale);
            }
            String::from(placeholder)
        } else {
            text
        };
        let text = if text.is_empty() {
            String::from(EMPTY)
        } else {
            text
        };
        if !is_area {
            let inner = Rc::make_mut(&mut words.text);
            inner.wrap_mode = WrapMode::None;
            inner.space_collapse = SpaceCollapse::Preserve;
        }
        let words = Rc::new(words);
        let text = self.text(&words, Some(id), &text);
        let inner = self.nameless(&words, Display::Block, Vec::from([text]));
        let mut line = Style::clone(&self.boxes[inner].style);
        let shape = Rc::make_mut(&mut line.shape);
        shape.flex_grow = 1.0;
        shape.min_width = Extent::Length(Length::ZERO);
        self.boxes[inner].style = Rc::new(line);
        children.push(inner);
        let mut outer = Style::clone(style);
        if !is_area {
            let shape = Rc::make_mut(&mut outer.shape);
            shape.display = if shape.display.is_inline_level() {
                Display::InlineFlex
            } else {
                Display::Flex
            };
            shape.align_items = Align::Center;
            shape.flex_direction = FlexDirection::Row;
        }
        Some(Rc::new(outer))
    }

    fn chosen(&self, id: NodeId) -> String {
        let options = || {
            self.document.descendants(id).filter(|option| {
                self.document
                    .element(*option)
                    .is_some_and(|option| option.is("option"))
            })
        };
        let matcher = Matcher {
            document: self.document,
            situation: self.situation,
        };
        if let Some(value) = self.situation.values.get(&id) {
            return value.clone();
        }
        let chosen = options().find(|option| {
            self.document
                .element(*option)
                .is_some_and(|element| matcher.is_checked(*option, element))
        });
        let text = chosen.or_else(|| options().next());
        let text = text.map_or_else(String::new, |option| self.document.text(option));
        let words: Vec<&str> = text.split_ascii_whitespace().collect();
        words.join(" ")
    }

    fn typed(&self, id: NodeId, element: &Element) -> String {
        let kind = input_kind(element);
        let value = self.situation.values.get(&id).cloned().unwrap_or_else(|| {
            if element.is("textarea") {
                return self.document.text(id);
            }
            let plain = match kind.as_str() {
                "submit" => "Submit",
                "reset" => "Reset",
                "file" => "Choose file",
                _ => "",
            };
            String::from(element.attribute("value").unwrap_or(plain))
        });
        if kind == "password" {
            return value.chars().map(|_| '•').collect();
        }
        value
    }

    fn arranged(&mut self, style: &Rc<Style>, children: Vec<BoxId>) -> Vec<BoxId> {
        match style.shape.display {
            Display::Inline | Display::Contents => self.without_strays(style, children),
            Display::Flex
            | Display::InlineFlex
            | Display::OldFlex
            | Display::InlineOldFlex
            | Display::Grid
            | Display::InlineGrid => {
                let children = self.without_strays(style, children);
                self.grouped(style, children, |found| {
                    found.is_out()
                        || !matches!(found.kind, Kind::Text(_) | Kind::Break) && !found.is_inline()
                })
            }
            Display::Table | Display::InlineTable => self.table(style, children),
            Display::RowGroup | Display::HeaderGroup | Display::FooterGroup => {
                self.filled(style, children, Display::Row)
            }
            Display::Row => self.filled(style, children, Display::Cell),
            Display::ColumnGroup => children
                .into_iter()
                .filter(|child| self.boxes[*child].style.shape.display == Display::Column)
                .collect(),
            _ => {
                let children = self.without_strays(style, children);
                let has_block = children.iter().any(|child| {
                    let found = &self.boxes[*child];
                    !found.is_inline() && !found.is_out() && !found.is_floating()
                });
                if !has_block {
                    return children;
                }
                self.grouped(style, children, |found| !found.is_inline())
            }
        }
    }

    fn grouped(
        &mut self,
        style: &Rc<Style>,
        children: Vec<BoxId>,
        stands_alone: fn(&LayoutBox) -> bool,
    ) -> Vec<BoxId> {
        let mut out = Vec::new();
        let mut run: Vec<BoxId> = Vec::new();
        for child in children {
            let found = &self.boxes[child];
            let is_loose = found.is_out() || found.is_floating();
            if stands_alone(found) && !(is_loose && self.has_words(&run)) {
                self.close_run(style, &mut run, &mut out);
                out.push(child);
            } else {
                run.push(child);
            }
        }
        self.close_run(style, &mut run, &mut out);
        out
    }

    fn has_words(&self, run: &[BoxId]) -> bool {
        run.iter().any(|id| !self.is_empty_text(*id))
    }

    fn is_empty_text(&self, id: BoxId) -> bool {
        let found = &self.boxes[id];
        matches!(&found.kind, Kind::Text(text) if is_blank(text, found.style.text.space_collapse))
    }

    fn close_run(&mut self, style: &Rc<Style>, run: &mut Vec<BoxId>, out: &mut Vec<BoxId>) {
        let run = core::mem::take(run);
        if self.has_words(&run) {
            let wrapper = self.nameless(style, Display::Block, run);
            out.push(wrapper);
        } else {
            out.extend(run.into_iter().filter(|id| !self.is_empty_text(*id)));
        }
    }

    fn without_strays(&mut self, style: &Rc<Style>, children: Vec<BoxId>) -> Vec<BoxId> {
        let is_part = |found: &LayoutBox| {
            found.is_element() && !found.is_out() && is_table_part(found.style.shape.display)
        };
        if !children.iter().any(|child| is_part(&self.boxes[*child])) {
            return children;
        }
        let mut out = Vec::new();
        let mut run: Vec<BoxId> = Vec::new();
        for child in children {
            if is_part(&self.boxes[child]) || !run.is_empty() && self.is_empty_text(child) {
                run.push(child);
            } else {
                self.close_table(style, &mut run, &mut out);
                out.push(child);
            }
        }
        self.close_table(style, &mut run, &mut out);
        out
    }

    fn close_table(&mut self, style: &Rc<Style>, run: &mut Vec<BoxId>, out: &mut Vec<BoxId>) {
        if run.is_empty() {
            return;
        }
        let parts = core::mem::take(run);
        let display = if style.shape.display == Display::Inline {
            Display::InlineTable
        } else {
            Display::Table
        };
        let children = self.table(style, parts);
        let table = self.nameless(style, display, children);
        out.push(table);
    }

    fn table(&mut self, style: &Rc<Style>, children: Vec<BoxId>) -> Vec<BoxId> {
        let mut out = Vec::new();
        let mut rows: Vec<BoxId> = Vec::new();
        let mut loose: Vec<BoxId> = Vec::new();
        for child in children {
            let found = &self.boxes[child];
            let display = found.style.shape.display;
            let is_element = found.is_element();
            if self.is_empty_text(child) {
                if !loose.is_empty() {
                    loose.push(child);
                }
                continue;
            }
            if is_element && display == Display::Row {
                self.close_row(style, &mut loose, &mut rows);
                rows.push(child);
                continue;
            }
            let is_part = is_element
                && matches!(
                    display,
                    Display::RowGroup
                        | Display::HeaderGroup
                        | Display::FooterGroup
                        | Display::Caption
                        | Display::Column
                        | Display::ColumnGroup
                );
            if !is_part {
                loose.push(child);
                continue;
            }
            self.close_row(style, &mut loose, &mut rows);
            if !rows.is_empty() {
                let rows = core::mem::take(&mut rows);
                let group = self.nameless(style, Display::RowGroup, rows);
                out.push(group);
            }
            out.push(child);
        }
        self.close_row(style, &mut loose, &mut rows);
        if !rows.is_empty() {
            let group = self.nameless(style, Display::RowGroup, rows);
            out.push(group);
        }
        out
    }

    fn close_row(&mut self, style: &Rc<Style>, loose: &mut Vec<BoxId>, rows: &mut Vec<BoxId>) {
        let loose = core::mem::take(loose);
        if !self.has_words(&loose) {
            return;
        }
        let cells = self.filled(style, loose, Display::Cell);
        let row = self.nameless(style, Display::Row, cells);
        rows.push(row);
    }

    fn filled(&mut self, style: &Rc<Style>, children: Vec<BoxId>, wanted: Display) -> Vec<BoxId> {
        let mut out = Vec::new();
        let mut run: Vec<BoxId> = Vec::new();
        for child in children {
            let found = &self.boxes[child];
            if found.is_element() && found.style.shape.display == wanted {
                self.close_filled(style, &mut run, &mut out, wanted);
                out.push(child);
            } else if !run.is_empty() || !self.is_empty_text(child) {
                run.push(child);
            }
        }
        self.close_filled(style, &mut run, &mut out, wanted);
        out
    }

    fn close_filled(
        &mut self,
        style: &Rc<Style>,
        run: &mut Vec<BoxId>,
        out: &mut Vec<BoxId>,
        wanted: Display,
    ) {
        let run = core::mem::take(run);
        if run.is_empty() {
            return;
        }
        let mut wrapper = style.child(&self.initial);
        Rc::make_mut(&mut wrapper.shape).display = wanted;
        let wrapper = Rc::new(wrapper);
        let children = self.arranged(&wrapper, run);
        let found = self.add(wrapper, None, Kind::Element, children);
        out.push(found);
    }
}

fn split_letter(text: &str) -> Option<(&str, &str, &str)> {
    let start = text.len() - text.trim_start().len();
    let (before, rest) = text.split_at_checked(start)?;
    let is_mark = |letter: char| !letter.is_alphanumeric() && !letter.is_whitespace();
    let mut end = 0;
    let mut has_letter = false;
    for letter in rest.chars() {
        if is_mark(letter) || !has_letter && !letter.is_whitespace() {
            has_letter |= !is_mark(letter);
            end += letter.len_utf8();
        } else {
            break;
        }
    }
    let (letter, after) = rest.split_at_checked(end)?;
    (!letter.is_empty()).then_some((before, letter, after))
}

fn natural_of(size: Option<(f32, f32)>) -> Natural {
    size.map_or_else(Natural::default, |(width, height)| Natural {
        width: Some(width),
        height: Some(height),
        ratio: (width > 0.0 && height > 0.0).then_some(width / height),
    })
}

const fn is_table_part(display: Display) -> bool {
    matches!(
        display,
        Display::RowGroup
            | Display::HeaderGroup
            | Display::FooterGroup
            | Display::Row
            | Display::Cell
            | Display::Column
            | Display::ColumnGroup
            | Display::Caption
    )
}
