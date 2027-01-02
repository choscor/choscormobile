use alloc::string::String;

use choscormobile_script::Engine;

use super::{document, page, world};
use crate::dom::{Content, Document, NodeId, Space};
use crate::html;

const EMPTY: [&str; 18] = [
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input",
    "keygen", "link", "meta", "param", "source", "track", "wbr",
];
const RAW: [&str; 8] = [
    "style",
    "script",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "plaintext",
    "noscript",
];

fn escape(text: &str, is_attribute: bool, out: &mut String) {
    for letter in text.chars() {
        match letter {
            '&' => out.push_str("&amp;"),
            '\u{A0}' => out.push_str("&nbsp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if is_attribute => out.push_str("&quot;"),
            _ => out.push(letter),
        }
    }
}

fn open(document: &Document, id: NodeId, out: &mut String) -> bool {
    match &document.node(id).content {
        Content::Element(element) => {
            out.push('<');
            out.push_str(&element.name);
            for held in &element.attributes {
                out.push(' ');
                out.push_str(&super::elements::full_name(held));
                out.push_str("=\"");
                escape(&held.value, true, out);
                out.push('"');
            }
            out.push('>');
            let is_empty = element.space == Space::Html && EMPTY.contains(&&*element.name);
            if let Some(contents) = element.contents {
                out.push_str(&inner(document, contents));
            }
            !is_empty
        }
        Content::Text(text) => {
            let parent = document.parent(id).and_then(|id| document.element(id));
            if parent
                .is_some_and(|parent| parent.space == Space::Html && RAW.contains(&&*parent.name))
            {
                out.push_str(text);
            } else {
                escape(text, false, out);
            }
            false
        }
        Content::Comment(text) => {
            out.push_str("<!--");
            out.push_str(text);
            out.push_str("-->");
            false
        }
        Content::Instruction { target, data } => {
            out.push_str("<?");
            out.push_str(target);
            out.push(' ');
            out.push_str(data);
            out.push('>');
            false
        }
        Content::Doctype { name, .. } => {
            out.push_str("<!DOCTYPE ");
            out.push_str(name);
            out.push('>');
            false
        }
        Content::Document | Content::Fragment => true,
    }
}

fn close(document: &Document, id: NodeId, out: &mut String) {
    if let Some(element) = document.element(id) {
        out.push_str("</");
        out.push_str(&element.name);
        out.push('>');
    }
}

pub fn outer(document: &Document, id: NodeId) -> String {
    let mut out = String::new();
    write(document, id, &mut out);
    out
}

fn write(document: &Document, root: NodeId, out: &mut String) {
    let mut at = root;
    loop {
        let has_end = open(document, at, out);
        if has_end {
            if let Some(first) = document.node(at).first {
                at = first;
                continue;
            }
            close(document, at, out);
        }
        loop {
            if at == root {
                return;
            }
            if let Some(next) = document.node(at).next {
                at = next;
                break;
            }
            let Some(parent) = document.parent(at) else {
                return;
            };
            at = parent;
            close(document, at, out);
        }
    }
}

pub fn inner(document: &Document, id: NodeId) -> String {
    let contents = document.element(id).and_then(|element| element.contents);
    let mut out = String::new();
    for child in document.children(contents.unwrap_or(id)) {
        write(document, child, &mut out);
    }
    out
}

pub fn fragment(engine: &mut Engine, context: NodeId, text: &str, runs: bool) -> NodeId {
    fragment_with(engine, context, text, runs, false)
}

pub fn fragment_with(
    engine: &mut Engine,
    context: NodeId,
    text: &str,
    runs: bool,
    allows_shadows: bool,
) -> NodeId {
    engine.heap.count(text.len() * 2);
    let taken = core::mem::take(document(engine));
    let (held, fragment) = html::parse_fragment(taken, context, text, (true, allows_shadows));
    page(engine).document = held;
    let world = world(engine);
    let document = &world.page.document;
    for id in document.descendants(fragment) {
        if document
            .element(id)
            .is_some_and(|element| &*element.name == "script")
        {
            if runs {
                world.made_scripts.insert(id);
            } else {
                world.done_scripts.insert(id);
            }
        }
    }
    fragment
}
