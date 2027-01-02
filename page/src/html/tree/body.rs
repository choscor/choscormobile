use super::table::is_hidden;
use super::{Flow, Format, Letters, Mode, Parser, Piece, Reading};
use crate::dom::{NodeId, Quirks, Space};
use crate::html::tokens::Tag;
use alloc::vec::Vec;

const ROUNDS: usize = 8;

fn is_special(space: Space, name: &str) -> bool {
    match space {
        Space::MathMl => matches!(name, "mi" | "mo" | "mn" | "ms" | "mtext" | "annotation-xml"),
        Space::Svg => matches!(name, "foreignObject" | "desc" | "title"),
        Space::Html => {
            is_block(name)
                || is_heading(name)
                || is_empty_kind(name)
                || matches!(
                    name,
                    "applet"
                        | "base"
                        | "basefont"
                        | "bgsound"
                        | "body"
                        | "button"
                        | "caption"
                        | "col"
                        | "colgroup"
                        | "dd"
                        | "dt"
                        | "frame"
                        | "frameset"
                        | "head"
                        | "hr"
                        | "html"
                        | "iframe"
                        | "li"
                        | "link"
                        | "marquee"
                        | "meta"
                        | "noembed"
                        | "noframes"
                        | "noscript"
                        | "object"
                        | "param"
                        | "plaintext"
                        | "script"
                        | "select"
                        | "source"
                        | "style"
                        | "table"
                        | "tbody"
                        | "td"
                        | "template"
                        | "textarea"
                        | "tfoot"
                        | "th"
                        | "thead"
                        | "title"
                        | "tr"
                        | "track"
                        | "xmp"
                        | "form"
                        | "pre"
                        | "listing"
                )
        }
    }
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "center"
            | "details"
            | "dialog"
            | "dir"
            | "div"
            | "dl"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "header"
            | "hgroup"
            | "main"
            | "menu"
            | "nav"
            | "ol"
            | "p"
            | "search"
            | "section"
            | "summary"
            | "ul"
    )
}

fn is_heading(name: &str) -> bool {
    matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

fn is_empty_kind(name: &str) -> bool {
    matches!(
        name,
        "area" | "br" | "embed" | "img" | "keygen" | "wbr" | "input"
    )
}

fn is_format(name: &str) -> bool {
    matches!(
        name,
        "a" | "b"
            | "big"
            | "code"
            | "em"
            | "font"
            | "i"
            | "nobr"
            | "s"
            | "small"
            | "strike"
            | "strong"
            | "tt"
            | "u"
    )
}

impl Parser {
    pub(super) fn in_body(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Text(_, Letters::Null) | Piece::Doctype(_) => Flow::Done,
            Piece::Text(text, letters) => {
                self.reopen_formats();
                self.insert_text(text);
                if letters == Letters::Words {
                    self.refuse_frames();
                }
                Flow::Done
            }
            Piece::Comment(_) | Piece::Instruction(..) => self.insert_remark(piece, None),
            Piece::Start(tag) => self.start_in_body(tag, piece),
            Piece::End(tag) => self.end_in_body(tag, piece),
            Piece::Finished => {
                if self.template_modes.is_empty() {
                    self.stop()
                } else {
                    self.in_template(piece)
                }
            }
        }
    }

    fn start_in_body(&mut self, tag: &Tag, piece: Piece<'_>) -> Flow {
        let name = tag.name.as_str();
        if is_block(name) {
            self.close_paragraph();
            self.insert(tag);
            return Flow::Done;
        }
        if is_heading(name) {
            self.close_paragraph();
            if is_heading(self.current_name()) {
                self.open.pop();
            }
            self.insert(tag);
            return Flow::Done;
        }
        if is_format(name) {
            self.start_format(tag);
            return Flow::Done;
        }
        if name == "template" {
            self.refuse_frames();
        }
        match name {
            "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script" | "style"
            | "template" | "title" => return self.in_head(piece),
            "html" => {
                if !self.is_in_template()
                    && let Some(&root) = self.open.first()
                {
                    self.add_missing_attributes(root, tag);
                }
            }
            "body" => {
                if let Some(&body) = self.open.get(1)
                    && self.is(body, "body")
                    && !self.is_in_template()
                {
                    self.refuse_frames();
                    self.add_missing_attributes(body, tag);
                }
            }
            "frameset" => self.start_frameset(tag),
            "caption" | "col" | "colgroup" | "frame" | "head" | "tbody" | "td" | "tfoot" | "th"
            | "thead" | "tr" => {}
            "svg" | "math" => {
                self.reopen_formats();
                let space = if name == "svg" {
                    Space::Svg
                } else {
                    Space::MathMl
                };
                self.insert_in(tag, space);
                if tag.closes_itself {
                    self.open.pop();
                }
            }
            "li" => self.start_item(tag, &["li"]),
            "dd" | "dt" => self.start_item(tag, &["dd", "dt"]),
            "input" | "select" | "option" | "optgroup" | "textarea" | "button" | "form" => {
                self.start_control(tag);
            }
            _ => return self.start_plain(tag),
        }
        Flow::Done
    }

    fn start_plain(&mut self, tag: &Tag) -> Flow {
        match tag.name.as_str() {
            "pre" | "listing" => {
                self.close_paragraph();
                self.insert(tag);
                self.skips_line = true;
                self.refuse_frames();
            }
            "plaintext" => {
                self.close_paragraph();
                self.insert(tag);
                self.tokens.mode = Reading::Plain;
            }
            "applet" | "marquee" | "object" => {
                self.reopen_formats();
                self.insert(tag);
                self.formats.push(None);
                self.refuse_frames();
            }
            "table" => {
                if self.document.quirks != Quirks::Full {
                    self.close_paragraph();
                }
                self.insert(tag);
                self.refuse_frames();
                self.mode = Mode::InTable;
            }
            "area" | "br" | "embed" | "img" | "keygen" | "wbr" => {
                self.reopen_formats();
                self.insert_empty(tag);
                self.refuse_frames();
            }
            "param" | "source" | "track" => self.insert_empty(tag),
            "hr" => {
                self.close_paragraph();
                if self.in_select() {
                    self.close_implied("");
                }
                self.insert_empty(tag);
                self.refuse_frames();
            }
            "image" => {
                return self.start_in_body_named(tag, "img");
            }
            "xmp" => {
                self.close_paragraph();
                self.reopen_formats();
                self.refuse_frames();
                return self.read_raw(tag, Reading::Raw);
            }
            "iframe" => {
                self.refuse_frames();
                return self.read_raw(tag, Reading::Raw);
            }
            "noembed" => return self.read_raw(tag, Reading::Raw),
            "noscript" if self.has_scripts => return self.read_raw(tag, Reading::Raw),
            "rb" | "rtc" => {
                if self.in_scope(&["ruby"]) {
                    self.close_implied("");
                }
                self.insert(tag);
            }
            "rp" | "rt" => {
                if self.in_scope(&["ruby"]) {
                    self.close_implied("rtc");
                }
                self.insert(tag);
            }
            _ => {
                self.reopen_formats();
                self.insert(tag);
            }
        }
        Flow::Done
    }

    fn start_in_body_named(&mut self, tag: &Tag, name: &str) -> Flow {
        let renamed = Tag {
            name: name.into(),
            ..tag.clone()
        };
        self.start_in_body(&renamed, Piece::Start(&renamed))
    }

    fn start_frameset(&mut self, tag: &Tag) {
        let Some(&body) = self.open.get(1) else {
            return;
        };
        if !self.is(body, "body") || !self.allows_frames {
            return;
        }
        self.document.detach(body);
        self.open.truncate(1);
        self.insert(tag);
        self.mode = Mode::InFrameset;
    }

    fn start_item(&mut self, tag: &Tag, names: &[&str]) {
        self.refuse_frames();
        for at in (0..self.open.len()).rev() {
            let node = self.open[at];
            let Some(element) = self.document.element(node) else {
                break;
            };
            if element.space == Space::Html && names.contains(&&*element.name) {
                let name = element.name.clone();
                self.close_implied(&name);
                self.pop_until(&[&name]);
                break;
            }
            let passes = element.is("address") || element.is("div") || element.is("p");
            if is_special(element.space, &element.name) && !passes {
                break;
            }
        }
        self.close_paragraph();
        self.insert(tag);
    }

    fn in_select(&self) -> bool {
        self.in_scope(&["select"])
    }

    fn start_control(&mut self, tag: &Tag) {
        let is_select = |parser: &Self| {
            parser
                .context
                .is_some_and(|context| parser.is(context, "select"))
        };
        match tag.name.as_str() {
            "form" => {
                let in_template = self.is_in_template();
                if self.form.is_some() && !in_template {
                    return;
                }
                self.close_paragraph();
                let form = self.insert(tag);
                if !in_template {
                    self.form = Some(form);
                }
            }
            "button" => {
                if self.in_scope(&["button"]) {
                    self.close_implied("");
                    self.pop_until(&["button"]);
                }
                self.reopen_formats();
                self.insert(tag);
                self.refuse_frames();
            }
            "textarea" => {
                self.skips_line = true;
                self.refuse_frames();
                self.read_raw(tag, Reading::Title);
            }
            "input" => {
                if is_select(self) {
                    return;
                }
                if self.in_select() {
                    self.pop_until(&["select"]);
                }
                self.reopen_formats();
                self.insert_empty(tag);
                if !is_hidden(tag) {
                    self.refuse_frames();
                }
            }
            "select" => {
                if is_select(self) {
                    return;
                }
                if self.in_select() {
                    self.pop_until(&["select"]);
                    return;
                }
                self.reopen_formats();
                self.insert(tag);
                self.refuse_frames();
            }
            _ => {
                if self.in_select() {
                    let kept = if tag.name == "option" { "optgroup" } else { "" };
                    self.close_implied(kept);
                } else if self.current_is(&["option"]) {
                    self.open.pop();
                }
                self.reopen_formats();
                self.insert(tag);
            }
        }
    }

    fn start_format(&mut self, tag: &Tag) {
        if tag.name == "a"
            && let Some(at) = self.format_named("a")
        {
            let node = self.formats[at].as_ref().map(|format| format.node);
            self.adopt(tag);
            self.formats.retain(|format| {
                format.as_ref().map(|format| format.node) != node || node.is_none()
            });
            self.open.retain(|open| Some(*open) != node);
        }
        self.reopen_formats();
        if tag.name == "nobr" && self.in_scope(&["nobr"]) {
            self.adopt(tag);
            self.reopen_formats();
        }
        let node = self.insert(tag);
        self.add_format(node, tag);
    }

    fn end_in_body(&mut self, tag: &Tag, piece: Piece<'_>) -> Flow {
        let name = tag.name.as_str();
        if is_format(name) {
            self.adopt(tag);
            return Flow::Done;
        }
        if name != "p" && is_block(name) || matches!(name, "button" | "listing" | "pre" | "select")
        {
            if self.in_scope_of(|node| self.is(node, name), &[]) {
                self.close_implied("");
                self.pop_until(&[name]);
            }
            return Flow::Done;
        }
        if is_heading(name) {
            let headings = ["h1", "h2", "h3", "h4", "h5", "h6"];
            if self.in_scope(&headings) {
                self.close_implied("");
                self.pop_until(&headings);
            }
            return Flow::Done;
        }
        match name {
            "template" => return self.in_head(piece),
            "body" | "html" => {
                if self.in_scope(&["body"]) {
                    self.mode = Mode::AfterBody;
                    if name == "html" {
                        return Flow::Again;
                    }
                }
            }
            "form" => self.end_form(),
            "p" => {
                if !self.in_button_scope("p") {
                    self.insert_named("p");
                }
                self.close_paragraph();
            }
            "li" => {
                if self.in_list_scope("li") {
                    self.close_implied("li");
                    self.pop_until(&["li"]);
                }
            }
            "dd" | "dt" => {
                if self.in_scope(&[name]) {
                    self.close_implied(name);
                    self.pop_until(&[name]);
                }
            }
            "applet" | "marquee" | "object" => {
                if self.in_scope_of(|node| self.is(node, name), &[]) {
                    self.close_implied("");
                    self.pop_until(&[name]);
                    self.clear_formats();
                }
            }
            "br" => {
                self.reopen_formats();
                self.insert_named("br");
                self.open.pop();
                self.refuse_frames();
            }
            _ => self.end_any(name),
        }
        Flow::Done
    }

    fn end_form(&mut self) {
        if self.is_in_template() {
            if self.in_scope(&["form"]) {
                self.close_implied("");
                self.pop_until(&["form"]);
            }
            return;
        }
        let Some(form) = self.form.take() else {
            return;
        };
        if self.in_scope_of(|node| node == form, &[]) {
            self.close_implied("");
            self.open.retain(|node| *node != form);
        }
    }

    fn end_any(&mut self, name: &str) {
        for at in (0..self.open.len()).rev() {
            let node = self.open[at];
            if self.is(node, name) {
                self.close_implied(name);
                self.open.truncate(at);
                return;
            }
            let is_end = self
                .document
                .element(node)
                .is_none_or(|element| is_special(element.space, &element.name));
            if is_end {
                return;
            }
        }
    }

    fn adopt(&mut self, tag: &Tag) {
        let name = tag.name.as_str();
        if let Some(current) = self.current()
            && self.is(current, name)
            && !self
                .formats
                .iter()
                .flatten()
                .any(|format| format.node == current)
        {
            self.open.pop();
            return;
        }
        for _ in 0..ROUNDS {
            let Some(at) = self.format_named(name) else {
                self.end_any(name);
                return;
            };
            let Some(format) = self.formats[at].clone() else {
                return;
            };
            let Some(depth) = self.open.iter().position(|node| *node == format.node) else {
                self.formats.remove(at);
                return;
            };
            if !self.in_scope_of(|node| node == format.node, &[]) {
                return;
            }
            let furthest = (depth + 1..self.open.len()).find(|above| {
                self.document
                    .element(self.open[*above])
                    .is_some_and(|element| is_special(element.space, &element.name))
            });
            let Some(furthest) = furthest else {
                self.open.truncate(depth);
                self.formats.remove(at);
                return;
            };
            self.rearrange(&format, depth, furthest);
        }
    }

    fn rearrange(&mut self, format: &Format, depth: usize, furthest: usize) {
        let block = self.open[furthest];
        let above = self.open[depth.saturating_sub(1)];
        let mut last = block;
        let mut mark = None;
        let mut at = furthest;
        let mut count = 0;
        while at > depth + 1 {
            at -= 1;
            count += 1;
            let node = self.open[at];
            let listed = self.place_in_formats(node);
            let Some(listed) = listed.filter(|_| count <= 3) else {
                if let Some(listed) = listed {
                    self.formats.remove(listed);
                }
                self.open.remove(at);
                continue;
            };
            let Some(known) = self.formats[listed].clone() else {
                continue;
            };
            let copy = self.element_for(&known.tag, Space::Html);
            self.formats[listed] = Some(Format {
                node: copy,
                ..known
            });
            self.open[at] = copy;
            if last == block {
                mark = Some(copy);
            }
            self.document.append(copy, last);
            last = copy;
        }
        self.document.detach(last);
        let (parent, before) = self.place(Some(above));
        self.document.insert(parent, last, before);

        let copy = self.element_for(&format.tag, Space::Html);
        let inside: Vec<NodeId> = self.document.children(block).collect();
        for child in inside {
            self.document.append(copy, child);
        }
        self.document.append(block, copy);

        let old = self.place_in_formats(format.node);
        if let Some(old) = old {
            self.formats.remove(old);
        }
        let new = Format {
            node: copy,
            tag: format.tag.clone(),
        };
        let listed = mark.and_then(|mark| self.place_in_formats(mark));
        let place = listed.map_or(old, |listed| Some(listed + 1));
        let place = place.map_or(self.formats.len(), |place| place.min(self.formats.len()));
        self.formats.insert(place, Some(new));
        self.open.retain(|node| *node != format.node);
        let below = self.open.iter().position(|node| *node == block);
        self.open
            .insert(below.map_or(self.open.len(), |below| below + 1), copy);
    }

    fn place_in_formats(&self, node: NodeId) -> Option<usize> {
        self.formats
            .iter()
            .position(|format| format.as_ref().is_some_and(|format| format.node == node))
    }
}
