use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::dom::{
    Attribute, AttributeSpace, Content, Document, Element, Name, NodeId, Quirks, Space,
};
use crate::html::entity;

const DEEPEST: usize = 512;
const MOST_EXPANDED: usize = 1 << 20;

const SVG: &str = "http://www.w3.org/2000/svg";
const MATH: &str = "http://www.w3.org/1998/Math/MathML";
const HTML: &str = "http://www.w3.org/1999/xhtml";

type Spaces = Rc<BTreeMap<String, String>>;

struct Open {
    id: NodeId,
    name: String,
    spaces: Spaces,
}

struct Reader<'t> {
    rest: &'t str,
    document: Document,
    meanings: BTreeMap<&'t str, &'t str>,
    open: Vec<Open>,
    expanded: usize,
}

fn cut<'t>(text: &'t str, end: &str) -> (&'t str, &'t str) {
    text.split_once(end).unwrap_or((text, ""))
}

fn word(text: &str) -> (&str, &str) {
    let end = text
        .find(|letter: char| letter.is_ascii_whitespace() || matches!(letter, '=' | '>' | '/'))
        .unwrap_or(text.len());
    text.split_at_checked(end).unwrap_or((text, ""))
}

#[must_use]
pub fn parse(text: &str) -> Document {
    let mut reader = Reader {
        rest: text.trim_start_matches('\u{FEFF}'),
        document: Document::new(),
        meanings: BTreeMap::new(),
        open: Vec::new(),
        expanded: 0,
    };
    reader.document.quirks = Quirks::None;
    while !reader.rest.is_empty() {
        reader.step();
    }
    reader.document
}

impl<'t> Reader<'t> {
    fn put(&mut self, content: Content) -> NodeId {
        let parent = self.open.last().map_or(Document::ROOT, |open| open.id);
        let id = self.document.create(content);
        self.document.append(parent, id);
        id
    }

    fn step(&mut self) {
        let rest = self.rest;
        if let Some(inside) = rest.strip_prefix("<!--") {
            let (comment, after) = cut(inside, "-->");
            self.put(Content::Comment(comment.into()));
            self.rest = after;
        } else if let Some(inside) = rest.strip_prefix("<![CDATA[") {
            let (text, after) = cut(inside, "]]>");
            self.text(text.into());
            self.rest = after;
        } else if let Some(inside) = rest.strip_prefix("<?") {
            self.rest = cut(inside, "?>").1;
        } else if let Some(inside) = rest.strip_prefix("<!DOCTYPE") {
            self.doctype(inside);
        } else if let Some(inside) = rest.strip_prefix("</") {
            let (name, after) = cut(inside, ">");
            if let Some(place) = self.open.iter().rposition(|open| open.name == name.trim()) {
                self.open.truncate(place);
            }
            self.rest = after;
        } else if let Some(inside) = rest.strip_prefix('<') {
            self.rest = inside;
            self.element();
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            let (text, after) = rest.split_at_checked(end).unwrap_or((rest, ""));
            self.rest = after;
            let text = self.plain(text);
            self.text(text);
        }
    }

    fn text(&mut self, text: String) {
        if !self.open.is_empty() && !text.is_empty() {
            self.put(Content::Text(text));
        }
    }

    fn doctype(&mut self, inside: &'t str) {
        let plain = inside.find('>').unwrap_or(inside.len());
        let Some(start) = inside.find('[').filter(|start| *start < plain) else {
            self.rest = cut(inside, ">").1;
            return;
        };
        let inside = inside.get(start + 1..).unwrap_or_default();
        let (mut declared, after) = cut(inside, "]");
        self.rest = cut(after, ">").1;
        while let Some((_, next)) = declared.split_once("<!ENTITY") {
            let next = next.trim_start();
            let (name, next) = word(next);
            let next = next.trim_start();
            let quote = if next.starts_with('\'') { "'" } else { "\"" };
            let Some(next) = next.strip_prefix(quote) else {
                declared = next;
                continue;
            };
            let (value, next) = cut(next, quote);
            self.meanings.insert(name, value);
            declared = next;
        }
    }

    fn plain(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('&') {
            out.push_str(before);
            let Some((name, next)) = after.split_once(';') else {
                out.push('&');
                rest = after;
                continue;
            };
            let code = name.strip_prefix('#').map(|digits| {
                digits
                    .strip_prefix('x')
                    .map_or_else(|| digits.parse(), |hex| u32::from_str_radix(hex, 16))
            });
            if let Some(code) = code {
                let letter = code.ok().and_then(char::from_u32);
                out.push(letter.unwrap_or(char::REPLACEMENT_CHARACTER));
            } else if let Some(meaning) = self.meanings.get(name) {
                self.expanded += meaning.len();
                if self.expanded < MOST_EXPANDED {
                    out.push_str(meaning);
                }
            } else if let Some(meaning) = entity(&[name, ";"].concat()) {
                out.push_str(meaning);
            }
            rest = next;
        }
        out.push_str(rest);
        out.replace("\r\n", "\n")
    }

    fn attributes(&mut self) -> Vec<(&'t str, String)> {
        let mut found: Vec<(&'t str, String)> = Vec::new();
        loop {
            self.rest = self.rest.trim_start();
            if self.rest.is_empty() || self.rest.starts_with(['>', '/']) {
                return found;
            }
            let (name, after) = word(self.rest);
            let after = after.trim_start();
            let Some(after) = after.strip_prefix('=') else {
                self.rest = after;
                continue;
            };
            let after = after.trim_start();
            let (value, after) = if let Some(inside) = after.strip_prefix('\'') {
                cut(inside, "'")
            } else if let Some(inside) = after.strip_prefix('"') {
                cut(inside, "\"")
            } else {
                word(after)
            };
            self.rest = after;
            let value = self.plain(value);
            if !found.iter().any(|(known, _)| *known == name) {
                found.push((name, value));
            }
        }
    }

    fn element(&mut self) {
        let (tag, after) = word(self.rest);
        self.rest = after;
        let found = self.attributes();
        let is_empty = self.rest.starts_with('/');
        self.rest = self.rest.strip_prefix('/').unwrap_or(self.rest);
        self.rest = self.rest.strip_prefix('>').unwrap_or(self.rest);
        let mut spaces = self
            .open
            .last()
            .map_or_else(Spaces::default, |open| Rc::clone(&open.spaces));
        let mut attributes = Vec::new();
        for (name, value) in found {
            let (prefix, local) = name.split_once(':').unwrap_or(("", name));
            if name == "xmlns" || prefix == "xmlns" {
                let prefix = if name == "xmlns" { "" } else { local };
                Rc::make_mut(&mut spaces).insert(prefix.into(), value.clone());
            }
            let (space, local) = match prefix {
                "xmlns" => (AttributeSpace::XmlNs, local),
                "xml" => (AttributeSpace::Xml, local),
                "xlink" => (AttributeSpace::XLink, local),
                _ => (AttributeSpace::None, name),
            };
            attributes.push(Attribute {
                space,
                name: self.document.name(local),
                value: value.into(),
            });
        }
        let (space, name) = self.named(tag, &spaces);
        let contents = (space == Space::Html && &*name == "template")
            .then(|| self.document.create(Content::Fragment));
        let id = self.put(Content::Element(Element {
            space,
            name,
            attributes,
            contents,
            shadow: None,
        }));
        if !is_empty && self.open.len() < DEEPEST {
            self.open.push(Open {
                id,
                name: tag.into(),
                spaces,
            });
        }
    }

    fn named(&mut self, tag: &str, spaces: &Spaces) -> (Space, Name) {
        let (prefix, local) = tag.split_once(':').unwrap_or(("", tag));
        let (space, name) = match spaces.get(prefix).map(|space| &**space) {
            Some(SVG) => (Space::Svg, local),
            Some(HTML) => (Space::Html, local),
            Some(MATH) => (Space::MathMl, local),
            None if prefix.is_empty() && !self.open.is_empty() => {
                let above = self.open.last().and_then(|open| {
                    let element = self.document.element(open.id)?;
                    Some(element.space)
                });
                (above.unwrap_or(Space::Svg), local)
            }
            _ => (Space::Svg, tag),
        };
        (space, self.document.name(name))
    }
}

#[cfg(test)]
mod tests {
    use alloc::format;
    use alloc::vec::Vec;

    use super::parse;
    use crate::dom::{Document, Space};

    #[test]
    fn prefixes_entities_and_empty_tags_are_understood() {
        let text = "<?xml version='1.0'?><!DOCTYPE svg [<!ENTITY red \"#f00\">]>\
            <s:svg xmlns:s='http://www.w3.org/2000/svg' xmlns:x='urn:other'>\
            <s:rect fill='&red;'/><x:b/><s:text>1 &lt; 2<![CDATA[ & 3]]></s:text></s:svg>";
        let document = parse(text);
        let found: Vec<_> = document
            .descendants(Document::ROOT)
            .filter_map(|id| document.element(id))
            .collect();
        let names: Vec<&str> = found.iter().map(|element| &*element.name).collect();
        assert_eq!(names, ["svg", "rect", "x:b", "text"]);
        assert!(found.iter().all(|element| element.space == Space::Svg));
        assert_eq!(found[1].attribute("fill"), Some("#f00"));
        assert_eq!(document.text(Document::ROOT), "1 < 2 & 3");
    }

    #[test]
    fn repeated_entities_cannot_fill_the_memory() {
        let big = "x".repeat(60_000);
        let many = "&a;".repeat(60_000);
        let document = parse(&format!(
            "<!DOCTYPE s [<!ENTITY a \"{big}\">]><s>{many}</s>"
        ));
        assert!(document.text(Document::ROOT).len() < 1 << 21);
    }

    #[test]
    fn broken_files_end() {
        for text in [
            "<",
            "<a",
            "<a b",
            "<a b=",
            "<a b='",
            "<!DOCTYPE x [",
            "</",
            "<a =>",
            "&",
            "<a><a><",
        ] {
            assert!(!parse(text).is_empty());
        }
    }
}
