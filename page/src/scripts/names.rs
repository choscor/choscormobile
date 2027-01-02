use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::atoms::Atom;
use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Done, Engine, Naming, numbers};

use super::classes::Sort;
use super::{
    World, collections, document, elements, inside, sort_of, string, styles, text_of, window,
    world, wrapped,
};
use crate::dom::{Document, NodeId};

pub const NAMING: Naming = Naming {
    get,
    set,
    delete,
    names,
};

fn dashed(name: &str) -> String {
    let mut out = String::from("data-");
    for letter in name.chars() {
        if letter.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(letter.to_ascii_lowercase());
    }
    out
}

fn joined(name: &str) -> String {
    let mut out = String::new();
    let mut letters = name.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter == '-'
            && let Some(next) = letters.peek()
            && next.is_ascii_lowercase()
        {
            out.push(next.to_ascii_uppercase());
            letters.next();
        } else {
            out.push(letter);
        }
    }
    out
}

fn is_inherited(engine: &mut Engine, object: ObjectRef, name: Atom) -> bool {
    let above = engine.prototype(object).ok().flatten();
    above.is_some_and(|above| engine.has(above, name).unwrap_or(false))
}

fn owner(engine: &Engine, object: ObjectRef) -> Option<NodeId> {
    wrapped(engine, inside(engine, object, 0))
}

fn get(engine: &mut Engine, object: ObjectRef, name: Atom) -> Option<Value> {
    let sort = sort_of(engine, object)?;
    if let Some(index) = name.index()
        && collections::is_list(sort)
    {
        return collections::at(engine, object, index as usize);
    }
    let text = engine.heap.atoms.letters(name).text();
    match sort {
        Sort::HTMLCollection | Sort::HTMLFormControlsCollection | Sort::HTMLOptionsCollection => {
            if is_inherited(engine, object, name) {
                return None;
            }
            collections::by_name(engine, object, &text)
        }
        Sort::HTMLFormElement => {
            let Value::Number(id) = inside(engine, object, 0) else {
                return None;
            };
            let id = NodeId::of_number(u64::from(numbers::to_u32(id)));
            super::forms::named_control(engine, id, &text)
        }
        Sort::NamedNodeMap => {
            let id = owner(engine, object)?;
            let held = document(engine).element(id)?;
            let place = match name.index() {
                Some(index) => index as usize,
                None => held
                    .attributes
                    .iter()
                    .position(|held| *elements::full_name(held) == *text)?,
            };
            if place >= held.attributes.len() || is_inherited(engine, object, name) {
                return None;
            }
            Some(elements::attribute_object(engine, id, place))
        }
        Sort::DOMStringMap => {
            let id = owner(engine, object)?;
            let value = elements::attribute(engine, id, &dashed(&text))?;
            Some(string(engine, &value))
        }
        Sort::CSSStyleDeclaration => styles::get(engine, object, &text),
        Sort::Storage => {
            if is_inherited(engine, object, name) {
                return None;
            }
            let value = window::stored(engine, object, &text)?;
            Some(string(engine, &value))
        }
        Sort::Window => match name.index() {
            Some(place) => super::relatives::at(engine, place as usize),
            None => by_name(engine, &text, false),
        },
        Sort::HTMLDocument => {
            if is_inherited(engine, object, name) {
                return None;
            }
            by_name(engine, &text, true)
        }
        _ => None,
    }
}

#[derive(Default)]
pub struct Names {
    window: BTreeMap<Rc<str>, NodeId>,
    frames: BTreeMap<Rc<str>, NodeId>,
    document: BTreeMap<Rc<str>, NodeId>,
}

impl Names {
    fn of(document: &Document) -> Self {
        let mut names = Self::default();
        for id in document.descendants(Document::ROOT) {
            let Some(element) = document.element(id) else {
                continue;
            };
            let is_one = |kinds: &[&str]| kinds.iter().any(|kind| element.is(kind));
            for held in &element.attributes {
                let is_id = &*held.name == "id";
                if !is_id && &*held.name != "name" {
                    continue;
                }
                let shared = ["form", "img", "embed", "object"];
                if is_id || is_one(&shared) {
                    names.window.entry(Rc::clone(&held.value)).or_insert(id);
                }
                if !is_id && element.is("iframe") {
                    names.frames.entry(Rc::clone(&held.value)).or_insert(id);
                }
                if is_one(&["object"]) || !is_id && (is_one(&shared) || is_one(&["iframe"])) {
                    names.document.entry(Rc::clone(&held.value)).or_insert(id);
                }
            }
        }
        names
    }
}

fn by_name(engine: &mut Engine, name: &str, is_document: bool) -> Option<Value> {
    let World { page, names, .. } = world(engine);
    let now = page.document.changes();
    let nodes = page.document.len() as u64;
    let is_known = names.as_ref().is_some_and(|(at, _)| *at == now);
    if !is_known {
        *names = Some((now, Names::of(&page.document)));
    }
    let (_, known) = names.as_ref()?;
    if !is_document && let Some(frame) = known.frames.get(name).copied() {
        return Some(super::relatives::window_in(engine, frame));
    }
    let known = if is_document {
        &known.document
    } else {
        &known.window
    };
    let found = known.get(name).copied();
    if !is_known {
        engine.spend(nodes);
    }
    Some(super::wrap(engine, found?))
}

fn set(engine: &mut Engine, object: ObjectRef, name: Atom, value: Value) -> Done<bool> {
    let Some(sort) = sort_of(engine, object) else {
        return Ok(false);
    };
    match sort {
        Sort::DOMStringMap => {
            let Some(id) = owner(engine, object) else {
                return Ok(false);
            };
            let text = engine.heap.atoms.letters(name).text();
            let value = text_of(engine, value)?;
            let has_wrong_dash = text
                .as_bytes()
                .windows(2)
                .any(|pair| pair[0] == b'-' && pair[1].is_ascii_lowercase());
            if has_wrong_dash {
                return Err(super::fail(
                    engine,
                    "SyntaxError",
                    "The name has a dash before a small letter",
                ));
            }
            elements::set(engine, id, &dashed(&text), Some(&value))?;
            Ok(true)
        }
        Sort::CSSStyleDeclaration => {
            let text = engine.heap.atoms.letters(name).text();
            styles::set(engine, object, &text, value)
        }
        Sort::Storage => {
            if is_inherited(engine, object, name) {
                return Ok(false);
            }
            let text = engine.heap.atoms.letters(name).text();
            let value = text_of(engine, value)?;
            window::store(engine, object, &text, Some(&value))?;
            Ok(true)
        }
        Sort::HTMLOptionsCollection if name.index().is_some() => {
            let select = inside(engine, object, 0);
            super::forms::put_option(engine, select, name.index().unwrap_or(0), value)?;
            Ok(true)
        }
        sort if collections::is_list(sort) => Ok(name.index().is_some()),
        _ => Ok(false),
    }
}

fn delete(engine: &mut Engine, object: ObjectRef, name: Atom) -> bool {
    let text = engine.heap.atoms.letters(name).text();
    match sort_of(engine, object) {
        Some(Sort::DOMStringMap) => {
            let Some(id) = owner(engine, object) else {
                return false;
            };
            elements::set(engine, id, &dashed(&text), None).is_ok()
        }
        Some(Sort::Storage) => {
            let is_there = window::stored(engine, object, &text).is_some();
            is_there && window::store(engine, object, &text, None).is_ok()
        }
        _ => false,
    }
}

fn names(engine: &mut Engine, object: ObjectRef) -> Vec<Atom> {
    let Some(sort) = sort_of(engine, object) else {
        return Vec::new();
    };
    let count = match sort {
        Sort::NamedNodeMap => owner(engine, object)
            .and_then(|id| document(engine).element(id))
            .map_or(0, |element| element.attributes.len()),
        sort if collections::is_list(sort) => collections::length_of(engine, object),
        _ => 0,
    };
    let texts: Vec<String> = match sort {
        Sort::DOMStringMap => {
            let held = owner(engine, object).and_then(|id| document(engine).element(id));
            let held = held.map_or_default(|held| held.attributes.clone());
            let names = held.iter().filter_map(|held| {
                let name = held.name.strip_prefix("data-")?;
                let is_right = !name.contains(|letter: char| letter.is_ascii_uppercase());
                is_right.then(|| joined(name))
            });
            names.collect()
        }
        Sort::CSSStyleDeclaration => styles::names(engine, object),
        Sort::Storage => window::stored_names(engine, object),
        _ => Vec::new(),
    };
    let indexes = (0..u32::try_from(count).unwrap_or(0)).filter_map(Atom::of_index);
    let mut all: Vec<Atom> = indexes.collect();
    for text in texts {
        all.push(engine.heap.atoms.intern(&text));
    }
    all
}

pub fn dash(name: &str) -> String {
    let dashed = dashed(name);
    let name = dashed.strip_prefix("data-").unwrap_or_default();
    if name.starts_with("webkit-") || name.starts_with("moz-") || name.starts_with("ms-") {
        return format!("-{name}");
    }
    name.into()
}
