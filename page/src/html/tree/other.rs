use super::{Flow, Letters, Mode, Parser, Piece, Reading, leaves_foreign};
use crate::dom::{Content, Document, NodeId, Quirks, Space};
use crate::html::foreign::svg_tag;
use crate::html::tokens::{Doctype, Tag};

const OLD_PUBLIC: [&str; 55] = [
    "+//silmaril//dtd html pro v0r11 19970101//",
    "-//as//dtd html 3.0 aswedit + extensions//",
    "-//advasoft ltd//dtd html 3.0 aswedit + extensions//",
    "-//ietf//dtd html 2.0 level 1//",
    "-//ietf//dtd html 2.0 level 2//",
    "-//ietf//dtd html 2.0 strict level 1//",
    "-//ietf//dtd html 2.0 strict level 2//",
    "-//ietf//dtd html 2.0 strict//",
    "-//ietf//dtd html 2.0//",
    "-//ietf//dtd html 2.1e//",
    "-//ietf//dtd html 3.0//",
    "-//ietf//dtd html 3.2 final//",
    "-//ietf//dtd html 3.2//",
    "-//ietf//dtd html 3//",
    "-//ietf//dtd html level 0//",
    "-//ietf//dtd html level 1//",
    "-//ietf//dtd html level 2//",
    "-//ietf//dtd html level 3//",
    "-//ietf//dtd html strict level 0//",
    "-//ietf//dtd html strict level 1//",
    "-//ietf//dtd html strict level 2//",
    "-//ietf//dtd html strict level 3//",
    "-//ietf//dtd html strict//",
    "-//ietf//dtd html//",
    "-//metrius//dtd metrius presentational//",
    "-//microsoft//dtd internet explorer 2.0 html strict//",
    "-//microsoft//dtd internet explorer 2.0 html//",
    "-//microsoft//dtd internet explorer 2.0 tables//",
    "-//microsoft//dtd internet explorer 3.0 html strict//",
    "-//microsoft//dtd internet explorer 3.0 html//",
    "-//microsoft//dtd internet explorer 3.0 tables//",
    "-//netscape comm. corp.//dtd html//",
    "-//netscape comm. corp.//dtd strict html//",
    "-//o'reilly and associates//dtd html 2.0//",
    "-//o'reilly and associates//dtd html extended 1.0//",
    "-//o'reilly and associates//dtd html extended relaxed 1.0//",
    "-//sq//dtd html 2.0 hotmetal + extensions//",
    "-//softquad software//dtd hotmetal pro 6.0::19990601::extensions to html 4.0//",
    "-//softquad//dtd hotmetal pro 4.0::19971010::extensions to html 4.0//",
    "-//spyglass//dtd html 2.0 extended//",
    "-//sun microsystems corp.//dtd hotjava html//",
    "-//sun microsystems corp.//dtd hotjava strict html//",
    "-//w3c//dtd html 3 1995-03-24//",
    "-//w3c//dtd html 3.2 draft//",
    "-//w3c//dtd html 3.2 final//",
    "-//w3c//dtd html 3.2//",
    "-//w3c//dtd html 3.2s draft//",
    "-//w3c//dtd html 4.0 frameset//",
    "-//w3c//dtd html 4.0 transitional//",
    "-//w3c//dtd html experimental 19960712//",
    "-//w3c//dtd html experimental 970421//",
    "-//w3c//dtd w3 html//",
    "-//w3o//dtd w3 html 3.0//",
    "-//webtechs//dtd mozilla html 2.0//",
    "-//webtechs//dtd mozilla html//",
];

pub fn quirks_of(doctype: &Doctype) -> Quirks {
    let public = doctype
        .public
        .as_deref()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let system = doctype.system.as_deref();
    let starts = |known: &[&str]| known.iter().any(|known| public.starts_with(known));
    let half_old = [
        "-//w3c//dtd html 4.01 frameset//",
        "-//w3c//dtd html 4.01 transitional//",
    ];
    if doctype.is_broken
        || doctype.name.as_deref() != Some("html")
        || [
            "-//w3o//dtd w3 html strict 3.0//en//",
            "-/w3c/dtd html 4.0 transitional/en",
            "html",
        ]
        .contains(&public.as_str())
        || system.is_some_and(|system| {
            system
                .eq_ignore_ascii_case("http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd")
        })
        || starts(&OLD_PUBLIC)
        || system.is_none() && starts(&half_old)
    {
        return Quirks::Full;
    }
    if starts(&[
        "-//w3c//dtd xhtml 1.0 frameset//",
        "-//w3c//dtd xhtml 1.0 transitional//",
    ]) || starts(&half_old)
    {
        return Quirks::Limited;
    }
    Quirks::None
}

impl Parser {
    pub(super) fn initial(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Text(_, Letters::Spaces) => Flow::Done,
            Piece::Comment(_) | Piece::Instruction(..) => {
                self.insert_remark(piece, Some(Document::ROOT))
            }
            Piece::Doctype(doctype) => {
                let node = self.document.create(Content::Doctype {
                    name: doctype.name.clone().unwrap_or_default(),
                    public: doctype.public.clone().unwrap_or_default(),
                    system: doctype.system.clone().unwrap_or_default(),
                });
                self.document.append(Document::ROOT, node);
                self.set_quirks(doctype);
                self.mode = Mode::BeforeHtml;
                Flow::Done
            }
            _ => {
                self.document.quirks = Quirks::Full;
                self.mode = Mode::BeforeHtml;
                Flow::Again
            }
        }
    }

    pub(super) fn before_html(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Doctype(_) | Piece::Text(_, Letters::Spaces) => return Flow::Done,
            Piece::Comment(_) | Piece::Instruction(..) => {
                return self.insert_remark(piece, Some(Document::ROOT));
            }
            Piece::Start(tag) if tag.name == "html" => {
                self.insert(tag);
                self.mode = Mode::BeforeHead;
                return Flow::Done;
            }
            Piece::End(tag) if !matches!(tag.name.as_str(), "head" | "body" | "html" | "br") => {
                return Flow::Done;
            }
            _ => {}
        }
        self.insert_named("html");
        self.mode = Mode::BeforeHead;
        Flow::Again
    }

    pub(super) fn before_head(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Doctype(_) | Piece::Text(_, Letters::Spaces) => return Flow::Done,
            Piece::Comment(_) | Piece::Instruction(..) => return self.insert_remark(piece, None),
            Piece::Start(tag) if tag.name == "html" => return self.in_body(piece),
            Piece::Start(tag) if tag.name == "head" => {
                self.head = Some(self.insert(tag));
                self.mode = Mode::InHead;
                return Flow::Done;
            }
            Piece::End(tag) if !matches!(tag.name.as_str(), "head" | "body" | "html" | "br") => {
                return Flow::Done;
            }
            _ => {}
        }
        self.head = Some(self.insert_named("head"));
        self.mode = Mode::InHead;
        Flow::Again
    }

    pub(super) fn in_head(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Doctype(_) => return Flow::Done,
            Piece::Text(text, Letters::Spaces) => {
                self.insert_text(text);
                return Flow::Done;
            }
            Piece::Comment(_) | Piece::Instruction(..) => return self.insert_remark(piece, None),
            Piece::Start(tag) => match tag.name.as_str() {
                "html" => return self.in_body(piece),
                "base" | "basefont" | "bgsound" | "link" | "meta" => {
                    self.insert_empty(tag);
                    return Flow::Done;
                }
                "title" => return self.read_raw(tag, Reading::Title),
                "noscript" if !self.has_scripts => {
                    self.insert(tag);
                    self.mode = Mode::InHeadNoscript;
                    return Flow::Done;
                }
                "noscript" | "noframes" | "style" => return self.read_raw(tag, Reading::Raw),
                "script" => return self.read_raw(tag, Reading::Script),
                "template" => {
                    if !self.open_shadow(tag) {
                        self.insert(tag);
                    }
                    self.formats.push(None);
                    self.mode = Mode::InTemplate;
                    self.template_modes.push(Mode::InTemplate);
                    return Flow::Done;
                }
                "head" => return Flow::Done,
                _ => {}
            },
            Piece::End(tag) => match tag.name.as_str() {
                "head" => {
                    self.open.pop();
                    self.mode = Mode::AfterHead;
                    return Flow::Done;
                }
                "template" => {
                    self.end_template();
                    return Flow::Done;
                }
                "body" | "html" | "br" => {}
                _ => return Flow::Done,
            },
            _ => {}
        }
        self.open.pop();
        self.mode = Mode::AfterHead;
        Flow::Again
    }

    fn end_template(&mut self) {
        if !self.has_open("template") {
            return;
        }
        self.close_all_implied();
        self.pop_until(&["template"]);
        self.clear_formats();
        self.template_modes.pop();
        self.reset_mode();
    }

    pub(super) fn in_head_noscript(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Doctype(_) => return Flow::Done,
            Piece::Text(_, Letters::Spaces) | Piece::Comment(_) | Piece::Instruction(..) => {
                return self.in_head(piece);
            }
            Piece::Start(tag) => match tag.name.as_str() {
                "html" => return self.in_body(piece),
                "basefont" | "bgsound" | "link" | "meta" | "noframes" | "style" => {
                    return self.in_head(piece);
                }
                "head" | "noscript" => return Flow::Done,
                _ => {}
            },
            Piece::End(tag) if tag.name == "noscript" => {
                self.open.pop();
                self.mode = Mode::InHead;
                return Flow::Done;
            }
            Piece::End(tag) if tag.name != "br" => return Flow::Done,
            _ => {}
        }
        self.open.pop();
        self.mode = Mode::InHead;
        Flow::Again
    }

    pub(super) fn after_head(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Doctype(_) => return Flow::Done,
            Piece::Text(text, Letters::Spaces) => {
                self.insert_text(text);
                return Flow::Done;
            }
            Piece::Comment(_) | Piece::Instruction(..) => return self.insert_remark(piece, None),
            Piece::Start(tag) => match tag.name.as_str() {
                "html" => return self.in_body(piece),
                "body" => {
                    self.insert(tag);
                    self.allows_frames = false;
                    self.mode = Mode::InBody;
                    return Flow::Done;
                }
                "frameset" => {
                    self.insert(tag);
                    self.mode = Mode::InFrameset;
                    return Flow::Done;
                }
                "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script"
                | "style" | "template" | "title" => {
                    if let Some(head) = self.head {
                        self.open.push(head);
                        let flow = self.in_head(piece);
                        self.open.retain(|node| *node != head);
                        return flow;
                    }
                }
                "head" => return Flow::Done,
                _ => {}
            },
            Piece::End(tag) => match tag.name.as_str() {
                "template" => return self.in_head(piece),
                "body" | "html" | "br" => {}
                _ => return Flow::Done,
            },
            _ => {}
        }
        self.insert_named("body");
        self.mode = Mode::InBody;
        Flow::Again
    }

    pub(super) fn in_text(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Text(text, _) => {
                self.insert_text(text);
                Flow::Done
            }
            Piece::Finished => {
                self.open.pop();
                self.mode = self.return_to;
                Flow::Again
            }
            Piece::End(tag) => {
                let node = self.open.pop();
                self.mode = self.return_to;
                if tag.name == "script" {
                    self.script = node;
                }
                Flow::Done
            }
            _ => Flow::Done,
        }
    }

    pub(super) fn in_template(&mut self, piece: Piece<'_>) -> Flow {
        let next = match piece {
            Piece::Text(..) | Piece::Comment(_) | Piece::Instruction(..) | Piece::Doctype(_) => {
                return self.in_body(piece);
            }
            Piece::Start(tag) => match tag.name.as_str() {
                "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script"
                | "style" | "template" | "title" => return self.in_head(piece),
                "caption" | "colgroup" | "tbody" | "tfoot" | "thead" => Mode::InTable,
                "col" => Mode::InColumnGroup,
                "tr" => Mode::InTableBody,
                "td" | "th" => Mode::InRow,
                _ => Mode::InBody,
            },
            Piece::End(tag) if tag.name == "template" => return self.in_head(piece),
            Piece::End(_) => return Flow::Done,
            Piece::Finished => {
                if !self.has_open("template") {
                    return self.stop();
                }
                self.pop_until(&["template"]);
                self.clear_formats();
                self.template_modes.pop();
                self.reset_mode();
                return Flow::Again;
            }
        };
        self.template_modes.pop();
        self.template_modes.push(next);
        self.mode = next;
        Flow::Again
    }

    pub(super) fn stop(&mut self) -> Flow {
        self.open.clear();
        self.is_finished = true;
        Flow::Done
    }

    pub(super) fn after_body(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Text(_, Letters::Spaces) => return self.in_body(piece),
            Piece::Comment(_) | Piece::Instruction(..) => {
                let root = self.open.first().copied();
                return self.insert_remark(piece, root);
            }
            Piece::Doctype(_) => return Flow::Done,
            Piece::Start(tag) if tag.name == "html" => return self.in_body(piece),
            Piece::End(tag) if tag.name == "html" => {
                if self.context.is_none() {
                    self.mode = Mode::AfterAfterBody;
                }
                return Flow::Done;
            }
            Piece::Finished => return self.stop(),
            _ => {}
        }
        self.mode = Mode::InBody;
        Flow::Again
    }

    pub(super) fn in_frameset(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Text(text, Letters::Spaces) => self.insert_text(text),
            Piece::Comment(_) | Piece::Instruction(..) => return self.insert_remark(piece, None),
            Piece::Start(tag) => match tag.name.as_str() {
                "html" => return self.in_body(piece),
                "frameset" => {
                    self.insert(tag);
                }
                "frame" => self.insert_empty(tag),
                "noframes" => return self.in_head(piece),
                _ => {}
            },
            Piece::End(tag) if tag.name == "frameset" && self.open.len() > 1 => {
                self.open.pop();
                if self.context.is_none() && !self.current_is(&["frameset"]) {
                    self.mode = Mode::AfterFrameset;
                }
            }
            Piece::Finished => return self.stop(),
            _ => {}
        }
        Flow::Done
    }

    pub(super) fn after_frameset(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Text(text, Letters::Spaces) => self.insert_text(text),
            Piece::Comment(_) | Piece::Instruction(..) => return self.insert_remark(piece, None),
            Piece::Start(tag) if tag.name == "html" => return self.in_body(piece),
            Piece::Start(tag) if tag.name == "noframes" => return self.in_head(piece),
            Piece::End(tag) if tag.name == "html" => self.mode = Mode::AfterAfterFrameset,
            Piece::Finished => return self.stop(),
            _ => {}
        }
        Flow::Done
    }

    pub(super) fn after_after_body(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Comment(_) | Piece::Instruction(..) => {
                self.insert_remark(piece, Some(Document::ROOT))
            }
            Piece::Doctype(_) | Piece::Text(_, Letters::Spaces) => self.in_body(piece),
            Piece::Start(tag) if tag.name == "html" => self.in_body(piece),
            Piece::Finished => self.stop(),
            _ => {
                self.mode = Mode::InBody;
                Flow::Again
            }
        }
    }

    pub(super) fn after_after_frameset(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Comment(_) | Piece::Instruction(..) => {
                self.insert_remark(piece, Some(Document::ROOT))
            }
            Piece::Doctype(_) | Piece::Text(_, Letters::Spaces) => self.in_body(piece),
            Piece::Start(tag) if tag.name == "html" => self.in_body(piece),
            Piece::Start(tag) if tag.name == "noframes" => self.in_head(piece),
            Piece::Finished => self.stop(),
            _ => Flow::Done,
        }
    }

    fn holds_html(&self, node: NodeId) -> bool {
        self.document
            .element(node)
            .is_some_and(|element| match element.space {
                Space::Html => false,
                Space::Svg => matches!(&*element.name, "foreignObject" | "desc" | "title"),
                Space::MathMl => {
                    &*element.name == "annotation-xml"
                        && element.attribute("encoding").is_some_and(|encoding| {
                            encoding.eq_ignore_ascii_case("text/html")
                                || encoding.eq_ignore_ascii_case("application/xhtml+xml")
                        })
                }
            })
    }

    fn holds_math_text(&self, node: NodeId) -> bool {
        self.document.element(node).is_some_and(|element| {
            element.space == Space::MathMl
                && matches!(&*element.name, "mi" | "mo" | "mn" | "ms" | "mtext")
        })
    }

    pub(super) fn is_foreign(&self, piece: Piece<'_>) -> bool {
        let Some(node) = self.adjusted_current() else {
            return false;
        };
        let Some(element) = self.document.element(node) else {
            return false;
        };
        if element.space == Space::Html || matches!(piece, Piece::Finished) {
            return false;
        }
        let in_math_text = self.holds_math_text(node);
        let in_html = self.holds_html(node);
        match piece {
            Piece::Start(tag) => {
                let is_glyph = matches!(tag.name.as_str(), "mglyph" | "malignmark");
                let is_svg = element.space == Space::MathMl
                    && &*element.name == "annotation-xml"
                    && tag.name == "svg";
                !(in_html || is_svg || in_math_text && !is_glyph)
            }
            Piece::Text(..) => !(in_html || in_math_text),
            _ => true,
        }
    }

    pub(super) fn in_foreign(&mut self, piece: Piece<'_>) -> Flow {
        match piece {
            Piece::Text(_, Letters::Null) => self.insert_text("\u{FFFD}"),
            Piece::Text(text, letters) => {
                self.insert_text(text);
                if letters == Letters::Words {
                    self.allows_frames = false;
                }
            }
            Piece::Comment(_) | Piece::Instruction(..) => return self.insert_remark(piece, None),
            Piece::Doctype(_) | Piece::Finished => {}
            Piece::Start(tag) => {
                let is_styled_font = tag.name == "font"
                    && tag
                        .attributes
                        .iter()
                        .any(|(name, _)| matches!(name.as_str(), "color" | "face" | "size"));
                if leaves_foreign(&tag.name) || is_styled_font {
                    return self.leave_foreign(piece);
                }
                self.insert_foreign(tag);
            }
            Piece::End(tag) if matches!(tag.name.as_str(), "br" | "p") => {
                return self.leave_foreign(piece);
            }
            Piece::End(tag) => return self.end_foreign(tag, piece),
        }
        Flow::Done
    }

    fn insert_foreign(&mut self, tag: &Tag) {
        let space = self
            .adjusted_current()
            .and_then(|node| self.document.element(node))
            .map_or(Space::Html, |element| element.space);
        let node = self.insert_in(tag, space);
        if tag.closes_itself {
            self.open.pop();
            if space == Space::Svg && tag.name == "script" {
                self.script = Some(node);
            }
        }
    }

    fn leave_foreign(&mut self, piece: Piece<'_>) -> Flow {
        while let Some(node) = self.current() {
            let is_html = self
                .document
                .element(node)
                .is_none_or(|element| element.space == Space::Html);
            if is_html || self.holds_html(node) || self.holds_math_text(node) {
                break;
            }
            self.open.pop();
        }
        self.step_in(self.mode, piece)
    }

    fn end_foreign(&mut self, tag: &Tag, piece: Piece<'_>) -> Flow {
        let mut at = self.open.len();
        while at > 0 {
            at -= 1;
            let node = self.open[at];
            let Some(element) = self.document.element(node) else {
                return Flow::Done;
            };
            if element.space == Space::Html {
                return self.step_in(self.mode, piece);
            }
            let is_svg = element.space == Space::Svg;
            let wanted = if is_svg {
                svg_tag(&tag.name)
            } else {
                &tag.name
            };
            if element.name.eq_ignore_ascii_case(wanted) {
                if at == 0 {
                    return Flow::Done;
                }
                self.open.truncate(at);
                if is_svg && tag.name == "script" {
                    self.script = Some(node);
                }
                return Flow::Done;
            }
            if at == 0 {
                return Flow::Done;
            }
        }
        Flow::Done
    }
}
