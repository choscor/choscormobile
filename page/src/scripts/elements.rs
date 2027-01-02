use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::Value;
use choscormobile_script::{Call, Done, Engine, Native, method};

use super::classes::Sort;
use super::collections::{self, Filter};
use super::{
    Action, Key, World, bool_argument, create, document, events, fail, held, inside, markup,
    maybe_string, maybe_wrap, named, nodes, observers, page, same_object, stage, string,
    text_argument, text_of, this_held, this_node, world, wrap, wrapped,
};
use crate::css::selectors::{List, Matcher, Reader};
use crate::css::tokens::Cursor;
use crate::dom::{Attribute, AttributeSpace, Content, Document, Element, NodeId, Space};

pub const HTML_ADDRESS: &str = "http://www.w3.org/1999/xhtml";
const SVG_ADDRESS: &str = "http://www.w3.org/2000/svg";
const MATH_ADDRESS: &str = "http://www.w3.org/1998/Math/MathML";

pub static ELEMENT: &[Native] = &[
    method("get tagName", 0, |e, c| {
        let id = this_node(e, c)?;
        let name = nodes::name_of(document(e), id);
        Ok(string(e, &name))
    }),
    method("get localName", 0, |e, c| {
        let id = this_node(e, c)?;
        let name = this_element(e, id).name.clone();
        let local = name.rsplit(':').next().unwrap_or(&name);
        Ok(string(e, local))
    }),
    method("get prefix", 0, |e, c| {
        let id = this_node(e, c)?;
        let name = this_element(e, id).name.clone();
        let prefix = name.split_once(':').map(|(prefix, _)| prefix);
        Ok(maybe_string(e, prefix))
    }),
    method("get namespaceURI", 0, |e, c| {
        let id = this_node(e, c)?;
        let space = address_of(this_element(e, id).space);
        Ok(string(e, space))
    }),
    method("get classList", 0, |e, c| tokens(e, c, "class")),
    method("get part", 0, |e, c| {
        this_node(e, c)?;
        let name = string(e, "part");
        Ok(Value::Object(collections::tokens(e, c.this, name)))
    }),
    method("set part", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        set(e, id, "part", Some(&text))?;
        Ok(Value::Undefined)
    }),
    method("set classList", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        set(e, id, "class", Some(&text))?;
        Ok(Value::Undefined)
    }),
    method("get attributes", 0, |e, c| {
        let Value::Object(own) = c.this else {
            return Ok(Value::Null);
        };
        this_node(e, c)?;
        Ok(same_object(e, own, Key::Attributes, |e| {
            named(e, Sort::NamedNodeMap, Vec::from([c.this]))
        }))
    }),
    method("hasAttributes", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(Value::Bool(!this_element(e, id).attributes.is_empty()))
    }),
    method("getAttributeNames", 0, |e, c| {
        let id = this_node(e, c)?;
        let attributes = this_element(e, id).attributes.clone();
        let names = attributes.iter().map(|held| string(e, &full_name(held)));
        let names = names.collect();
        Ok(e.array(names))
    }),
    method("getAttribute", 1, |e, c| {
        let (id, name) = name_argument(e, c, 0)?;
        let value = attribute(e, id, &name);
        Ok(maybe_string(e, value.as_deref()))
    }),
    method("getAttributeNS", 2, |e, c| {
        let (id, place) = spaced(e, c)?;
        let value = place.map(|place| Rc::clone(&this_element(e, id).attributes[place].value));
        Ok(maybe_string(e, value.as_deref()))
    }),
    method("setAttribute", 2, |e, c| {
        let (id, name) = name_argument(e, c, 0)?;
        let value = text_argument(e, c, 1)?;
        check_name(e, &name)?;
        set(e, id, &name, Some(&value))?;
        Ok(Value::Undefined)
    }),
    method("setAttributeNS", 3, |e, c| {
        let id = this_node(e, c)?;
        let space = e.argument(c, 0);
        let name = text_argument(e, c, 1)?;
        let value = text_argument(e, c, 2)?;
        check_name(e, &name)?;
        let space = if space.is_nothing() {
            String::new()
        } else {
            text_of(e, space)?
        };
        if name.contains(':') && space.is_empty() {
            return Err(fail(e, "NamespaceError", "A prefix needs a namespace"));
        }
        let local = name.rsplit(':').next().unwrap_or(&name);
        let space = attribute_space(&space);
        if space == AttributeSpace::None {
            set(e, id, &name, Some(&value))?;
        } else {
            change(e, id, space, local, Some(&value))?;
        }
        Ok(Value::Undefined)
    }),
    method("removeAttribute", 1, |e, c| {
        let (id, name) = name_argument(e, c, 0)?;
        set(e, id, &name, None)?;
        Ok(Value::Undefined)
    }),
    method("removeAttributeNS", 2, |e, c| {
        let (id, place) = spaced(e, c)?;
        if let Some(place) = place {
            let held = this_element(e, id).attributes[place].clone();
            change(e, id, held.space, &held.name, None)?;
        }
        Ok(Value::Undefined)
    }),
    method("hasAttribute", 1, |e, c| {
        let (id, name) = name_argument(e, c, 0)?;
        Ok(Value::Bool(attribute(e, id, &name).is_some()))
    }),
    method("hasAttributeNS", 2, |e, c| {
        let (_, place) = spaced(e, c)?;
        Ok(Value::Bool(place.is_some()))
    }),
    method("toggleAttribute", 1, |e, c| {
        let (id, name) = name_argument(e, c, 0)?;
        check_name(e, &name)?;
        let is_there = attribute(e, id, &name).is_some();
        let is_wanted = if e.argument(c, 1) == Value::Undefined {
            !is_there
        } else {
            bool_argument(e, c, 1)
        };
        if is_there != is_wanted {
            set(e, id, &name, is_wanted.then_some(""))?;
        }
        Ok(Value::Bool(is_wanted))
    }),
    method("getAttributeNode", 1, |e, c| {
        let (id, name) = name_argument(e, c, 0)?;
        let attributes = &this_element(e, id).attributes;
        let place = attributes.iter().position(|held| *full_name(held) == *name);
        Ok(place.map_or(Value::Null, |place| attribute_object(e, id, place)))
    }),
    method("setAttributeNode", 1, |e, c| {
        let id = this_node(e, c)?;
        let given = e.argument(c, 0);
        let Some(given) = given.object().filter(|_| is_attribute(e, given)) else {
            return Err(e.wrong("The argument is not an Attr"));
        };
        let (name, value) = (inside(e, given, 1), inside(e, given, 2));
        let (name, value) = (text_of(e, name)?, text_of(e, value)?);
        set(e, id, &name, Some(&value))?;
        super::set_inside(e, given, 0, c.this);
        Ok(Value::Null)
    }),
    method("removeAttributeNode", 1, |e, c| {
        let id = this_node(e, c)?;
        let given = e.argument(c, 0);
        let Some(object) = given.object().filter(|_| is_attribute(e, given)) else {
            return Err(e.wrong("The argument is not an Attr"));
        };
        let name = inside(e, object, 1);
        let name = text_of(e, name)?;
        set(e, id, &name, None)?;
        Ok(given)
    }),
    method("matches", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        let list = selectors(e, &text)?;
        Ok(Value::Bool(matches(e, &list, id, id)))
    }),
    method("webkitMatchesSelector", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        let list = selectors(e, &text)?;
        Ok(Value::Bool(matches(e, &list, id, id)))
    }),
    method("closest", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        let list = selectors(e, &text)?;
        let up: Vec<NodeId> = document(e).up(id).collect();
        let found = up.into_iter().find(|at| matches(e, &list, *at, id));
        Ok(maybe_wrap(e, found))
    }),
    method("getElementsByTagName", 1, by_tag),
    method("getElementsByTagNameNS", 2, by_tag_in_space),
    method("getElementsByClassName", 1, by_class),
    method("get innerHTML", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = markup::inner(document(e), id);
        Ok(string(e, &text))
    }),
    method("set innerHTML", 1, |e, c| {
        let id = this_node(e, c)?;
        let value = e.argument(c, 0);
        let text = if value == Value::Null {
            String::new()
        } else {
            text_of(e, value)?
        };
        let fragment = markup::fragment(e, id, &text, false);
        let target = this_element(e, id).contents.unwrap_or(id);
        nodes::clear(e, target);
        nodes::put(e, target, fragment, None)?;
        Ok(Value::Undefined)
    }),
    method("get outerHTML", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = markup::outer(document(e), id);
        Ok(string(e, &text))
    }),
    method("set outerHTML", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        let Some(parent) = document(e).parent(id) else {
            return Ok(Value::Undefined);
        };
        let fragment = markup::fragment(e, parent, &text, false);
        let next = document(e).node(id).next;
        nodes::remove(e, id);
        nodes::put(e, parent, fragment, next)?;
        Ok(Value::Undefined)
    }),
    method("getHTML", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = markup::inner(document(e), id);
        Ok(string(e, &text))
    }),
    method("setHTMLUnsafe", 1, super::shadows::by_text),
    method("insertAdjacentHTML", 2, |e, c| {
        let id = this_node(e, c)?;
        let (place, text) = (text_argument(e, c, 0)?, text_argument(e, c, 1)?);
        let is_outside = matches!(
            place.to_ascii_lowercase().as_str(),
            "beforebegin" | "afterend"
        );
        let context = if is_outside {
            document(e).parent(id)
        } else {
            Some(id)
        };
        let is_open = context.is_some_and(|context| document(e).element(context).is_some());
        let Some(context) = context.filter(|_| is_open) else {
            return Err(fail(
                e,
                "NoModificationAllowedError",
                "The element has no parent",
            ));
        };
        let fragment = markup::fragment(e, context, &text, false);
        insert_at(e, id, &place, fragment)?;
        Ok(Value::Undefined)
    }),
    method("insertAdjacentElement", 2, |e, c| {
        let id = this_node(e, c)?;
        let place = text_argument(e, c, 0)?;
        let node = super::node_argument(e, c, 1)?;
        let is_done = insert_at(e, id, &place, node)?;
        Ok(if is_done {
            e.argument(c, 1)
        } else {
            Value::Null
        })
    }),
    method("insertAdjacentText", 2, |e, c| {
        let id = this_node(e, c)?;
        let (place, text) = (text_argument(e, c, 0)?, text_argument(e, c, 1)?);
        let node = create(e, Content::Text(text));
        insert_at(e, id, &place, node)?;
        Ok(Value::Undefined)
    }),
    method("setPointerCapture", 1, |_, _| Ok(Value::Undefined)),
    method("releasePointerCapture", 1, |_, _| Ok(Value::Undefined)),
    method("hasPointerCapture", 1, |_, _| Ok(Value::Bool(false))),
    method("getAnimations", 0, |e, _| Ok(e.array(Vec::new()))),
];

fn switch(engine: &mut Engine, call: &Call, name: &str, off: &str) -> Done<Value> {
    let id = this_node(engine, call)?;
    let given = attribute(engine, id, name);
    let is_off = given.is_some_and(|given| given.eq_ignore_ascii_case(off));
    Ok(Value::Bool(!is_off))
}

fn set_switch(engine: &mut Engine, call: &Call, name: &str, words: [&str; 2]) -> Done<Value> {
    let id = this_node(engine, call)?;
    let is_on = bool_argument(engine, call, 0);
    set(engine, id, name, Some(words[usize::from(!is_on)]))?;
    Ok(Value::Undefined)
}

pub static HTML: &[Native] = &[
    method("attachInternals", 0, super::customs::attach_internals),
    method("get spellcheck", 0, |e, c| {
        switch(e, c, "spellcheck", "false")
    }),
    method("set spellcheck", 1, |e, c| {
        set_switch(e, c, "spellcheck", ["true", "false"])
    }),
    method("get autocorrect", 0, |e, c| {
        switch(e, c, "autocorrect", "off")
    }),
    method("set autocorrect", 1, |e, c| {
        set_switch(e, c, "autocorrect", ["on", "off"])
    }),
    method("get writingSuggestions", 0, |e, c| {
        let Value::Bool(is_on) = switch(e, c, "writingsuggestions", "false")? else {
            return Ok(Value::Undefined);
        };
        Ok(string(e, if is_on { "true" } else { "false" }))
    }),
    method("set writingSuggestions", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        set(e, id, "writingsuggestions", Some(&text))?;
        Ok(Value::Undefined)
    }),
    method("get style", 0, super::styles::of_element),
    method("set style", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        set(e, id, "style", Some(&text))?;
        Ok(Value::Undefined)
    }),
    method("get dataset", 0, dataset),
    method("get dir", 0, |e, c| {
        let id = this_node(e, c)?;
        let value = attribute(e, id, "dir").unwrap_or_default();
        let value = value.to_ascii_lowercase();
        let known = ["ltr", "rtl", "auto"].contains(&value.as_str());
        Ok(string(e, if known { &value } else { "" }))
    }),
    method("set dir", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        set(e, id, "dir", Some(&text))?;
        Ok(Value::Undefined)
    }),
    method("get tabIndex", 0, |e, c| {
        let id = this_node(e, c)?;
        let given = attribute(e, id, "tabindex").and_then(|text| text.trim().parse::<i32>().ok());
        let element = this_element(e, id);
        let is_live = ["button", "input", "select", "textarea", "iframe"]
            .iter()
            .any(|name| element.is(name))
            || element.is("a") && element.attribute("href").is_some();
        let other = if is_live { 0 } else { -1 };
        Ok(Value::Number(given.unwrap_or(other).into()))
    }),
    method("set tabIndex", 1, |e, c| {
        let id = this_node(e, c)?;
        let value = super::number_argument(e, c, 0)?;
        let text = format!("{}", choscormobile_script::numbers::to_i32(value));
        set(e, id, "tabindex", Some(&text))?;
        Ok(Value::Undefined)
    }),
    method("get draggable", 0, |e, c| {
        let id = this_node(e, c)?;
        let value = attribute(e, id, "draggable");
        Ok(Value::Bool(value.as_deref() == Some("true")))
    }),
    method("set draggable", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = if bool_argument(e, c, 0) {
            "true"
        } else {
            "false"
        };
        set(e, id, "draggable", Some(text))?;
        Ok(Value::Undefined)
    }),
    method("get contentEditable", 0, |e, c| {
        let id = this_node(e, c)?;
        let value = attribute(e, id, "contenteditable").map(|text| text.to_ascii_lowercase());
        let text = match value.as_deref() {
            Some("" | "true") => "true",
            Some("false") => "false",
            Some("plaintext-only") => "plaintext-only",
            _ => "inherit",
        };
        Ok(string(e, text))
    }),
    method("set contentEditable", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        let text = (text != "inherit").then_some(text.as_str());
        set(e, id, "contenteditable", text)?;
        Ok(Value::Undefined)
    }),
    method("get isContentEditable", 0, |e, c| {
        let id = this_node(e, c)?;
        let document = document(e);
        let found = document.up(id).find_map(|at| {
            let value = document.element(at)?.attribute("contenteditable")?;
            Some(!value.eq_ignore_ascii_case("false"))
        });
        Ok(Value::Bool(found.unwrap_or(false)))
    }),
    method("get innerText", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = super::places::shown_text(e, id);
        Ok(string(e, &text))
    }),
    method("set innerText", 1, |e, c| {
        let id = this_node(e, c)?;
        let value = e.argument(c, 0);
        let text = if value == Value::Null {
            String::new()
        } else {
            text_of(e, value)?
        };
        let text = text.replace("\r\n", "\n");
        nodes::clear(e, id);
        for (place, line) in text.split(['\n', '\r']).enumerate() {
            if place > 0 {
                let line = make(e, "br", Space::Html);
                nodes::put(e, id, line, None)?;
            }
            if !line.is_empty() {
                let line = create(e, Content::Text(line.into()));
                nodes::put(e, id, line, None)?;
            }
        }
        Ok(Value::Undefined)
    }),
    method("get outerText", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = super::places::shown_text(e, id);
        Ok(string(e, &text))
    }),
    method("click", 0, |e, c| {
        let id = this_node(e, c)?;
        super::forms::click_by_script(e, id)?;
        Ok(Value::Undefined)
    }),
    method("focus", 0, focus),
    method("blur", 0, blur),
    method("showPopover", 0, |_, _| Ok(Value::Undefined)),
    method("hidePopover", 0, |_, _| Ok(Value::Undefined)),
    method("togglePopover", 0, |_, _| Ok(Value::Bool(false))),
];

pub static SVG: &[Native] = &[
    method("get style", 0, super::styles::of_element),
    method("get dataset", 0, dataset),
    method("focus", 0, focus),
    method("blur", 0, blur),
    method("get ownerSVGElement", 0, |e, c| {
        nodes::near(e, c, |d, id| {
            d.up(id).skip(1).find(|at| {
                d.element(*at)
                    .is_some_and(|element| element.space == Space::Svg && &*element.name == "svg")
            })
        })
    }),
    method("getBBox", 0, super::places::box_of),
];

pub static TEXT: &[Native] = &[
    method("get text", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = document(e).text(id);
        Ok(string(e, &text))
    }),
    method("set text", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        nodes::replace_with_text(e, id, &text)?;
        Ok(Value::Undefined)
    }),
];

pub static REL: &[Native] = &[method("get relList", 0, |e, c| {
    let id = this_node(e, c)?;
    let node = wrap(e, id);
    let name = string(e, "rel");
    let list = collections::tokens(e, node, name);
    Ok(Value::Object(list))
})];

pub static MEDIA: &[Native] = &[
    method("play", 0, |e, _| {
        let promise = e.new_promise();
        let problem = fail(e, "NotSupportedError", "This browser can't play this");
        if let choscormobile_script::Thrown::Value(problem) = problem {
            e.reject(promise, problem);
        }
        Ok(Value::Object(promise))
    }),
    method("pause", 0, |_, _| Ok(Value::Undefined)),
    method("load", 0, |_, _| Ok(Value::Undefined)),
    method("canPlayType", 1, |e, _| Ok(string(e, ""))),
    method("get paused", 0, |_, _| Ok(Value::Bool(true))),
    method("get ended", 0, |_, _| Ok(Value::Bool(false))),
    method("get readyState", 0, |_, _| Ok(Value::Number(0.0))),
    method("get networkState", 0, |_, _| Ok(Value::Number(3.0))),
    method("get currentTime", 0, |_, _| Ok(Value::Number(0.0))),
    method("set currentTime", 1, |_, _| Ok(Value::Undefined)),
    method("get duration", 0, |_, _| Ok(Value::Number(f64::NAN))),
    method("get volume", 0, |_, _| Ok(Value::Number(1.0))),
    method("set volume", 1, |_, _| Ok(Value::Undefined)),
    method("get muted", 0, |_, _| Ok(Value::Bool(false))),
    method("set muted", 1, |_, _| Ok(Value::Undefined)),
    method("get error", 0, |_, _| Ok(Value::Null)),
];

pub static DIALOG: &[Native] = &[
    method("show", 0, |e, c| {
        let id = this_node(e, c)?;
        set(e, id, "open", Some(""))?;
        Ok(Value::Undefined)
    }),
    method("showModal", 0, |e, c| {
        let id = this_node(e, c)?;
        if attribute(e, id, "open").is_some() {
            return Err(fail(e, "InvalidStateError", "The dialog is already open"));
        }
        if !nodes::is_connected(document(e), id) {
            return Err(fail(
                e,
                "InvalidStateError",
                "The dialog is not in a document",
            ));
        }
        set(e, id, "open", Some(""))?;
        page(e).situation.modal.push(id);
        Ok(Value::Undefined)
    }),
    method("close", 0, |e, c| {
        let id = this_node(e, c)?;
        if c.count > 0 {
            let value = text_argument(e, c, 0)?;
            set_returned(e, c, &value);
        }
        close_dialog(e, id)?;
        Ok(Value::Undefined)
    }),
    method("get returnValue", 0, |e, c| {
        let Value::Object(own) = c.this else {
            return Ok(Value::Undefined);
        };
        let empty = string(e, "");
        Ok(super::slot(e, own, Key::Returned).unwrap_or(empty))
    }),
    method("set returnValue", 1, |e, c| {
        let value = text_argument(e, c, 0)?;
        set_returned(e, c, &value);
        Ok(Value::Undefined)
    }),
];

pub static SCRIPT_KINDS: &[Native] = &[method("supports", 1, |e, c| {
    let kind = text_argument(e, c, 0)?;
    Ok(Value::Bool(matches!(kind.as_str(), "classic" | "module")))
})];

pub static SCRIPT: &[Native] = &[
    method("get async", 0, |e, c| {
        let id = this_node(e, c)?;
        let is_forced = !world(e).ordered_scripts.contains(&id);
        let is_made = world(e).made_scripts.contains(&id);
        let is_async = attribute(e, id, "async").is_some() || is_made && is_forced;
        Ok(Value::Bool(is_async))
    }),
    method("set async", 1, |e, c| {
        let id = this_node(e, c)?;
        let is_async = bool_argument(e, c, 0);
        if !is_async {
            world(e).ordered_scripts.insert(id);
        }
        set(e, id, "async", is_async.then_some(""))?;
        Ok(Value::Undefined)
    }),
];

pub static TEMPLATE: &[Native] = &[method("get content", 0, |e, c| {
    let id = this_node(e, c)?;
    let contents = this_element(e, id).contents;
    Ok(maybe_wrap(e, contents))
})];

pub static ATTRIBUTE: &[Native] = &[
    method("get name", 0, |e, c| attribute_part(e, c, 1)),
    method("get nodeName", 0, |e, c| attribute_part(e, c, 1)),
    method("get localName", 0, |e, c| attribute_part(e, c, 1)),
    method("get value", 0, attribute_value),
    method("get nodeValue", 0, attribute_value),
    method("get textContent", 0, attribute_value),
    method("set value", 1, |e, c| {
        let object = this_held(e, c, Sort::Attr)?;
        let text = text_argument(e, c, 0)?;
        let value = string(e, &text);
        super::set_inside(e, object, 2, value);
        let (owner, name) = (inside(e, object, 0), inside(e, object, 1));
        if let Some(id) = wrapped(e, owner) {
            let name = text_of(e, name)?;
            set(e, id, &name, Some(&text))?;
        }
        Ok(Value::Undefined)
    }),
    method("get specified", 0, |_, _| Ok(Value::Bool(true))),
    method("get nodeType", 0, |_, _| Ok(Value::Number(2.0))),
    method("get namespaceURI", 0, |_, _| Ok(Value::Null)),
    method("get prefix", 0, |_, _| Ok(Value::Null)),
    method("get ownerElement", 0, |e, c| attribute_part(e, c, 0)),
];

pub static ATTRIBUTES: &[Native] = &[
    method("get length", 0, |e, c| {
        let (_, id) = map_owner(e, c)?;
        Ok(super::count(this_element(e, id).attributes.len()))
    }),
    method("item", 1, |e, c| {
        let (_, id) = map_owner(e, c)?;
        let place = super::number_argument(e, c, 0)?;
        let place = choscormobile_script::numbers::to_usize(place);
        let has_it = place < this_element(e, id).attributes.len();
        Ok(if has_it {
            attribute_object(e, id, place)
        } else {
            Value::Null
        })
    }),
    method("getNamedItem", 1, |e, c| {
        let (_, id) = map_owner(e, c)?;
        let name = text_argument(e, c, 0)?;
        let attributes = &this_element(e, id).attributes;
        let place = attributes.iter().position(|held| *full_name(held) == *name);
        Ok(place.map_or(Value::Null, |place| attribute_object(e, id, place)))
    }),
    method("removeNamedItem", 1, |e, c| {
        let (_, id) = map_owner(e, c)?;
        let name = text_argument(e, c, 0)?;
        if attribute(e, id, &name).is_none() {
            return Err(fail(e, "NotFoundError", "There is no such attribute"));
        }
        set(e, id, &name, None)?;
        Ok(Value::Undefined)
    }),
    method("[Symbol.iterator]", 0, |e, c| {
        let (_, id) = map_owner(e, c)?;
        let count = this_element(e, id).attributes.len();
        let all = (0..count).map(|place| attribute_object(e, id, place));
        let all = all.collect();
        let all = e.array(all);
        e.invoke(all, "values", &[])
    }),
];

fn map_owner(engine: &mut Engine, call: &Call) -> Done<(Value, NodeId)> {
    let map = this_held(engine, call, Sort::NamedNodeMap)?;
    let owner = inside(engine, map, 0);
    match wrapped(engine, owner) {
        Some(id) => Ok((owner, id)),
        None => Err(engine.wrong("Illegal invocation")),
    }
}

fn is_attribute(engine: &Engine, value: Value) -> bool {
    value
        .object()
        .is_some_and(|object| super::sort_of(engine, object) == Some(Sort::Attr))
}

pub fn attribute_object(engine: &mut Engine, id: NodeId, place: usize) -> Value {
    let attribute = this_element(engine, id).attributes[place].clone();
    let owner = wrap(engine, id);
    let name = string(engine, &full_name(&attribute));
    let value = string(engine, &attribute.value);
    Value::Object(held(engine, Sort::Attr, Vec::from([owner, name, value])))
}

fn attribute_part(engine: &mut Engine, call: &Call, place: usize) -> Done<Value> {
    let object = this_held(engine, call, Sort::Attr)?;
    Ok(inside(engine, object, place))
}

fn attribute_value(engine: &mut Engine, call: &Call) -> Done<Value> {
    let object = this_held(engine, call, Sort::Attr)?;
    let (owner, name) = (inside(engine, object, 0), inside(engine, object, 1));
    if let Some(id) = wrapped(engine, owner) {
        let name = text_of(engine, name)?;
        if let Some(value) = attribute(engine, id, &name) {
            return Ok(string(engine, &value));
        }
    }
    Ok(inside(engine, object, 2))
}

fn set_returned(engine: &mut Engine, call: &Call, text: &str) {
    if let Value::Object(own) = call.this {
        let value = string(engine, text);
        super::set_slot(engine, own, Key::Returned, value);
    }
}

pub fn close_dialog(engine: &mut Engine, id: NodeId) -> Done<()> {
    if attribute(engine, id, "open").is_none() {
        return Ok(());
    }
    set(engine, id, "open", None)?;
    page(engine).situation.modal.retain(|known| *known != id);
    super::timers::later(engine, id, "close");
    Ok(())
}

fn focus(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_node(engine, call)?;
    let held = document(engine);
    let delegated = held.shadow_of(id).filter(|root| {
        let shadow = held.shadows.get(root);
        shadow.is_some_and(|shadow| shadow.delegates_focus)
    });
    let inner = match delegated {
        Some(root) => {
            let focused = page(engine).situation.focused;
            let held = document(engine);
            if focused.is_some_and(|focused| held.is_deep_within(focused, id)) {
                return Ok(Value::Undefined);
            }
            let all = held.deep(root).into_iter();
            all.into_iter().find(|id| can_focus(held, *id))
        }
        None => Some(id).filter(|id| can_focus(held, *id)),
    };
    if let Some(id) = inner
        && nodes::is_connected(document(engine), id)
    {
        set_focus(engine, Some(id))?;
        world(engine).actions.push(Action::Focus(id));
    }
    Ok(Value::Undefined)
}

fn can_focus(document: &Document, id: NodeId) -> bool {
    const CONTROLS: [&str; 4] = ["input", "textarea", "select", "button"];
    document.element(id).is_some_and(|element| {
        let has = |name| element.attribute(name).is_some();
        let is_link = (element.is("a") || element.is("area")) && has("href");
        let is_control = CONTROLS.iter().any(|name| element.is(name));
        let is_edited = element.attribute("contenteditable");
        is_link
            || is_control && !has("disabled")
            || has("tabindex")
            || is_edited.is_some_and(|value| !value.eq_ignore_ascii_case("false"))
            || ["summary", "iframe", "dialog"]
                .iter()
                .any(|name| element.is(name))
            || (element.is("video") || element.is("audio")) && has("controls")
    })
}

fn blur(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_node(engine, call)?;
    if page(engine).situation.focused == Some(id) {
        set_focus(engine, None)?;
        world(engine).actions.push(Action::Blur);
    }
    Ok(Value::Undefined)
}

pub fn set_focus(engine: &mut Engine, new: Option<NodeId>) -> Done<()> {
    let old = page(engine).situation.focused;
    if old == new {
        return Ok(());
    }
    let typed = world(engine).typed.take();
    if let Some((id, before)) = typed
        && Some(id) == old
        && page(engine).value_of(id) != before
    {
        events::fire_at(engine, id, "change", true)?;
    }
    page(engine).situation.focused = new;
    page(engine).touch();
    if let Some(id) = new {
        let now = page(engine).value_of(id);
        world(engine).typed = Some((id, now));
    }
    for (id, other, names) in [
        (old, new, ["blur", "focusout"]),
        (new, old, ["focus", "focusin"]),
    ] {
        let Some(id) = id else {
            continue;
        };
        let other = maybe_wrap(engine, other);
        for (name, bubbles) in names.into_iter().zip([false, true]) {
            let given = [("relatedTarget", other)];
            let event = events::new(engine, Sort::FocusEvent, name, (bubbles, false), &given);
            if let Value::Object(target) = wrap(engine, id) {
                events::dispatch(engine, target, event)?;
            }
        }
    }
    Ok(())
}

fn dataset(engine: &mut Engine, call: &Call) -> Done<Value> {
    this_node(engine, call)?;
    let Value::Object(own) = call.this else {
        return Ok(Value::Null);
    };
    Ok(same_object(engine, own, Key::Data, |e| {
        named(e, Sort::DOMStringMap, Vec::from([call.this]))
    }))
}

fn tokens(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    this_node(engine, call)?;
    let Value::Object(own) = call.this else {
        return Ok(Value::Null);
    };
    Ok(same_object(engine, own, Key::Classes, |e| {
        let name = string(e, name);
        collections::tokens(e, call.this, name)
    }))
}

pub const fn address_of(space: Space) -> &'static str {
    match space {
        Space::Html => HTML_ADDRESS,
        Space::Svg => SVG_ADDRESS,
        Space::MathMl => MATH_ADDRESS,
    }
}

pub fn space_at(address: &str) -> Space {
    match address {
        SVG_ADDRESS => Space::Svg,
        MATH_ADDRESS => Space::MathMl,
        _ => Space::Html,
    }
}

fn attribute_space(address: &str) -> AttributeSpace {
    match address {
        "http://www.w3.org/1999/xlink" => AttributeSpace::XLink,
        "http://www.w3.org/XML/1998/namespace" => AttributeSpace::Xml,
        "http://www.w3.org/2000/xmlns/" => AttributeSpace::XmlNs,
        _ => AttributeSpace::None,
    }
}

pub fn full_name(attribute: &Attribute) -> Rc<str> {
    let prefix = match attribute.space {
        AttributeSpace::XLink => "xlink:",
        AttributeSpace::Xml => "xml:",
        AttributeSpace::XmlNs if &*attribute.name != "xmlns" => "xmlns:",
        _ => return Rc::clone(&attribute.name),
    };
    Rc::from(format!("{prefix}{}", attribute.name))
}

pub fn this_element(engine: &mut Engine, id: NodeId) -> &Element {
    let World { page, nothing, .. } = world(engine);
    page.document.element(id).unwrap_or(nothing)
}

pub fn element(engine: &mut Engine, id: NodeId) -> Option<&Element> {
    document(engine).element(id)
}

pub fn make(engine: &mut Engine, name: &str, space: Space) -> NodeId {
    let document = document(engine);
    let name = document.name(name);
    let is_template = space == Space::Html && &*name == "template";
    let is_script = &*name == "script";
    let contents = is_template.then(|| document.create(Content::Fragment));
    let id = create(
        engine,
        Content::Element(Element {
            space,
            name,
            attributes: Vec::new(),
            contents,
            shadow: None,
        }),
    );
    if is_script {
        world(engine).made_scripts.insert(id);
    }
    id
}

fn name_argument(engine: &mut Engine, call: &Call, place: usize) -> Done<(NodeId, String)> {
    let id = this_node(engine, call)?;
    let mut name = text_argument(engine, call, place)?;
    if this_element(engine, id).space == Space::Html {
        name.make_ascii_lowercase();
    }
    Ok((id, name))
}

fn check_name(engine: &mut Engine, name: &str) -> Done<()> {
    let is_wrong = |letter: char| {
        matches!(
            letter,
            '\t' | '\n' | '\x0C' | '\r' | ' ' | '/' | '=' | '>' | '\0'
        )
    };
    if name.is_empty() || name.contains(is_wrong) {
        return Err(fail(engine, "InvalidCharacterError", "This is not a name"));
    }
    Ok(())
}

fn spaced(engine: &mut Engine, call: &Call) -> Done<(NodeId, Option<usize>)> {
    let id = this_node(engine, call)?;
    let space = engine.argument(call, 0);
    let space = if space.is_nothing() {
        String::new()
    } else {
        text_of(engine, space)?
    };
    let name = text_argument(engine, call, 1)?;
    let space = attribute_space(&space);
    let attributes = &this_element(engine, id).attributes;
    let place = attributes
        .iter()
        .position(|held| held.space == space && *held.name == *name);
    Ok((id, place))
}

pub fn attribute(engine: &mut Engine, id: NodeId, name: &str) -> Option<Rc<str>> {
    let attributes = &this_element(engine, id).attributes;
    let is_it = |held: &&Attribute| {
        if held.space == AttributeSpace::None {
            *held.name == *name
        } else {
            *full_name(held) == *name
        }
    };
    attributes
        .iter()
        .find(is_it)
        .map(|held| Rc::clone(&held.value))
}

pub fn set(engine: &mut Engine, id: NodeId, name: &str, value: Option<&str>) -> Done<()> {
    let attributes = &this_element(engine, id).attributes;
    let known = attributes.iter().find(|held| *full_name(held) == *name);
    let (space, name) = known.map_or_else(
        || (AttributeSpace::None, String::from(name)),
        |held| (held.space, String::from(&*held.name)),
    );
    change(engine, id, space, &name, value)
}

fn change(
    engine: &mut Engine,
    id: NodeId,
    space: AttributeSpace,
    name: &str,
    value: Option<&str>,
) -> Done<()> {
    engine.heap.count(value.map_or(0, str::len) + 48);
    let document = document(engine);
    let name = document.name(name);
    let is_it = |held: &Attribute| held.space == space && held.name == name;
    let Some(element) = document.element(id) else {
        return Ok(());
    };
    let place = element.attributes.iter().position(is_it);
    let old = place.map(|place| Rc::clone(&element.attributes[place].value));
    if old.is_none() && value.is_none() {
        return Ok(());
    }
    let is_same = old.as_deref() == value;
    if !is_same && let Some(element) = document.element_mut(id) {
        match (place, value) {
            (Some(place), Some(value)) => element.attributes[place].value = Rc::from(value),
            (Some(place), None) => {
                element.attributes.remove(place);
            }
            (None, Some(value)) => element.attributes.push(Attribute {
                space,
                name: Rc::clone(&name),
                value: Rc::from(value),
            }),
            (None, None) => {}
        }
    }
    if &*name == "href" && this_element(engine, id).is("base") {
        page(engine).rebase();
    }
    super::boards::resized(engine, id, &name);
    super::shadows::renamed(engine, id, &name);
    super::customs::attribute(engine, id, &name, old.as_deref(), value);
    observers::attribute(engine, id, &name, old.as_deref());
    events::attribute_changed(engine, id, &name);
    stage::attribute_changed(engine, id, &name, is_same)
}

pub fn selectors(engine: &mut Engine, text: &str) -> Done<List> {
    const MOST: usize = 2000;
    let world = world(engine);
    let found = if let Some(known) = world.lists.get(text) {
        known.clone()
    } else {
        let list = Reader::new(None).list(Cursor::new(text));
        if world.lists.len() > MOST {
            world.lists.clear();
        }
        world.lists.insert(Rc::from(text), list.clone());
        list
    };
    if let Some(list) = found {
        Ok(list)
    } else {
        let text = format!("'{text}' is not a valid selector");
        Err(fail(engine, "SyntaxError", &text))
    }
}

fn matches(engine: &mut Engine, list: &List, id: NodeId, scope: NodeId) -> bool {
    let page = page(engine);
    let matcher = Matcher::new(&page.document, &page.situation);
    page.document.element(id).is_some()
        && list.iter().any(|selector| {
            selector.pseudo.is_none() && matcher.matches_from(selector, id, Some(scope))
        })
}

pub fn select(engine: &mut Engine, within: NodeId, text: &str, is_one: bool) -> Done<Vec<NodeId>> {
    let list = selectors(engine, text)?;
    let page = page(engine);
    let matcher = Matcher::new(&page.document, &page.situation);
    let scope = page.document.element(within).map(|_| within);
    let found = page.document.descendants(within).filter(|id| {
        page.document.element(*id).is_some()
            && list.iter().any(|selector| {
                selector.pseudo.is_none() && matcher.matches_from(selector, *id, scope)
            })
    });
    Ok(found.take(if is_one { 1 } else { usize::MAX }).collect())
}

pub fn by_tag(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_node(engine, call)?;
    let name = text_argument(engine, call, 0)?;
    let made = collections::live(engine, Sort::HTMLCollection, id, Filter::Tag, &name);
    Ok(Value::Object(made))
}

pub fn by_tag_in_space(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_node(engine, call)?;
    let space = engine.argument(call, 0);
    let space = if space.is_nothing() {
        String::new()
    } else {
        text_of(engine, space)?
    };
    let name = text_argument(engine, call, 1)?;
    let wanted = format!("{space} {name}");
    let made = collections::live(
        engine,
        Sort::HTMLCollection,
        id,
        Filter::TagInSpace,
        &wanted,
    );
    Ok(Value::Object(made))
}

pub fn by_class(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_node(engine, call)?;
    let names = text_argument(engine, call, 0)?;
    let made = collections::live(engine, Sort::HTMLCollection, id, Filter::Class, &names);
    Ok(Value::Object(made))
}

fn insert_at(engine: &mut Engine, id: NodeId, place: &str, node: NodeId) -> Done<bool> {
    let found = document(engine).node(id);
    let (parent, first, next) = (found.parent, found.first, found.next);
    let (parent, before) = match place.to_ascii_lowercase().as_str() {
        "beforebegin" => (parent, Some(id)),
        "afterbegin" => (Some(id), first),
        "beforeend" => (Some(id), None),
        "afterend" => (parent, next),
        _ => return Err(fail(engine, "SyntaxError", "This is not a position")),
    };
    let Some(parent) = parent else {
        return Ok(false);
    };
    nodes::add(engine, parent, node, before)?;
    Ok(true)
}
