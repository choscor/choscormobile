use alloc::string::String;
use alloc::vec::Vec;
use core::mem::take;

use super::foreign::{attribute_space, leaves_foreign, math_attribute, svg_attribute, svg_tag};
use super::tokens::{Doctype, Mode as Reading, Tag, Token, Tokens, is_space};
use crate::dom::{Attribute, AttributeSpace, Content, Document, Element, NodeId, Space};
use crate::shadow::Shadow;

mod body;
mod other;
mod table;

const DEEPEST: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    InHeadNoscript,
    AfterHead,
    InBody,
    Text,
    InTable,
    InTableText,
    InCaption,
    InColumnGroup,
    InTableBody,
    InRow,
    InCell,
    InTemplate,
    AfterBody,
    InFrameset,
    AfterFrameset,
    AfterAfterBody,
    AfterAfterFrameset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    NeedsMore,
    Script(NodeId),
    Finished,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Flow {
    Done,
    Again,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Letters {
    Spaces,
    Null,
    Words,
}

#[derive(Clone, Copy)]
enum Piece<'a> {
    Doctype(&'a Doctype),
    Start(&'a Tag),
    End(&'a Tag),
    Text(&'a str, Letters),
    Comment(&'a str),
    Instruction(&'a str, &'a str),
    Finished,
}

#[derive(Clone)]
struct Format {
    node: NodeId,
    tag: Tag,
}

#[expect(clippy::struct_excessive_bools)]
pub struct Parser {
    pub document: Document,
    tokens: Tokens,
    mode: Mode,
    return_to: Mode,
    open: Vec<NodeId>,
    formats: Vec<Option<Format>>,
    template_modes: Vec<Mode>,
    table_text: String,
    head: Option<NodeId>,
    form: Option<NodeId>,
    context: Option<NodeId>,
    allows_frames: bool,
    fosters: bool,
    skips_line: bool,
    has_scripts: bool,
    allows_shadows: bool,
    script: Option<NodeId>,
    is_finished: bool,
}

#[must_use]
pub fn parse(text: &str, has_scripts: bool) -> Document {
    let mut parser = Parser::new(has_scripts);
    parser.feed(text);
    parser.complete();
    while parser.advance() != Progress::Finished {}
    parser.document
}

pub fn parse_fragment(
    document: Document,
    context: NodeId,
    text: &str,
    (has_scripts, allows_shadows): (bool, bool),
) -> (Document, NodeId) {
    let mut parser = Parser::new(has_scripts);
    parser.allows_shadows = allows_shadows;
    parser.document = document;
    parser.mode = Mode::InBody;
    let fragment = parser.document.create(Content::Fragment);
    let root = parser.make("html", Space::Html, Vec::new());
    parser.document.append(fragment, root);
    parser.open.push(root);
    parser.context = Some(context);
    if let Some(element) = parser.document.element(context)
        && element.space == Space::Html
    {
        parser.tokens.mode = match &*element.name {
            "title" | "textarea" => Reading::Title,
            "style" | "xmp" | "iframe" | "noembed" | "noframes" => Reading::Raw,
            "script" => Reading::Script,
            "noscript" if has_scripts => Reading::Raw,
            "plaintext" => Reading::Plain,
            _ => Reading::Data,
        };
        if &*element.name == "template" {
            parser.template_modes.push(Mode::InTemplate);
        }
    }
    parser.form = core::iter::successors(Some(context), |at| parser.document.parent(*at))
        .find(|at| parser.is(*at, "form"));
    parser.reset_mode();
    parser.feed(text);
    parser.complete();
    while parser.advance() != Progress::Finished {}
    let children: Vec<NodeId> = parser.document.children(root).collect();
    parser.document.detach(root);
    for child in children {
        parser.document.append(fragment, child);
    }
    (parser.document, fragment)
}

impl Parser {
    #[must_use]
    pub fn new(has_scripts: bool) -> Self {
        Self {
            document: Document::new(),
            tokens: Tokens::new(),
            mode: Mode::Initial,
            return_to: Mode::Initial,
            open: Vec::new(),
            formats: Vec::new(),
            template_modes: Vec::new(),
            table_text: String::new(),
            head: None,
            form: None,
            context: None,
            allows_frames: true,
            fosters: false,
            skips_line: false,
            has_scripts,
            allows_shadows: true,
            script: None,
            is_finished: false,
        }
    }

    pub fn feed(&mut self, text: &str) {
        self.tokens.feed(text);
    }

    pub fn complete(&mut self) {
        self.tokens.complete();
    }

    pub fn write(&mut self, text: &str) {
        self.tokens.write(text);
    }

    pub const fn finish_writing(&mut self) {
        self.tokens.finish_writing();
    }

    #[must_use]
    pub const fn is_writing(&self) -> bool {
        self.tokens.is_writing()
    }

    pub fn advance(&mut self) -> Progress {
        while !self.is_finished {
            self.tokens.allows_cdata = self
                .adjusted_current()
                .and_then(|node| self.document.element(node))
                .is_some_and(|element| element.space != Space::Html);
            let Some(token) = self.tokens.advance() else {
                return Progress::NeedsMore;
            };
            self.receive(&token);
            if let Some(script) = self.script.take() {
                return Progress::Script(script);
            }
        }
        Progress::Finished
    }

    fn receive(&mut self, token: &Token) {
        let skips_line = take(&mut self.skips_line);
        match token {
            Token::Text(text) => {
                let mut rest = text.as_str();
                if skips_line {
                    rest = rest.strip_prefix('\n').unwrap_or(rest);
                }
                while !rest.is_empty() {
                    let (length, letters) = self.run_of(rest);
                    let (piece, after) = rest.split_at(length);
                    self.process(Piece::Text(piece, letters));
                    rest = after;
                }
            }
            Token::Doctype(doctype) => self.process(Piece::Doctype(doctype)),
            Token::Start(tag) => self.process(Piece::Start(tag)),
            Token::End(tag) => self.process(Piece::End(tag)),
            Token::Comment(text) => self.process(Piece::Comment(text)),
            Token::Instruction { target, data } => self.process(Piece::Instruction(target, data)),
            Token::Finished => self.process(Piece::Finished),
        }
    }

    fn run_of(&self, text: &str) -> (usize, Letters) {
        if text.starts_with('\0') {
            return (1, Letters::Null);
        }
        let to_null = text.find('\0').unwrap_or(text.len());
        let words = text.find(|letter| !is_space(letter)).unwrap_or(text.len());
        if words >= to_null {
            return (to_null, Letters::Spaces);
        }
        if matches!(
            self.mode,
            Mode::InBody | Mode::Text | Mode::InCell | Mode::InCaption | Mode::InTemplate
        ) {
            return (to_null, Letters::Words);
        }
        if words > 0 {
            return (words, Letters::Spaces);
        }
        let end = text
            .find(|letter| is_space(letter) || letter == '\0')
            .unwrap_or(text.len());
        (end, Letters::Words)
    }

    fn process(&mut self, piece: Piece<'_>) {
        while self.step(piece) == Flow::Again {}
    }

    fn step(&mut self, piece: Piece<'_>) -> Flow {
        if self.is_foreign(piece) {
            return self.in_foreign(piece);
        }
        self.step_in(self.mode, piece)
    }

    fn step_in(&mut self, mode: Mode, piece: Piece<'_>) -> Flow {
        match mode {
            Mode::Initial => self.initial(piece),
            Mode::BeforeHtml => self.before_html(piece),
            Mode::BeforeHead => self.before_head(piece),
            Mode::InHead => self.in_head(piece),
            Mode::InHeadNoscript => self.in_head_noscript(piece),
            Mode::AfterHead => self.after_head(piece),
            Mode::InBody => self.in_body(piece),
            Mode::Text => self.in_text(piece),
            Mode::InTable => self.in_table(piece),
            Mode::InTableText => self.in_table_text(piece),
            Mode::InCaption => self.in_caption(piece),
            Mode::InColumnGroup => self.in_column_group(piece),
            Mode::InTableBody => self.in_table_body(piece),
            Mode::InRow => self.in_row(piece),
            Mode::InCell => self.in_cell(piece),
            Mode::InTemplate => self.in_template(piece),
            Mode::AfterBody => self.after_body(piece),
            Mode::InFrameset => self.in_frameset(piece),
            Mode::AfterFrameset => self.after_frameset(piece),
            Mode::AfterAfterBody => self.after_after_body(piece),
            Mode::AfterAfterFrameset => self.after_after_frameset(piece),
        }
    }

    fn current(&self) -> Option<NodeId> {
        self.open.last().copied()
    }

    fn adjusted_current(&self) -> Option<NodeId> {
        match self.context {
            Some(context) if self.open.len() == 1 => Some(context),
            _ => self.current(),
        }
    }

    fn is(&self, node: NodeId, name: &str) -> bool {
        self.document
            .element(node)
            .is_some_and(|element| element.is(name))
    }

    fn html_name(&self, node: NodeId) -> &str {
        self.document
            .element(node)
            .filter(|element| element.space == Space::Html)
            .map_or("", |element| &element.name)
    }

    fn current_name(&self) -> &str {
        self.current().map_or("", |node| self.html_name(node))
    }

    fn current_is(&self, names: &[&str]) -> bool {
        names.contains(&self.current_name())
    }

    fn has_open(&self, name: &str) -> bool {
        self.open.iter().any(|node| self.is(*node, name))
    }

    fn is_in_template(&self) -> bool {
        self.has_open("template")
            || self
                .context
                .is_some_and(|context| self.is(context, "template"))
    }

    fn refuse_frames(&mut self) {
        if self.allows_frames && !self.is_in_template() {
            self.allows_frames = false;
        }
    }

    fn make(&mut self, name: &str, space: Space, attributes: Vec<Attribute>) -> NodeId {
        let name = self.document.name(name);
        let is_template = space == Space::Html && &*name == "template";
        let contents = is_template.then(|| self.document.create(Content::Fragment));
        self.document.create(Content::Element(Element {
            space,
            name,
            attributes,
            contents,
            shadow: None,
        }))
    }

    fn element_for(&mut self, tag: &Tag, space: Space) -> NodeId {
        let attributes = tag.attributes.iter().map(|(name, value)| {
            let (space, name) = match space {
                Space::Html => (AttributeSpace::None, name.as_str()),
                Space::Svg => attribute_space(svg_attribute(name)),
                Space::MathMl => attribute_space(math_attribute(name)),
            };
            Attribute {
                space,
                name: self.document.name(name),
                value: value.as_str().into(),
            }
        });
        let attributes = attributes.collect();
        let name = match space {
            Space::Svg => svg_tag(&tag.name),
            _ => &tag.name,
        };
        self.make(name, space, attributes)
    }

    fn place(&self, target: Option<NodeId>) -> (NodeId, Option<NodeId>) {
        let target = target.or_else(|| self.current()).unwrap_or(Document::ROOT);
        let in_table = ["table", "tbody", "tfoot", "thead", "tr"];
        if self.fosters && in_table.contains(&self.html_name(target)) {
            let last = |name| self.open.iter().rposition(|node| self.is(*node, name));
            let table = last("table");
            let template = last("template");
            return match (template, table) {
                (Some(template), table) if table.is_none_or(|table| template > table) => {
                    (self.inside(self.open[template]), None)
                }
                (_, Some(table)) => {
                    let node = self.open[table];
                    match self.document.parent(node) {
                        Some(parent) => (parent, Some(node)),
                        None => (
                            self.open
                                .get(table.wrapping_sub(1))
                                .map_or(target, |above| self.inside(*above)),
                            None,
                        ),
                    }
                }
                _ => (
                    self.open.first().map_or(target, |root| self.inside(*root)),
                    None,
                ),
            };
        }
        (self.inside(target), None)
    }

    fn inside(&self, node: NodeId) -> NodeId {
        let element = self.document.element(node);
        element.and_then(|element| element.contents).unwrap_or(node)
    }

    fn open_shadow(&mut self, tag: &Tag) -> bool {
        let value = |wanted: &str| {
            let mut attributes = tag.attributes.iter();
            let found = attributes.find(|(name, _)| *name == *wanted);
            found.map(|(_, value)| value.to_ascii_lowercase())
        };
        let is_open = match value("shadowrootmode").as_deref() {
            Some("open") => true,
            Some("closed") => false,
            _ => return false,
        };
        let Some(host) = self.current().filter(|_| self.open.len() > 1) else {
            return false;
        };
        if !self.allows_shadows || !self.document.element(host).is_some_and(Shadow::fits) {
            return false;
        }
        let shadow = Shadow {
            is_manual: value("shadowrootslotassignment").as_deref() == Some("manual"),
            delegates_focus: value("shadowrootdelegatesfocus").is_some(),
            is_clonable: value("shadowrootclonable").is_some(),
            is_serializable: value("shadowrootserializable").is_some(),
            is_declared: true,
            ..Shadow::new(host, is_open)
        };
        let Some(root) = self.document.attach(shadow) else {
            return false;
        };
        let holder = self.element_for(tag, Space::Html);
        if let Some(element) = self.document.element_mut(holder) {
            element.contents = Some(root);
        }
        self.open.push(holder);
        true
    }

    fn insert(&mut self, tag: &Tag) -> NodeId {
        self.insert_in(tag, Space::Html)
    }

    fn insert_in(&mut self, tag: &Tag, space: Space) -> NodeId {
        let node = self.element_for(tag, space);
        if self.open.len() >= DEEPEST {
            self.open.truncate(DEEPEST - 1);
        }
        let (parent, before) = self.place(None);
        self.document.insert(parent, node, before);
        self.open.push(node);
        node
    }

    fn insert_named(&mut self, name: &str) -> NodeId {
        self.insert(&Tag {
            name: name.into(),
            ..Tag::default()
        })
    }

    fn insert_empty(&mut self, tag: &Tag) {
        self.insert(tag);
        self.open.pop();
    }

    fn insert_text(&mut self, text: &str) {
        let (parent, before) = self.place(None);
        if parent == Document::ROOT {
            return;
        }
        let previous = match before {
            Some(before) => self.document.node(before).previous,
            None => self.document.node(parent).last,
        };
        if let Some(previous) = previous
            && let Content::Text(known) = self.document.content_mut(previous)
        {
            known.push_str(text);
            return;
        }
        let node = self.document.create(Content::Text(text.into()));
        self.document.insert(parent, node, before);
    }

    fn insert_remark(&mut self, piece: Piece<'_>, parent: Option<NodeId>) -> Flow {
        let content = match piece {
            Piece::Comment(text) => Content::Comment(text.into()),
            Piece::Instruction(target, data) => Content::Instruction {
                target: target.into(),
                data: data.into(),
            },
            _ => return Flow::Done,
        };
        let node = self.document.create(content);
        let (parent, before) = match parent {
            Some(parent) => (parent, None),
            None => self.place(None),
        };
        self.document.insert(parent, node, before);
        Flow::Done
    }

    fn pop_until(&mut self, names: &[&str]) {
        while let Some(node) = self.open.pop() {
            if names.contains(&self.html_name(node)) {
                return;
            }
        }
    }

    fn pop_to(&mut self, names: &[&str]) {
        while !self.open.is_empty() && !self.current_is(names) {
            self.open.pop();
        }
    }

    fn in_scope_of(&self, wanted: impl Fn(NodeId) -> bool, more: &[&str]) -> bool {
        for &node in self.open.iter().rev() {
            if wanted(node) {
                return true;
            }
            let Some(element) = self.document.element(node) else {
                return false;
            };
            let name = &*element.name;
            let stops = match element.space {
                Space::Html => {
                    matches!(
                        name,
                        "applet"
                            | "caption"
                            | "html"
                            | "table"
                            | "td"
                            | "th"
                            | "marquee"
                            | "object"
                            | "select"
                            | "template"
                    ) || more.contains(&name)
                }
                Space::MathMl => {
                    matches!(name, "mi" | "mo" | "mn" | "ms" | "mtext" | "annotation-xml")
                }
                Space::Svg => matches!(name, "foreignObject" | "desc" | "title"),
            };
            if stops {
                return false;
            }
        }
        false
    }

    fn in_scope(&self, names: &[&str]) -> bool {
        self.in_scope_of(|node| names.contains(&self.html_name(node)), &[])
    }

    fn in_button_scope(&self, name: &str) -> bool {
        self.in_scope_of(|node| self.is(node, name), &["button"])
    }

    fn in_list_scope(&self, name: &str) -> bool {
        self.in_scope_of(|node| self.is(node, name), &["ol", "ul"])
    }

    fn in_table_scope(&self, names: &[&str]) -> bool {
        for &node in self.open.iter().rev() {
            let name = self.html_name(node);
            if names.contains(&name) {
                return true;
            }
            if matches!(name, "html" | "table" | "template") {
                return false;
            }
        }
        false
    }

    fn close_implied(&mut self, except: &str) {
        let implied = [
            "dd", "dt", "li", "optgroup", "option", "p", "rb", "rp", "rt", "rtc",
        ];
        while self.current_name() != except && self.current_is(&implied) {
            self.open.pop();
        }
    }

    fn close_all_implied(&mut self) {
        let implied = [
            "caption", "colgroup", "dd", "dt", "li", "optgroup", "option", "p", "rb", "rp", "rt",
            "rtc", "tbody", "td", "tfoot", "th", "thead", "tr",
        ];
        while self.current_is(&implied) {
            self.open.pop();
        }
    }

    fn close_paragraph(&mut self) {
        if self.in_button_scope("p") {
            self.close_implied("p");
            self.pop_until(&["p"]);
        }
    }

    fn read_raw(&mut self, tag: &Tag, reading: Reading) -> Flow {
        self.insert(tag);
        self.tokens.mode = reading;
        self.return_to = self.mode;
        self.mode = Mode::Text;
        Flow::Done
    }

    fn clear_formats(&mut self) {
        while let Some(Some(_)) = self.formats.pop() {}
    }

    fn add_format(&mut self, node: NodeId, tag: &Tag) {
        let start = self
            .formats
            .iter()
            .rposition(Option::is_none)
            .map_or(0, |marker| marker + 1);
        let is_same = |format: &Option<Format>| {
            format.as_ref().is_some_and(|format| {
                let known = &format.tag;
                known.name == tag.name
                    && known.attributes.len() == tag.attributes.len()
                    && known
                        .attributes
                        .iter()
                        .all(|attribute| tag.attributes.contains(attribute))
            })
        };
        let same: Vec<usize> = (start..self.formats.len())
            .filter(|at| is_same(&self.formats[*at]))
            .collect();
        if let [first, _, _, ..] = same[..] {
            self.formats.remove(first);
        }
        self.formats.push(Some(Format {
            node,
            tag: tag.clone(),
        }));
    }

    fn reopen_formats(&mut self) {
        let is_settled = |parser: &Self, format: &Option<Format>| {
            format
                .as_ref()
                .is_none_or(|format| parser.open.contains(&format.node))
        };
        let Some(last) = self.formats.last() else {
            return;
        };
        if is_settled(self, last) {
            return;
        }
        let start = self
            .formats
            .iter()
            .rposition(|format| is_settled(self, format))
            .map_or(0, |settled| settled + 1);
        for at in start..self.formats.len() {
            let Some(format) = self.formats[at].clone() else {
                continue;
            };
            let node = self.insert(&format.tag);
            self.formats[at] = Some(Format { node, ..format });
        }
    }

    fn format_named(&self, name: &str) -> Option<usize> {
        let marker = self.formats.iter().rposition(Option::is_none);
        let start = marker.map_or(0, |marker| marker + 1);
        (start..self.formats.len()).rev().find(|at| {
            self.formats[*at]
                .as_ref()
                .is_some_and(|format| format.tag.name == name)
        })
    }

    fn reset_mode(&mut self) {
        self.mode = self.suitable_mode();
    }

    fn suitable_mode(&self) -> Mode {
        for (at, &node) in self.open.iter().enumerate().rev() {
            let is_last = at == 0;
            let node = if is_last {
                self.context.unwrap_or(node)
            } else {
                node
            };
            match self.html_name(node) {
                "td" | "th" if !is_last => return Mode::InCell,
                "tr" => return Mode::InRow,
                "tbody" | "thead" | "tfoot" => return Mode::InTableBody,
                "caption" => return Mode::InCaption,
                "colgroup" => return Mode::InColumnGroup,
                "table" => return Mode::InTable,
                "template" => {
                    return self.template_modes.last().copied().unwrap_or(Mode::InBody);
                }
                "head" if !is_last => return Mode::InHead,
                "body" => return Mode::InBody,
                "frameset" => return Mode::InFrameset,
                "html" => {
                    return if self.head.is_none() {
                        Mode::BeforeHead
                    } else {
                        Mode::AfterHead
                    };
                }
                _ => {}
            }
        }
        Mode::InBody
    }

    fn set_quirks(&mut self, doctype: &Doctype) {
        self.document.quirks = other::quirks_of(doctype);
    }

    fn add_missing_attributes(&mut self, node: NodeId, tag: &Tag) {
        for (name, value) in &tag.attributes {
            let name = self.document.name(name);
            let Some(element) = self.document.element_mut(node) else {
                return;
            };
            if element.attribute(&name).is_none() {
                element.attributes.push(Attribute {
                    space: AttributeSpace::None,
                    name,
                    value: value.as_str().into(),
                });
            }
        }
    }
}
