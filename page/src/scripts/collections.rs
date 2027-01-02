use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::shape::Flags;
use choscormobile_script::{Call, Done, Engine, Known, Native, method, numbers};

use super::classes::Sort;
use super::{
    document, elements, fail, inside, named, number_argument, sort_of, string, text_argument,
    text_of, world, wrap, wrapped,
};
use crate::css::selectors::input_kind;
use crate::dom::{Document, Element, NodeId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Fixed,
    Nodes,
    Children,
    Tag,
    TagInSpace,
    Class,
    Name,
    Elements,
    Options,
    Chosen,
    Rows,
    OwnRows,
    Cells,
    Bodies,
    Images,
    Links,
    Radios,
    Labels,
    Inner,
}

const FILTERS: [Filter; 19] = [
    Filter::Fixed,
    Filter::Nodes,
    Filter::Children,
    Filter::Tag,
    Filter::TagInSpace,
    Filter::Class,
    Filter::Name,
    Filter::Elements,
    Filter::Options,
    Filter::Chosen,
    Filter::Rows,
    Filter::OwnRows,
    Filter::Cells,
    Filter::Bodies,
    Filter::Images,
    Filter::Links,
    Filter::Radios,
    Filter::Labels,
    Filter::Inner,
];

const FIRST: usize = 3;
const LISTED: [&str; 7] = [
    "button", "fieldset", "input", "object", "output", "select", "textarea",
];

pub static LIST: &[Native] = &[method("get length", 0, length), method("item", 1, item)];

pub static SIMPLE: &[Native] = LIST;

pub static COLLECTION: &[Native] = &[
    method("get length", 0, length),
    method("item", 1, item),
    method("namedItem", 1, |e, c| {
        let list = this_list(e, c)?;
        let name = text_argument(e, c, 0)?;
        let found = by_name(e, list, &name);
        Ok(found.unwrap_or(Value::Null))
    }),
];

pub static RADIOS: &[Native] = &[
    method("get value", 0, |e, c| {
        let list = this_list(e, c)?;
        for id in nodes_of(e, list).iter() {
            if super::forms::is_checked(e, *id) {
                let value = elements::attribute(e, *id, "value");
                return Ok(string(e, value.as_deref().unwrap_or("on")));
            }
        }
        Ok(string(e, ""))
    }),
    method("set value", 1, |e, c| {
        let list = this_list(e, c)?;
        let wanted = text_argument(e, c, 0)?;
        for id in nodes_of(e, list).iter() {
            let value = elements::attribute(e, *id, "value");
            if value.as_deref().unwrap_or("on") == wanted {
                super::page(e).check(*id, true);
                break;
            }
        }
        Ok(Value::Undefined)
    }),
];

pub static OPTIONS: &[Native] = &[
    method("add", 1, |e, c| {
        let list = this_list(e, c)?;
        let select = inside(e, list, 0);
        let values = e.arguments(c, 0);
        e.invoke(select, "add", &values)
    }),
    method("remove", 1, |e, c| {
        let list = this_list(e, c)?;
        let select = inside(e, list, 0);
        let values = [e.argument(c, 0)];
        e.invoke(select, "remove", &values)
    }),
    method("get selectedIndex", 0, |e, c| {
        let list = this_list(e, c)?;
        let select = inside(e, list, 0);
        let name = e.heap.atoms.intern("selectedIndex");
        e.get(select, name)
    }),
    method("set selectedIndex", 1, |e, c| {
        let list = this_list(e, c)?;
        let select = inside(e, list, 0);
        let name = e.heap.atoms.intern("selectedIndex");
        let value = e.argument(c, 0);
        e.set(select, name, value)?;
        Ok(Value::Undefined)
    }),
    method("set length", 1, |e, c| {
        let list = this_list(e, c)?;
        let select = inside(e, list, 0);
        let name = e.heap.atoms.intern("length");
        let value = e.argument(c, 0);
        e.set(select, name, value)?;
        Ok(Value::Undefined)
    }),
    method("get length", 0, length),
];

pub static TOKENS: &[Native] = &[
    method("get length", 0, length),
    method("item", 1, item),
    method("contains", 1, |e, c| {
        let (words, _) = this_tokens(e, c)?;
        let wanted = text_argument(e, c, 0)?;
        Ok(Value::Bool(words.contains(&wanted)))
    }),
    method("add", 0, |e, c| {
        let (mut words, place) = this_tokens(e, c)?;
        for word in token_arguments(e, c, 0)? {
            if !words.contains(&word) {
                words.push(word);
            }
        }
        store(e, &place, &words, true)?;
        Ok(Value::Undefined)
    }),
    method("remove", 0, |e, c| {
        let (mut words, place) = this_tokens(e, c)?;
        let gone = token_arguments(e, c, 0)?;
        words.retain(|word| !gone.contains(word));
        store(e, &place, &words, false)?;
        Ok(Value::Undefined)
    }),
    method("toggle", 1, |e, c| {
        let (mut words, place) = this_tokens(e, c)?;
        text_argument(e, c, 0)?;
        let wanted = token(e, c, 0)?;
        let is_there = words.contains(&wanted);
        let is_on = match e.argument(c, 1) {
            Value::Undefined => !is_there,
            force => e.is_true(force),
        };
        if is_on != is_there {
            if is_on {
                words.push(wanted);
            } else {
                words.retain(|word| *word != wanted);
            }
            store(e, &place, &words, is_on)?;
        }
        Ok(Value::Bool(is_on))
    }),
    method("replace", 2, |e, c| {
        let (mut words, place) = this_tokens(e, c)?;
        text_argument(e, c, 1)?;
        let (old, new) = (token(e, c, 0)?, token(e, c, 1)?);
        let Some(at) = words.iter().position(|word| *word == old) else {
            return Ok(Value::Bool(false));
        };
        words[at].clone_from(&new);
        let first = words.iter().position(|word| *word == new);
        let mut index = 0;
        words.retain(|word| {
            index += 1;
            *word != new || first == Some(index - 1)
        });
        store(e, &place, &words, true)?;
        Ok(Value::Bool(true))
    }),
    method("supports", 1, |e, _| {
        Err(e.wrong("This list has no known tokens"))
    }),
    method("get value", 0, |e, c| {
        let text = token_text(e, c)?;
        Ok(string(e, &text))
    }),
    method("toString", 0, |e, c| {
        let text = token_text(e, c)?;
        Ok(string(e, &text))
    }),
    method("set value", 1, |e, c| {
        let (_, (id, name)) = this_tokens(e, c)?;
        let text = text_argument(e, c, 0)?;
        elements::set(e, id, &name, Some(&text))?;
        Ok(Value::Undefined)
    }),
];

pub fn prepare(engine: &mut Engine) {
    let array = engine.known(Known::Array);
    for sort in [
        Sort::NodeList,
        Sort::HTMLCollection,
        Sort::DOMTokenList,
        Sort::TouchList,
        Sort::DOMRectList,
        Sort::StyleSheetList,
        Sort::CSSRuleList,
        Sort::CSSStyleDeclaration,
    ] {
        let prototype = world(engine).prototype(sort);
        let has_each = matches!(sort, Sort::NodeList | Sort::DOMTokenList);
        for (name, as_name) in [
            ("values", "[Symbol.iterator]"),
            ("forEach", "forEach"),
            ("keys", "keys"),
            ("values", "values"),
            ("entries", "entries"),
        ] {
            if as_name.starts_with('[') || has_each {
                let name = engine.heap.atoms.intern(name);
                let work = engine.slot_value(array, name).unwrap_or_default();
                engine.add_value(prototype, as_name, work, Flags::HIDDEN);
            }
        }
    }
}

pub fn live(
    engine: &mut Engine,
    sort: Sort,
    within: NodeId,
    filter: Filter,
    text: &str,
) -> ObjectRef {
    let owner = wrap(engine, within);
    let text = string(engine, text);
    let values = Vec::from([owner, super::count(filter as usize), text]);
    named(engine, sort, values)
}

pub fn simple(engine: &mut Engine, sort: Sort, values: &[Value]) -> ObjectRef {
    let mut all = Vec::from([Value::Null, Value::Number(0.0), Value::Null]);
    all.extend(values);
    named(engine, sort, all)
}

pub fn fixed(engine: &mut Engine, found: &[NodeId]) -> Value {
    let nodes: Vec<Value> = found.iter().map(|id| wrap(engine, *id)).collect();
    Value::Object(simple(engine, Sort::NodeList, &nodes))
}

pub fn tokens(engine: &mut Engine, owner: Value, name: Value) -> ObjectRef {
    named(engine, Sort::DOMTokenList, Vec::from([owner, name]))
}

fn this_list(engine: &mut Engine, call: &Call) -> Done<ObjectRef> {
    match call.this {
        Value::Object(object) if sort_of(engine, object).is_some_and(is_list) => Ok(object),
        _ => Err(engine.wrong("Illegal invocation")),
    }
}

pub const fn is_list(sort: Sort) -> bool {
    matches!(
        sort,
        Sort::NodeList
            | Sort::RadioNodeList
            | Sort::HTMLCollection
            | Sort::HTMLFormControlsCollection
            | Sort::HTMLOptionsCollection
            | Sort::DOMTokenList
            | Sort::TouchList
            | Sort::DOMRectList
            | Sort::StyleSheetList
            | Sort::CSSRuleList
    )
}

fn filter_of(engine: &Engine, list: ObjectRef) -> Filter {
    match inside(engine, list, 1) {
        Value::Number(number) => FILTERS
            .get(numbers::to_usize(number))
            .copied()
            .unwrap_or(Filter::Fixed),
        _ => Filter::Fixed,
    }
}

pub fn nodes_of(engine: &mut Engine, list: ObjectRef) -> Rc<[NodeId]> {
    let filter = filter_of(engine, list);
    let owner = inside(engine, list, 0);
    if filter == Filter::Fixed {
        let count = size(engine, list);
        let all =
            (0..count).filter_map(|place| wrapped(engine, inside(engine, list, FIRST + place)));
        return all.collect();
    }
    let Some(within) = wrapped(engine, owner) else {
        return Rc::from([]);
    };
    let changes = document(engine).changes() + world(engine).page.choices();
    if let Some((known, nodes)) = world(engine).found.get(&list)
        && *known == changes
    {
        return Rc::clone(nodes);
    }
    let text = inside(engine, list, 2);
    let text = text_of(engine, text).unwrap_or_default();
    let found: Rc<[NodeId]> = match filter {
        Filter::Chosen => {
            let options = find(document(engine), within, Filter::Options, "");
            let options = options.into_iter();
            options
                .filter(|id| super::forms::is_checked(engine, *id))
                .collect()
        }
        _ => find(document(engine), within, filter, &text).into(),
    };
    world(engine)
        .found
        .insert(list, (changes, Rc::clone(&found)));
    found
}

fn has_classes(element: &Element, wanted: &str) -> bool {
    let held = element.attribute("class").unwrap_or_default();
    let mut wanted = wanted.split_ascii_whitespace().peekable();
    wanted.peek().is_some()
        && wanted.all(|name| held.split_ascii_whitespace().any(|held| held == name))
}

fn is_row(document: &Document, id: NodeId) -> bool {
    document.element(id).is_some_and(|element| element.is("tr"))
}

fn rows(document: &Document, table: NodeId) -> Vec<NodeId> {
    let mut rows = Vec::new();
    for names in [&["thead"][..], &["tbody", "tr"], &["tfoot"]] {
        for part in document.children(table) {
            let is_named = |element: &Element| names.iter().any(|name| element.is(name));
            if !document.element(part).is_some_and(is_named) {
                continue;
            }
            if is_row(document, part) {
                rows.push(part);
            } else {
                let inner = document.children(part);
                rows.extend(inner.filter(|id| is_row(document, *id)));
            }
        }
    }
    rows
}

pub fn find(document: &Document, within: NodeId, filter: Filter, text: &str) -> Vec<NodeId> {
    let is_one_of = |id: NodeId, names: &[&str]| {
        document
            .element(id)
            .is_some_and(|element| names.iter().any(|name| element.is(name)))
    };
    let children = |names: &[&str]| -> Vec<NodeId> {
        let children = document.children(within);
        children.filter(|id| is_one_of(*id, names)).collect()
    };
    let all = || document.descendants(within);
    let has = |id: NodeId, attribute: &str, wanted: &str| {
        document
            .element(id)
            .is_some_and(|element| element.attribute(attribute) == Some(wanted))
    };
    match filter {
        Filter::Fixed | Filter::Chosen => Vec::new(),
        Filter::Nodes => document.children(within).collect(),
        Filter::Children => {
            let children = document.children(within);
            children
                .filter(|id| document.element(*id).is_some())
                .collect()
        }
        Filter::Tag => {
            let lower = text.to_ascii_lowercase();
            all()
                .filter(|id| {
                    document.element(*id).is_some_and(|element| {
                        let wanted = if element.space == crate::dom::Space::Html {
                            lower.as_str()
                        } else {
                            text
                        };
                        text == "*" || *element.name == *wanted
                    })
                })
                .collect()
        }
        Filter::TagInSpace => {
            let (space, name) = text.split_once(' ').unwrap_or(("", text));
            all()
                .filter(|id| {
                    document.element(*id).is_some_and(|element| {
                        let local = element.name.rsplit(':').next().unwrap_or_default();
                        (space == "*" || elements::address_of(element.space) == space)
                            && (name == "*" || local == name)
                    })
                })
                .collect()
        }
        Filter::Class => all()
            .filter(|id| {
                document
                    .element(*id)
                    .is_some_and(|element| has_classes(element, text))
            })
            .collect(),
        Filter::Name => all().filter(|id| has(*id, "name", text)).collect(),
        Filter::Elements => {
            let root = document.root_of(within);
            let all = document.descendants(root);
            all.filter(|id| {
                is_one_of(*id, &LISTED)
                    && super::forms::form_of(document, *id) == Some(within)
                    && document
                        .element(*id)
                        .is_some_and(|element| input_kind(element) != "image")
            })
            .collect()
        }
        Filter::Inner => all().filter(|id| is_one_of(*id, &LISTED)).collect(),
        Filter::Options => all().filter(|id| is_one_of(*id, &["option"])).collect(),
        Filter::Rows => rows(document, within),
        Filter::OwnRows => children(&["tr"]),
        Filter::Cells => children(&["td", "th"]),
        Filter::Bodies => children(&["tbody"]),
        Filter::Images => all().filter(|id| is_one_of(*id, &["img"])).collect(),
        Filter::Links => all()
            .filter(|id| {
                is_one_of(*id, &["a", "area"])
                    && document
                        .element(*id)
                        .is_some_and(|element| element.attribute("href").is_some())
            })
            .collect(),
        Filter::Radios => find(document, within, Filter::Elements, "")
            .into_iter()
            .filter(|id| has(*id, "name", text) || has(*id, "id", text))
            .collect(),
        Filter::Labels => {
            let root = document.root_of(within);
            let all = document.descendants(root);
            all.filter(|id| {
                is_one_of(*id, &["label"]) && super::forms::labelled(document, *id) == Some(within)
            })
            .collect()
        }
    }
}

fn size(engine: &Engine, list: ObjectRef) -> usize {
    use choscormobile_script::object::Kind;
    match &engine.heap.object(list).kind {
        Kind::Named(_, values) => values.len().saturating_sub(FIRST),
        _ => 0,
    }
}

pub fn length_of(engine: &mut Engine, list: ObjectRef) -> usize {
    if sort_of(engine, list) == Some(Sort::DOMTokenList) {
        return words_of(engine, list).len();
    }
    if filter_of(engine, list) == Filter::Fixed {
        return size(engine, list);
    }
    nodes_of(engine, list).len()
}

pub fn at(engine: &mut Engine, list: ObjectRef, place: usize) -> Option<Value> {
    if sort_of(engine, list) == Some(Sort::DOMTokenList) {
        let words = words_of(engine, list);
        return words.get(place).map(|word| string(engine, word));
    }
    if filter_of(engine, list) == Filter::Fixed {
        let has_it = place < size(engine, list);
        return has_it.then(|| inside(engine, list, FIRST + place));
    }
    let id = nodes_of(engine, list).get(place).copied()?;
    Some(wrap(engine, id))
}

pub fn by_name(engine: &mut Engine, list: ObjectRef, name: &str) -> Option<Value> {
    if name.is_empty() {
        return None;
    }
    let nodes = nodes_of(engine, list);
    let held = document(engine);
    let has = |id: &NodeId| {
        held.element(*id).is_some_and(|element| {
            element.attribute("id") == Some(name) || element.attribute("name") == Some(name)
        })
    };
    let found: Vec<NodeId> = nodes.iter().copied().filter(has).collect();
    match found[..] {
        [] => None,
        [_, _, ..] if sort_of(engine, list) == Some(Sort::HTMLFormControlsCollection) => {
            let owner = wrapped(engine, inside(engine, list, 0))?;
            let made = live(engine, Sort::RadioNodeList, owner, Filter::Radios, name);
            Some(Value::Object(made))
        }
        [first, ..] => Some(wrap(engine, first)),
    }
}

fn length(engine: &mut Engine, call: &Call) -> Done<Value> {
    let list = this_list(engine, call)?;
    Ok(super::count(length_of(engine, list)))
}

fn item(engine: &mut Engine, call: &Call) -> Done<Value> {
    let list = this_list(engine, call)?;
    let place = number_argument(engine, call, 0)?;
    let place = numbers::to_u32(place) as usize;
    Ok(at(engine, list, place).unwrap_or(Value::Null))
}

fn words_of(engine: &mut Engine, list: ObjectRef) -> Vec<String> {
    let (owner, name) = (inside(engine, list, 0), inside(engine, list, 1));
    let Some(id) = wrapped(engine, owner) else {
        return Vec::new();
    };
    let name = text_of(engine, name).unwrap_or_default();
    let held = elements::attribute(engine, id, &name);
    let mut words: Vec<String> = Vec::new();
    for word in held.as_deref().unwrap_or_default().split_ascii_whitespace() {
        if !words.iter().any(|known| known == word) {
            words.push(word.into());
        }
    }
    words
}

fn this_tokens(engine: &mut Engine, call: &Call) -> Done<(Vec<String>, (NodeId, String))> {
    let list = super::this_held(engine, call, Sort::DOMTokenList)?;
    let (owner, name) = (inside(engine, list, 0), inside(engine, list, 1));
    let name = text_of(engine, name)?;
    let Some(id) = wrapped(engine, owner) else {
        return Err(engine.wrong("Illegal invocation"));
    };
    Ok((words_of(engine, list), (id, name)))
}

fn token_text(engine: &mut Engine, call: &Call) -> Done<String> {
    let (_, (id, name)) = this_tokens(engine, call)?;
    let held = elements::attribute(engine, id, &name);
    Ok(held.as_deref().unwrap_or_default().into())
}

fn token(engine: &mut Engine, call: &Call, place: usize) -> Done<String> {
    let text = text_argument(engine, call, place)?;
    if text.is_empty() {
        return Err(fail(engine, "SyntaxError", "The token is empty"));
    }
    if text.contains(|letter: char| letter.is_ascii_whitespace()) {
        return Err(fail(
            engine,
            "InvalidCharacterError",
            "The token has a space in it",
        ));
    }
    Ok(text)
}

fn token_arguments(engine: &mut Engine, call: &Call, from: usize) -> Done<Vec<String>> {
    (from..call.count)
        .map(|place| token(engine, call, place))
        .collect()
}

fn store(
    engine: &mut Engine,
    (id, name): &(NodeId, String),
    words: &[String],
    must_exist: bool,
) -> Done<()> {
    if elements::attribute(engine, *id, name).is_none() && words.is_empty() && !must_exist {
        return Ok(());
    }
    elements::set(engine, *id, name, Some(&words.join(" ")))
}
