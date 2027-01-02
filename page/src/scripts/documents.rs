use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, method, numbers};

use super::classes::Sort;
use super::collections::{self, Filter};
use super::{
    Ready, World, bool_argument, create, customs, document, elements, events, fail, held, inside,
    markup, maybe_wrap, node_argument, node_or_null, nodes, set_inside, stage, string,
    text_argument, text_of, this_held, this_node, world, wrap, wrapped,
};
use crate::dom::{Content, Document, NodeId, Quirks, Space};
use crate::html;

pub static BY_ID: &[Native] = &[method("getElementById", 1, |e, c| {
    let within = this_node(e, c)?;
    let wanted = text_argument(e, c, 0)?;
    let held = document(e);
    let found = held.descendants(within).find(|id| {
        !wanted.is_empty()
            && held
                .element(*id)
                .is_some_and(|element| element.attribute("id") == Some(&wanted))
    });
    Ok(maybe_wrap(e, found))
})];

pub static DOCUMENT: &[Native] = &[
    method("getElementById", 1, |e, c| (BY_ID[0].call)(e, c)),
    method("getElementsByTagName", 1, elements::by_tag),
    method("getElementsByTagNameNS", 2, |e, c| {
        elements::by_tag_in_space(e, c)
    }),
    method("getElementsByClassName", 1, elements::by_class),
    method("getElementsByName", 1, |e, c| {
        let id = this_node(e, c)?;
        let name = text_argument(e, c, 0)?;
        let made = collections::live(e, Sort::NodeList, id, Filter::Name, &name);
        Ok(Value::Object(made))
    }),
    method("get documentElement", 0, |e, c| {
        let id = this_node(e, c)?;
        let found = top(document(e), id);
        Ok(maybe_wrap(e, found))
    }),
    method("get head", 0, |e, c| part(e, c, &["head"])),
    method("get body", 0, |e, c| part(e, c, &["body", "frameset"])),
    method("set body", 1, |e, c| {
        let id = this_node(e, c)?;
        let new = node_argument(e, c, 0)?;
        let held = document(e);
        let is_body = held
            .element(new)
            .is_some_and(|element| element.is("body") || element.is("frameset"));
        let Some(top) = top(held, id).filter(|_| is_body) else {
            return Err(fail(e, "HierarchyRequestError", "This can't be the body"));
        };
        if let Some(old) = child_named(document(e), top, &["body", "frameset"]) {
            nodes::remove(e, old);
        }
        nodes::add(e, top, new, None)?;
        Ok(Value::Undefined)
    }),
    method("get title", 0, |e, c| {
        let id = this_node(e, c)?;
        let held = document(e);
        let title = title_of(held, id).map_or_else(String::new, |id| held.text(id));
        let words: Vec<&str> = title.split_ascii_whitespace().collect();
        let title = words.join(" ");
        Ok(string(e, &title))
    }),
    method("set title", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        let held = document(e);
        if let Some(title) = title_of(held, id) {
            nodes::replace_with_text(e, title, &text)?;
        } else if let Some(top) = top(held, id)
            && let Some(head) = child_named(held, top, &["head"])
        {
            let title = elements::make(e, "title", Space::Html);
            nodes::replace_with_text(e, title, &text)?;
            nodes::put(e, head, title, None)?;
        }
        Ok(Value::Undefined)
    }),
    method("get doctype", 0, |e, c| {
        nodes::near(e, c, |d, id| {
            d.children(id)
                .find(|at| matches!(d.node(*at).content, Content::Doctype { .. }))
        })
    }),
    method("get readyState", 0, |e, c| {
        let id = this_node(e, c)?;
        let ready = if id == Document::ROOT {
            world(e).ready
        } else {
            Ready::Complete
        };
        let text = match ready {
            Ready::Loading => "loading",
            Ready::Interactive => "interactive",
            Ready::Complete => "complete",
        };
        Ok(string(e, text))
    }),
    method("get URL", 0, |e, _| address(e)),
    method("get documentURI", 0, |e, _| address(e)),
    method("get referrer", 0, |e, _| Ok(string(e, ""))),
    method("get domain", 0, |e, _| {
        let address = world(e).address.clone();
        let host = crate::address::Parts::of(&address).host;
        Ok(string(e, &host))
    }),
    method("get characterSet", 0, |e, _| Ok(string(e, "UTF-8"))),
    method("get charset", 0, |e, _| Ok(string(e, "UTF-8"))),
    method("get inputEncoding", 0, |e, _| Ok(string(e, "UTF-8"))),
    method("get contentType", 0, |e, c| {
        let id = this_node(e, c)?;
        let is_page = id == Document::ROOT || world(e).pages.contains(&id);
        Ok(string(
            e,
            if is_page {
                "text/html"
            } else {
                "application/xml"
            },
        ))
    }),
    method("get compatMode", 0, |e, _| {
        let is_old = document(e).quirks == Quirks::Full;
        Ok(string(e, if is_old { "BackCompat" } else { "CSS1Compat" }))
    }),
    method("get defaultView", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(if id == Document::ROOT {
            Value::Object(e.global)
        } else {
            Value::Null
        })
    }),
    method("get hidden", 0, |_, _| Ok(Value::Bool(false))),
    method("get visibilityState", 0, |e, _| Ok(string(e, "visible"))),
    method("hasFocus", 0, |_, _| Ok(Value::Bool(true))),
    method("get fullscreenElement", 0, |_, _| Ok(Value::Null)),
    method("get fullscreenEnabled", 0, |_, _| Ok(Value::Bool(false))),
    method("get designMode", 0, |e, _| Ok(string(e, "off"))),
    method("get activeElement", 0, |e, _| {
        let focused = super::page(e).situation.focused;
        let focused = focused.map(|id| document(e).told(id, Document::ROOT));
        let found = focused.or_else(|| body(e));
        Ok(maybe_wrap(e, found))
    }),
    method("get currentScript", 0, |e, _| {
        let script = world(e).current_script;
        Ok(maybe_wrap(e, script))
    }),
    method("get scrollingElement", 0, |e, c| nodes::near(e, c, top)),
    method("get forms", 0, |e, c| tagged(e, c, "form")),
    method("get images", 0, |e, c| listed(e, c, Filter::Images)),
    method("get links", 0, |e, c| listed(e, c, Filter::Links)),
    method("get scripts", 0, |e, c| tagged(e, c, "script")),
    method("get embeds", 0, |e, c| tagged(e, c, "embed")),
    method("get plugins", 0, |e, c| tagged(e, c, "embed")),
    method("get anchors", 0, |e, c| tagged(e, c, "a")),
    method("get implementation", 0, |e, _| {
        Ok(Value::Object(held(e, Sort::DOMImplementation, Vec::new())))
    }),
    method("get styleSheets", 0, |e, _| {
        super::styles::sheets(e, Document::ROOT)
    }),
    method("get adoptedStyleSheets", 0, |e, _| {
        Ok(super::styles::adopted(e, Document::ROOT))
    }),
    method("set adoptedStyleSheets", 1, |e, c| {
        let list = e.argument(c, 0);
        super::styles::adopt(e, Document::ROOT, list)?;
        Ok(Value::Undefined)
    }),
    method("get cookie", 0, |e, _| {
        let cookie = world(e).cookies.join("; ");
        Ok(string(e, &cookie))
    }),
    method("set cookie", 1, |e, c| {
        let text = text_argument(e, c, 0)?;
        super::window::set_cookie(e, &text);
        Ok(Value::Undefined)
    }),
    method("createElement", 1, |e, c| {
        let name = text_argument(e, c, 0)?;
        check_name(e, &name)?;
        let options = e.argument(c, 1);
        let name = name.to_ascii_lowercase();
        let id = if this_node(e, c)? == Document::ROOT {
            customs::create(e, &name, options)?
        } else {
            elements::make(e, &name, Space::Html)
        };
        Ok(wrap(e, id))
    }),
    method("createElementNS", 2, |e, c| {
        let space = e.argument(c, 0);
        let space = if space.is_nothing() {
            String::new()
        } else {
            text_of(e, space)?
        };
        let name = text_argument(e, c, 1)?;
        check_name(e, &name)?;
        let space = elements::space_at(&space);
        let local = name.rsplit(':').next().unwrap_or(&name);
        let name = if space == Space::Html { &name } else { local };
        let id = if space == Space::Html {
            let (name, options) = (String::from(name), e.argument(c, 2));
            customs::create(e, &name, options)?
        } else {
            elements::make(e, name, space)
        };
        Ok(wrap(e, id))
    }),
    method("createTextNode", 1, |e, c| {
        let text = text_argument(e, c, 0)?;
        let id = create(e, Content::Text(text));
        Ok(wrap(e, id))
    }),
    method("createCDATASection", 1, |e, _| {
        Err(fail(
            e,
            "NotSupportedError",
            "HTML documents have no CDATA sections",
        ))
    }),
    method("createComment", 1, |e, c| {
        let text = text_argument(e, c, 0)?;
        let id = create(e, Content::Comment(text));
        Ok(wrap(e, id))
    }),
    method("createProcessingInstruction", 2, |e, c| {
        let (target, data) = (text_argument(e, c, 0)?, text_argument(e, c, 1)?);
        check_name(e, &target)?;
        if data.contains("?>") {
            return Err(fail(e, "InvalidCharacterError", "The data has ?> in it"));
        }
        let id = create(e, Content::Instruction { target, data });
        Ok(wrap(e, id))
    }),
    method("createDocumentFragment", 0, |e, _| {
        let id = create(e, Content::Fragment);
        Ok(wrap(e, id))
    }),
    method("createAttribute", 1, |e, c| {
        let name = text_argument(e, c, 0)?.to_ascii_lowercase();
        check_name(e, &name)?;
        let (name, value) = (string(e, &name), string(e, ""));
        let values = Vec::from([Value::Null, name, value]);
        Ok(Value::Object(held(e, Sort::Attr, values)))
    }),
    method("createEvent", 1, |e, c| {
        let name = text_argument(e, c, 0)?.to_ascii_lowercase();
        let sort = match name.as_str() {
            "event" | "events" | "htmlevents" | "svgevents" => Sort::Event,
            "customevent" => Sort::CustomEvent,
            "uievent" | "uievents" => Sort::UIEvent,
            "mouseevent" | "mouseevents" => Sort::MouseEvent,
            "keyboardevent" => Sort::KeyboardEvent,
            "focusevent" => Sort::FocusEvent,
            "messageevent" => Sort::MessageEvent,
            "hashchangeevent" => Sort::HashChangeEvent,
            "compositionevent" | "textevent" => Sort::CompositionEvent,
            "storageevent" => Sort::StorageEvent,
            "beforeunloadevent" => Sort::BeforeUnloadEvent,
            "dragevent" => Sort::DragEvent,
            _ => return Err(fail(e, "NotSupportedError", "There is no such event")),
        };
        events::raw(e, sort)
    }),
    method("createRange", 0, |e, _| Ok(new_range(e))),
    method("createTreeWalker", 1, |e, c| walker(e, c, Sort::TreeWalker)),
    method("createNodeIterator", 1, |e, c| {
        walker(e, c, Sort::NodeIterator)
    }),
    method("importNode", 1, |e, c| {
        let id = node_argument(e, c, 0)?;
        if matches!(document(e).node(id).content, Content::Document) {
            return Err(fail(e, "NotSupportedError", "A document can't be imported"));
        }
        let copy = nodes::copy(e, id, bool_argument(e, c, 1));
        Ok(wrap(e, copy))
    }),
    method("adoptNode", 1, |e, c| {
        let id = node_argument(e, c, 0)?;
        if matches!(document(e).node(id).content, Content::Document) {
            return Err(fail(e, "NotSupportedError", "A document can't be adopted"));
        }
        nodes::remove(e, id);
        Ok(e.argument(c, 0))
    }),
    method("open", 0, |e, c| {
        stage::open_for_writing(e);
        Ok(c.this)
    }),
    method("close", 0, |e, _| {
        stage::close_writing(e)?;
        Ok(Value::Undefined)
    }),
    method("write", 0, |e, c| write(e, c, "")),
    method("writeln", 0, |e, c| write(e, c, "\n")),
    method("execCommand", 1, |_, _| Ok(Value::Bool(false))),
    method("queryCommandSupported", 1, |_, _| Ok(Value::Bool(false))),
    method("queryCommandEnabled", 1, |_, _| Ok(Value::Bool(false))),
    method("elementFromPoint", 2, |e, c| {
        let found = super::places::elements_at(e, c)?;
        let found = super::shadows::seen_from(e, Document::ROOT, found);
        Ok(maybe_wrap(e, found.first().copied()))
    }),
    method("elementsFromPoint", 2, |e, c| {
        let found = super::places::elements_at(e, c)?;
        let found = super::shadows::seen_from(e, Document::ROOT, found);
        let found = found.into_iter().map(|id| wrap(e, id)).collect();
        Ok(e.array(found))
    }),
    method("getSelection", 0, |e, _| Ok(selection(e))),
    method("getAnimations", 0, |e, _| Ok(e.array(Vec::new()))),
    method("get location", 0, |e, _| {
        let name = e.heap.atoms.intern("location");
        e.get(Value::Object(e.global), name)
    }),
    method("set location", 1, |e, c| {
        let name = e.heap.atoms.intern("location");
        let value = e.argument(c, 0);
        e.set(Value::Object(e.global), name, value)?;
        Ok(Value::Undefined)
    }),
    method("get fonts", 0, |e, _| Ok(super::window::fonts(e))),
    method("get timeline", 0, |_, _| Ok(Value::Null)),
];

pub static IMPLEMENTATION: &[Native] = &[
    method("hasFeature", 0, |_, _| Ok(Value::Bool(true))),
    method("createHTMLDocument", 0, |e, c| {
        let title = e.argument(c, 0);
        let mut text = String::from("<!DOCTYPE html><html><head>");
        if title != Value::Undefined {
            text.push_str("<title></title>");
        }
        text.push_str("</head><body></body></html>");
        let id = parsed(e, &text);
        if title != Value::Undefined {
            let title = text_of(e, title)?;
            if let Some(held) = title_of(document(e), id) {
                nodes::replace_with_text(e, held, &title)?;
            }
        }
        Ok(wrap(e, id))
    }),
    method("createDocument", 2, |e, c| {
        let id = create(e, Content::Document);
        if let Some(doctype) = node_or_null(e, c, 2)? {
            nodes::add(e, id, doctype, None)?;
        }
        let name = e.argument(c, 1);
        let name = if name == Value::Null {
            String::new()
        } else {
            text_of(e, name)?
        };
        if !name.is_empty() {
            let space = e.argument(c, 0);
            let space = if space.is_nothing() {
                String::new()
            } else {
                text_of(e, space)?
            };
            let element = elements::make(e, &name, elements::space_at(&space));
            nodes::add(e, id, element, None)?;
        }
        Ok(wrap(e, id))
    }),
    method("createDocumentType", 3, |e, c| {
        let content = Content::Doctype {
            name: text_argument(e, c, 0)?,
            public: text_argument(e, c, 1)?,
            system: text_argument(e, c, 2)?,
        };
        let id = create(e, content);
        Ok(wrap(e, id))
    }),
];

pub static PARSER: &[Native] = &[method("parseFromString", 2, |e, c| {
    let (text, kind) = (text_argument(e, c, 0)?, text_argument(e, c, 1)?);
    let id = match kind.as_str() {
        "text/html" => parsed(e, &text),
        "text/xml" | "application/xml" | "application/xhtml+xml" | "image/svg+xml" => {
            let id = create(e, Content::Document);
            let fragment = markup::fragment(e, Document::ROOT, &text, false);
            let children: Vec<NodeId> = document(e).children(fragment).collect();
            for child in children {
                if !matches!(document(e).node(child).content, Content::Text(_)) {
                    document(e).append(id, child);
                }
            }
            id
        }
        _ => return Err(e.wrong("This kind of text can't be read")),
    };
    Ok(wrap(e, id))
})];

pub static SERIALIZER: &[Native] = &[method("serializeToString", 1, |e, c| {
    let id = node_argument(e, c, 0)?;
    let text = markup::outer(document(e), id);
    Ok(string(e, &text))
})];

const START: usize = 0;
const END: usize = 2;

pub static RANGE: &[Native] = &[
    method("get startContainer", 0, |e, c| edge_part(e, c, 0)),
    method("get startOffset", 0, |e, c| edge_part(e, c, 1)),
    method("get endContainer", 0, |e, c| edge_part(e, c, 2)),
    method("get endOffset", 0, |e, c| edge_part(e, c, 3)),
    method("get collapsed", 0, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        Ok(Value::Bool(edge(e, range, START) == edge(e, range, END)))
    }),
    method("get commonAncestorContainer", 0, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let (one, two) = (edge(e, range, START).0, edge(e, range, END).0);
        let held = document(e);
        let found = held.up(one).find(|at| held.is_within(two, *at));
        Ok(maybe_wrap(e, found))
    }),
    method("setStart", 2, |e, c| set_edge(e, c, START)),
    method("setEnd", 2, |e, c| set_edge(e, c, END)),
    method("setStartBefore", 1, |e, c| set_beside(e, c, START, 0)),
    method("setStartAfter", 1, |e, c| set_beside(e, c, START, 1)),
    method("setEndBefore", 1, |e, c| set_beside(e, c, END, 0)),
    method("setEndAfter", 1, |e, c| set_beside(e, c, END, 1)),
    method("selectNode", 1, |e, c| {
        set_beside(e, c, START, 0)?;
        set_beside(e, c, END, 1)
    }),
    method("selectNodeContents", 1, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let id = node_argument(e, c, 0)?;
        let most = most_in(document(e), id);
        put_edge(e, range, START, (id, 0));
        put_edge(e, range, END, (id, most));
        Ok(Value::Undefined)
    }),
    method("collapse", 0, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let (from, to) = if bool_argument(e, c, 0) {
            (START, END)
        } else {
            (END, START)
        };
        let place = edge(e, range, from);
        put_edge(e, range, to, place);
        Ok(Value::Undefined)
    }),
    method("cloneRange", 0, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let values = (0..4).map(|place| inside(e, range, place)).collect();
        Ok(Value::Object(held(e, Sort::Range, values)))
    }),
    method("detach", 0, |_, _| Ok(Value::Undefined)),
    method("toString", 0, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let text = text_in(e, range);
        Ok(string(e, &text))
    }),
    method("createContextualFragment", 1, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let text = text_argument(e, c, 0)?;
        let at = edge(e, range, START).0;
        let held = document(e);
        let context = held.up(at).find(|id| held.element(*id).is_some());
        let context = context.or_else(|| body(e)).unwrap_or(Document::ROOT);
        let fragment = markup::fragment(e, context, &text, true);
        Ok(wrap(e, fragment))
    }),
    method("insertNode", 1, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let new = node_argument(e, c, 0)?;
        let (parent, before) = from_start(e, range)?;
        nodes::add(e, parent, new, before)?;
        Ok(Value::Undefined)
    }),
    method("deleteContents", 0, |e, c| {
        take_out(e, c, true, false)?;
        Ok(Value::Undefined)
    }),
    method("extractContents", 0, |e, c| take_out(e, c, true, true)),
    method("cloneContents", 0, |e, c| take_out(e, c, false, true)),
    method("surroundContents", 1, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let parent = node_argument(e, c, 0)?;
        let inner = take_out(e, c, true, true)?;
        let (place, before) = from_start(e, range)?;
        nodes::add(e, place, parent, before)?;
        if let Some(inner) = wrapped(e, inner) {
            nodes::add(e, parent, inner, None)?;
        }
        Ok(Value::Undefined)
    }),
    method("compareBoundaryPoints", 2, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let how = numbers::to_u32(super::number_argument(e, c, 0)?);
        let other = match e.argument(c, 1) {
            Value::Object(other) if super::sort_of(e, other) == Some(Sort::Range) => other,
            _ => return Err(e.wrong("This is not a range")),
        };
        let (own, its) = match how {
            0 => (START, START),
            1 => (END, START),
            2 => (END, END),
            3 => (START, END),
            _ => return Err(fail(e, "NotSupportedError", "There is no such comparison")),
        };
        let (own, its) = (edge(e, range, own), edge(e, other, its));
        let held = document(e);
        if held.root_of(own.0) != held.root_of(its.0) {
            return Err(fail(e, "WrongDocumentError", "The ranges are far apart"));
        }
        Ok(Value::Number(compared(held, own, its)))
    }),
    method("comparePoint", 2, |e, c| match point_in(e, c)? {
        Some(place) => Ok(Value::Number(place)),
        None => Err(fail(e, "WrongDocumentError", "The node is somewhere else")),
    }),
    method("isPointInRange", 2, |e, c| {
        Ok(Value::Bool(point_in(e, c)? == Some(0.0)))
    }),
    method("intersectsNode", 1, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let id = node_argument(e, c, 0)?;
        let (start, end) = (edge(e, range, START), edge(e, range, END));
        let held = document(e);
        if held.root_of(id) != held.root_of(start.0) {
            return Ok(Value::Bool(false));
        }
        let Some(parent) = held.parent(id) else {
            return Ok(Value::Bool(true));
        };
        let place = held.children(parent).position(|at| at == id).unwrap_or(0);
        let is_before = is_after(held, end, (parent, place));
        let is_behind = is_after(held, (parent, place + 1), start);
        Ok(Value::Bool(is_before && is_behind))
    }),
    method("getBoundingClientRect", 0, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let id = edge(e, range, START).0;
        Ok(super::places::whole_of(e, id))
    }),
    method("getClientRects", 0, |e, c| {
        let range = this_held(e, c, Sort::Range)?;
        let id = edge(e, range, START).0;
        Ok(super::places::parts_of(e, id))
    }),
];

pub static SELECTION: &[Native] = &[
    method("get rangeCount", 0, |e, c| {
        let has = selected(e, c)?.is_some();
        Ok(Value::Number(if has { 1.0 } else { 0.0 }))
    }),
    method("get isCollapsed", 0, |e, c| {
        let range = selected(e, c)?;
        let is_empty = range.is_none_or(|range| edge(e, range, START) == edge(e, range, END));
        Ok(Value::Bool(is_empty))
    }),
    method("get type", 0, |e, c| {
        let has = selected(e, c)?.is_some();
        Ok(string(e, if has { "Range" } else { "None" }))
    }),
    method("get anchorNode", 0, |e, c| selected_part(e, c, 0)),
    method("get anchorOffset", 0, |e, c| selected_part(e, c, 1)),
    method("get focusNode", 0, |e, c| selected_part(e, c, 2)),
    method("get focusOffset", 0, |e, c| selected_part(e, c, 3)),
    method("getRangeAt", 1, |e, c| match selected(e, c)? {
        Some(range) => Ok(Value::Object(range)),
        None => Err(fail(e, "IndexSizeError", "Nothing is selected")),
    }),
    method("addRange", 1, |e, c| {
        let selection = this_held(e, c, Sort::Selection)?;
        let range = e.argument(c, 0);
        set_inside(e, selection, 0, range);
        Ok(Value::Undefined)
    }),
    method("removeAllRanges", 0, |e, c| {
        let selection = this_held(e, c, Sort::Selection)?;
        set_inside(e, selection, 0, Value::Null);
        Ok(Value::Undefined)
    }),
    method("empty", 0, |e, c| {
        let selection = this_held(e, c, Sort::Selection)?;
        set_inside(e, selection, 0, Value::Null);
        Ok(Value::Undefined)
    }),
    method("collapse", 1, |e, c| {
        let selection = this_held(e, c, Sort::Selection)?;
        let Some(id) = node_or_null(e, c, 0)? else {
            set_inside(e, selection, 0, Value::Null);
            return Ok(Value::Undefined);
        };
        let at = super::number_argument(e, c, 1)?;
        let Value::Object(range) = new_range(e) else {
            return Ok(Value::Undefined);
        };
        let place = (id, numbers::to_usize(at));
        put_edge(e, range, START, place);
        put_edge(e, range, END, place);
        set_inside(e, selection, 0, Value::Object(range));
        Ok(Value::Undefined)
    }),
    method("selectAllChildren", 1, |e, c| {
        let selection = this_held(e, c, Sort::Selection)?;
        let id = node_argument(e, c, 0)?;
        let most = document(e).children(id).count();
        let Value::Object(range) = new_range(e) else {
            return Ok(Value::Undefined);
        };
        put_edge(e, range, START, (id, 0));
        put_edge(e, range, END, (id, most));
        set_inside(e, selection, 0, Value::Object(range));
        Ok(Value::Undefined)
    }),
    method("toString", 0, |e, c| {
        let range = selected(e, c)?;
        let text = range.map_or_else(String::new, |range| text_in(e, range));
        Ok(string(e, &text))
    }),
];

fn selected(engine: &mut Engine, call: &Call) -> Done<Option<ObjectRef>> {
    let selection = this_held(engine, call, Sort::Selection)?;
    Ok(inside(engine, selection, 0).object())
}

fn selected_part(engine: &mut Engine, call: &Call, place: usize) -> Done<Value> {
    let range = selected(engine, call)?;
    Ok(match range {
        Some(range) => inside(engine, range, place),
        None if place % 2 == 1 => Value::Number(0.0),
        None => Value::Null,
    })
}

pub fn selection(engine: &mut Engine) -> Value {
    if let Some(known) = world(engine).selection {
        return Value::Object(known);
    }
    let made = held(engine, Sort::Selection, Vec::from([Value::Null]));
    world(engine).selection = Some(made);
    Value::Object(made)
}

fn edge_part(engine: &mut Engine, call: &Call, place: usize) -> Done<Value> {
    let range = this_held(engine, call, Sort::Range)?;
    Ok(inside(engine, range, place))
}

type Edge = (NodeId, usize);

fn from_start(engine: &mut Engine, range: ObjectRef) -> Done<(NodeId, Option<NodeId>)> {
    let start = edge(engine, range, START);
    open_at(engine, start)
}

fn edge(engine: &mut Engine, range: ObjectRef, which: usize) -> Edge {
    let id = wrapped(engine, inside(engine, range, which)).unwrap_or(Document::ROOT);
    let at = match inside(engine, range, which + 1) {
        Value::Number(at) => numbers::to_usize(at),
        _ => 0,
    };
    (id, at.min(most_in(document(engine), id)))
}

fn put_edge(engine: &mut Engine, range: ObjectRef, which: usize, (id, at): Edge) {
    let node = wrap(engine, id);
    set_inside(engine, range, which, node);
    set_inside(engine, range, which + 1, super::count(at));
}

fn most_in(document: &Document, id: NodeId) -> usize {
    super::text::data_of(document, id).map_or_else(
        || document.children(id).count(),
        |text| text.encode_utf16().count(),
    )
}

fn is_after(document: &Document, one: Edge, two: Edge) -> bool {
    if one.0 == two.0 {
        return one.1 > two.1;
    }
    let child_place = |outer: NodeId, inner: NodeId| {
        let child = document
            .up(inner)
            .take_while(|at| *at != outer)
            .last()
            .unwrap_or(inner);
        document.children(outer).position(|at| at == child)
    };
    if document.is_within(two.0, one.0) {
        return child_place(one.0, two.0).is_some_and(|place| one.1 > place);
    }
    if document.is_within(one.0, two.0) {
        return child_place(two.0, one.0).is_some_and(|place| place >= two.1);
    }
    nodes::order(document, one.0, two.0).is_gt()
}

fn compared(document: &Document, one: Edge, two: Edge) -> f64 {
    if one == two {
        0.0
    } else if is_after(document, one, two) {
        1.0
    } else {
        -1.0
    }
}

fn point_in(engine: &mut Engine, call: &Call) -> Done<Option<f64>> {
    let range = this_held(engine, call, Sort::Range)?;
    let id = node_argument(engine, call, 0)?;
    let at = engine.argument(call, 1);
    let at = numbers::to_u32(engine.to_number(at)?) as usize;
    let (start, end) = (edge(engine, range, START), edge(engine, range, END));
    let held = document(engine);
    if held.root_of(id) != held.root_of(start.0) {
        return Ok(None);
    }
    if at > most_in(held, id) {
        return Err(fail(engine, "IndexSizeError", "The offset is past the end"));
    }
    let point = (id, at);
    Ok(Some(if is_after(held, start, point) {
        -1.0
    } else if is_after(held, point, end) {
        1.0
    } else {
        0.0
    }))
}

fn place_edge(engine: &mut Engine, range: ObjectRef, which: usize, place: Edge) {
    put_edge(engine, range, which, place);
    let (start, end) = (edge(engine, range, START), edge(engine, range, END));
    let held = document(engine);
    if held.root_of(start.0) != held.root_of(end.0) || is_after(held, start, end) {
        put_edge(
            engine,
            range,
            if which == START { END } else { START },
            place,
        );
    }
}

fn set_edge(engine: &mut Engine, call: &Call, which: usize) -> Done<Value> {
    let range = this_held(engine, call, Sort::Range)?;
    let id = node_argument(engine, call, 0)?;
    let at = engine.argument(call, 1);
    let at = numbers::to_u32(engine.to_number(at)?) as usize;
    if at > most_in(document(engine), id) {
        return Err(fail(engine, "IndexSizeError", "The offset is past the end"));
    }
    place_edge(engine, range, which, (id, at));
    Ok(Value::Undefined)
}

fn set_beside(engine: &mut Engine, call: &Call, which: usize, more: usize) -> Done<Value> {
    let range = this_held(engine, call, Sort::Range)?;
    let id = node_argument(engine, call, 0)?;
    let held = document(engine);
    let Some(parent) = held.parent(id) else {
        return Err(fail(
            engine,
            "InvalidNodeTypeError",
            "The node has no parent",
        ));
    };
    let place = held.children(parent).position(|at| at == id).unwrap_or(0);
    place_edge(engine, range, which, (parent, place + more));
    Ok(Value::Undefined)
}

fn text_in(engine: &mut Engine, range: ObjectRef) -> String {
    let (start, end) = (edge(engine, range, START), edge(engine, range, END));
    let held = document(engine);
    let root = held.root_of(start.0);
    let mut out: Vec<u16> = Vec::new();
    for id in core::iter::once(root).chain(held.descendants(root)) {
        let Content::Text(text) = &held.node(id).content else {
            continue;
        };
        let units: Vec<u16> = text.encode_utf16().collect();
        let from = if id == start.0 {
            start.1
        } else if is_after(held, start, (id, 0)) {
            continue;
        } else {
            0
        };
        let to = if id == end.0 { end.1 } else { units.len() };
        if id != end.0 && is_after(held, (id, 0), end) {
            break;
        }
        out.extend(units.get(from..to).unwrap_or_default());
    }
    String::from_utf16_lossy(&out)
}

fn open_at(engine: &mut Engine, (id, at): Edge) -> Done<(NodeId, Option<NodeId>)> {
    let Some(text) = super::text::data_of(document(engine), id).map(String::from) else {
        let before = document(engine).children(id).nth(at);
        return Ok((id, before));
    };
    let Some(parent) = document(engine).parent(id) else {
        return Err(fail(
            engine,
            "HierarchyRequestError",
            "The text has no parent",
        ));
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    if at == 0 {
        return Ok((parent, Some(id)));
    }
    let next = document(engine).node(id).next;
    if at >= units.len() {
        return Ok((parent, next));
    }
    let rest = String::from_utf16_lossy(&units[at..]);
    let first = String::from_utf16_lossy(&units[..at]);
    let new = create(engine, Content::Text(rest));
    super::text::replace(engine, id, &first);
    nodes::put(engine, parent, new, next)?;
    Ok((parent, Some(new)))
}

fn take_out(engine: &mut Engine, call: &Call, removes: bool, keeps: bool) -> Done<Value> {
    let range = this_held(engine, call, Sort::Range)?;
    let (start, end) = (edge(engine, range, START), edge(engine, range, END));
    let fragment = create(engine, Content::Fragment);
    let held = document(engine);
    let common = held.up(start.0).find(|at| held.is_within(end.0, *at));
    if start != end
        && let Some(common) = common
    {
        let is_text = super::text::data_of(held, common).is_some();
        let children: Vec<NodeId> = if is_text {
            Vec::from([common])
        } else {
            held.children(common).collect()
        };
        for child in children {
            if let Some(part) = cut(engine, child, start, end, removes)?
                && keeps
            {
                document(engine).append(fragment, part);
            }
        }
        if removes {
            put_edge(engine, range, END, start);
        }
    }
    Ok(wrap(engine, fragment))
}

fn cut(
    engine: &mut Engine,
    id: NodeId,
    start: Edge,
    end: Edge,
    removes: bool,
) -> Done<Option<NodeId>> {
    let held = document(engine);
    let most = most_in(held, id);
    if let Some(text) = super::text::data_of(held, id).map(String::from) {
        let from = if id == start.0 { start.1 } else { 0 };
        let to = if id == end.0 { end.1 } else { most };
        let is_outside = id != start.0 && is_after(held, start, (id, 0))
            || id != end.0 && is_after(held, (id, 0), end)
            || from >= to;
        if is_outside {
            return Ok(None);
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let part = String::from_utf16_lossy(&units[from..to]);
        let copy = nodes::copy(engine, id, false);
        super::text::replace(engine, copy, &part);
        if removes {
            if from == 0 && to == most && id != start.0 && id != end.0 {
                nodes::remove(engine, id);
            } else {
                let mut rest = units[..from].to_vec();
                rest.extend(&units[to..]);
                super::text::replace(engine, id, &String::from_utf16_lossy(&rest));
            }
        }
        return Ok(Some(copy));
    }
    let holds_edge = held.is_within(start.0, id) || held.is_within(end.0, id);
    if !holds_edge {
        let Some(parent) = held.parent(id) else {
            return Ok(None);
        };
        let place = held.children(parent).position(|at| at == id).unwrap_or(0);
        let is_inside =
            !is_after(held, start, (parent, place)) && !is_after(held, (parent, place + 1), end);
        if !is_inside {
            return Ok(None);
        }
        if removes {
            nodes::remove(engine, id);
            return Ok(Some(id));
        }
        return Ok(Some(nodes::copy(engine, id, true)));
    }
    let copy = nodes::copy(engine, id, false);
    let children: Vec<NodeId> = document(engine).children(id).collect();
    for child in children {
        if let Some(part) = cut(engine, child, start, end, removes)? {
            document(engine).append(copy, part);
        }
    }
    Ok(Some(copy))
}

pub fn new_range(engine: &mut Engine) -> Value {
    let root = wrap(engine, Document::ROOT);
    let zero = Value::Number(0.0);
    Value::Object(held(
        engine,
        Sort::Range,
        Vec::from([root, zero, root, zero]),
    ))
}

fn walker(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Value> {
    node_argument(engine, call, 0)?;
    let root = engine.argument(call, 0);
    let shown = match engine.argument(call, 1) {
        Value::Undefined => f64::from(u32::MAX),
        value => numbers::to_u32(engine.to_number(value)?).into(),
    };
    let filter = match engine.argument(call, 2) {
        Value::Undefined => Value::Null,
        filter => filter,
    };
    let values = Vec::from([
        root,
        Value::Number(shown),
        filter,
        root,
        Value::Bool(true),
        Value::Bool(false),
    ]);
    Ok(Value::Object(held(engine, sort, values)))
}

fn write(engine: &mut Engine, call: &Call, end: &str) -> Done<Value> {
    let mut text = String::new();
    for value in engine.arguments(call, 0) {
        text.push_str(&text_of(engine, value)?);
    }
    text.push_str(end);
    stage::write(engine, &text)?;
    Ok(Value::Undefined)
}

fn check_name(engine: &mut Engine, name: &str) -> Done<()> {
    let starts = |letter: char| {
        letter.is_ascii_alphabetic() || letter == '_' || letter == ':' || !letter.is_ascii()
    };
    let is_wrong =
        |letter: char| matches!(letter, '\0' | '\t' | '\n' | '\x0C' | '\r' | ' ' | '/' | '>');
    if !name.starts_with(starts) || name.contains(is_wrong) {
        return Err(fail(engine, "InvalidCharacterError", "This is not a name"));
    }
    Ok(())
}

#[expect(clippy::unnecessary_wraps)]
fn address(engine: &mut Engine) -> Done<Value> {
    let address = world(engine).address.clone();
    Ok(string(engine, &address))
}

pub fn top(document: &Document, id: NodeId) -> Option<NodeId> {
    document
        .children(id)
        .find(|at| document.element(*at).is_some())
}

fn child_named(document: &Document, id: NodeId, names: &[&str]) -> Option<NodeId> {
    document.children(id).find(|at| {
        document
            .element(*at)
            .is_some_and(|element| names.iter().any(|name| element.is(name)))
    })
}

pub fn body(engine: &mut Engine) -> Option<NodeId> {
    let held = document(engine);
    child_named(held, top(held, Document::ROOT)?, &["body", "frameset"])
}

fn part(engine: &mut Engine, call: &Call, names: &[&str]) -> Done<Value> {
    nodes::near(engine, call, |d, id| child_named(d, top(d, id)?, names))
}

fn title_of(document: &Document, id: NodeId) -> Option<NodeId> {
    document.descendants(id).find(|id| {
        document
            .element(*id)
            .is_some_and(|element| element.is("title"))
    })
}

fn tagged(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let id = this_node(engine, call)?;
    let made = collections::live(engine, Sort::HTMLCollection, id, Filter::Tag, name);
    Ok(Value::Object(made))
}

fn listed(engine: &mut Engine, call: &Call, filter: Filter) -> Done<Value> {
    let id = this_node(engine, call)?;
    let made = collections::live(engine, Sort::HTMLCollection, id, filter, "");
    Ok(Value::Object(made))
}

pub fn parsed(engine: &mut Engine, text: &str) -> NodeId {
    let new = html::parse(text, false);
    engine.heap.count(text.len() * 2);
    let id = create(engine, Content::Document);
    let World {
        page,
        pages,
        done_scripts,
        ..
    } = world(engine);
    pages.insert(id);
    page.document
        .take_in(&new, Document::ROOT, id, done_scripts);
    id
}

pub fn construct(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Value> {
    let text = match engine.argument(call, 0) {
        Value::Undefined => String::new(),
        value => text_of(engine, value)?,
    };
    let content = match sort {
        Sort::Text => Content::Text(text),
        Sort::Comment => Content::Comment(text),
        Sort::Document => Content::Document,
        _ => Content::Fragment,
    };
    let id = create(engine, content);
    Ok(wrap(engine, id))
}

pub fn new_exception(engine: &mut Engine, call: &Call) -> Done<Value> {
    let text = match engine.argument(call, 0) {
        Value::Undefined => String::new(),
        value => text_of(engine, value)?,
    };
    let name = match engine.argument(call, 1) {
        Value::Undefined => "Error".into(),
        Value::Object(options) => {
            let name = super::option(engine, Value::Object(options), "name")?;
            text_of(engine, name)?
        }
        value => text_of(engine, value)?,
    };
    match fail(engine, &name, &text) {
        choscormobile_script::Thrown::Value(value) => Ok(value),
        thrown => Err(thrown),
    }
}
