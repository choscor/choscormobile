use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, method, names, numbers};

use super::classes::Sort;
use super::{
    bytes, count, held, inside, links, node_or_null, set_inside, sort_of, string, text_of, wrapped,
};
use crate::dom::NodeId;
use crate::forms::{escaped, unescaped};

const OWNER: usize = 0;
const FIRST: usize = 1;

pub type Pair = (String, Value);

pub fn read(engine: &mut Engine, object: ObjectRef) -> Done<Vec<Pair>> {
    let values = match engine.heap.object_mut(object).held_mut() {
        Some(values) => values.get(FIRST..).unwrap_or_default().to_vec(),
        None => Vec::new(),
    };
    let mut pairs = Vec::new();
    for [name, value] in values.as_chunks().0 {
        pairs.push((text_of(engine, *name)?, *value));
    }
    Ok(pairs)
}

pub fn texts(engine: &mut Engine, object: ObjectRef) -> Done<Vec<(String, String)>> {
    let pairs = read(engine, object)?;
    let mut out = Vec::new();
    for (name, value) in pairs {
        out.push((name, text_of(engine, value)?));
    }
    Ok(out)
}

pub fn write(engine: &mut Engine, object: ObjectRef, pairs: &[Pair]) {
    let mut values = Vec::from([inside(engine, object, OWNER)]);
    for (name, value) in pairs {
        let name = string(engine, name);
        values.extend([name, *value]);
    }
    engine.heap.count(pairs.len() * 32);
    if let Some(held) = engine.heap.object_mut(object).held_mut() {
        *held = values;
    }
}

pub fn make(engine: &mut Engine, sort: Sort, owner: Value, pairs: &[Pair]) -> ObjectRef {
    let object = held(engine, sort, Vec::from([owner]));
    write(engine, object, pairs);
    object
}

pub fn make_of_texts(engine: &mut Engine, sort: Sort, pairs: &[(String, String)]) -> ObjectRef {
    let pairs: Vec<Pair> = pairs
        .iter()
        .map(|(name, value)| (name.clone(), string(engine, value)))
        .collect();
    make(engine, sort, Value::Undefined, &pairs)
}

pub fn lock(engine: &mut Engine, headers: ObjectRef) {
    set_inside(engine, headers, OWNER, Value::Bool(true));
}

fn this(engine: &mut Engine, call: &Call) -> Done<(ObjectRef, Sort, Vec<Pair>)> {
    if let Value::Object(object) = call.this
        && let Some(sort) = sort_of(engine, object)
        && matches!(sort, Sort::Headers | Sort::URLSearchParams | Sort::FormData)
    {
        let pairs = read(engine, object)?;
        return Ok((object, sort, pairs));
    }
    Err(engine.wrong("Illegal invocation"))
}

fn save(engine: &mut Engine, object: ObjectRef, sort: Sort, pairs: &[Pair]) -> Done<Value> {
    if sort == Sort::Headers && inside(engine, object, OWNER) == Value::Bool(true) {
        return Err(engine.wrong("These headers can't be changed"));
    }
    write(engine, object, pairs);
    if let Value::Object(owner) = inside(engine, object, OWNER) {
        let query = query_of(engine, object)?;
        links::set_query(engine, owner, &query)?;
    }
    Ok(Value::Undefined)
}

fn name(engine: &mut Engine, call: &Call, sort: Sort) -> Done<String> {
    let name = super::text_argument(engine, call, 0)?;
    if sort == Sort::Headers {
        return header_name(engine, &name);
    }
    Ok(name)
}

pub fn header_name(engine: &mut Engine, name: &str) -> Done<String> {
    let is_allowed =
        |letter: char| letter.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(letter);
    if name.is_empty() || !name.chars().all(is_allowed) {
        return Err(engine.wrong("This is not the name of a header"));
    }
    Ok(name.to_ascii_lowercase())
}

pub fn header_value(engine: &mut Engine, value: Value) -> Done<String> {
    let text = text_of(engine, value)?;
    let text = text.trim_matches([' ', '\t', '\r', '\n']);
    if text
        .chars()
        .any(|letter| matches!(letter, '\0' | '\r' | '\n') || u32::from(letter) > 0xFF)
    {
        return Err(engine.wrong("This is not the value of a header"));
    }
    Ok(text.into())
}

fn value(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Value> {
    if call.count < 2 {
        return Err(engine.wrong("2 arguments required, but fewer are present"));
    }
    let value = engine.argument(call, 1);
    if sort == Sort::Headers {
        let value = header_value(engine, value)?;
        return Ok(string(engine, &value));
    }
    if sort == Sort::FormData
        && let Value::Object(object) = value
        && sort_of(engine, object).is_some_and(|sort| sort.is_a(Sort::Blob))
    {
        let name = if call.count > 2 {
            Some(super::text_argument(engine, call, 2)?)
        } else {
            None
        };
        return Ok(bytes::as_file(engine, object, name.as_deref()));
    }
    engine.to_text(value).map(Value::Text)
}

fn joined(engine: &mut Engine, pairs: &[Pair], name: &str) -> Done<Value> {
    let mut found: Option<String> = None;
    for (known, value) in pairs {
        if known == name {
            let value = text_of(engine, *value)?;
            found = Some(match found {
                Some(before) => alloc::format!("{before}, {value}"),
                None => value,
            });
        }
    }
    Ok(super::maybe_string(engine, found.as_deref()))
}

pub fn header(engine: &mut Engine, headers: ObjectRef, name: &str) -> Done<Option<String>> {
    let pairs = read(engine, headers)?;
    match joined(engine, &pairs, name)? {
        Value::Null => Ok(None),
        value => text_of(engine, value).map(Some),
    }
}

fn shown(engine: &mut Engine, object: ObjectRef) -> Done<Vec<Pair>> {
    let pairs = read(engine, object)?;
    if sort_of(engine, object) != Some(Sort::Headers) {
        return Ok(pairs);
    }
    let mut known: Vec<&String> = pairs.iter().map(|(name, _)| name).collect();
    known.sort();
    known.dedup();
    let mut out = Vec::new();
    for name in known {
        if name == "set-cookie" {
            out.extend(pairs.iter().filter(|(known, _)| known == name).cloned());
        } else {
            out.push((name.clone(), joined(engine, &pairs, name)?));
        }
    }
    Ok(out)
}

#[derive(Clone, Copy)]
enum Part {
    Names,
    Values,
    Both,
}

fn walk(engine: &mut Engine, call: &Call, part: Part) -> Done<Value> {
    this(engine, call)?;
    let held = Vec::from([call.this, Value::Number(0.0), count(part as usize)]);
    Ok(Value::Object(super::held(engine, Sort::PairIterator, held)))
}

pub static WALK: &[Native] = &[method("next", 0, |e, c| {
    let walk = super::this_held(e, c, Sort::PairIterator)?;
    let (Value::Object(object), Value::Number(at), part) =
        (inside(e, walk, 0), inside(e, walk, 1), inside(e, walk, 2))
    else {
        return Ok(e.result(Value::Undefined, true));
    };
    let place = numbers::to_u32(at) as usize;
    let Some((name, value)) = shown(e, object)?.into_iter().nth(place) else {
        return Ok(e.result(Value::Undefined, true));
    };
    set_inside(e, walk, 1, Value::Number(at + 1.0));
    let name = string(e, &name);
    let found = if part == count(Part::Names as usize) {
        name
    } else if part == count(Part::Values as usize) {
        value
    } else {
        e.array(Vec::from([name, value]))
    };
    Ok(e.result(found, false))
})];

pub static PAIRS: &[Native] = &[
    method("append", 2, |e, c| {
        let (object, sort, mut pairs) = this(e, c)?;
        let (name, value) = (name(e, c, sort)?, value(e, c, sort)?);
        pairs.push((name, value));
        save(e, object, sort, &pairs)
    }),
    method("set", 2, |e, c| {
        let (object, sort, mut pairs) = this(e, c)?;
        let (name, value) = (name(e, c, sort)?, value(e, c, sort)?);
        let place = pairs.iter().position(|(known, _)| *known == name);
        match place {
            Some(place) => {
                pairs[place].1 = value;
                let mut at = 0;
                pairs.retain(|(known, _)| {
                    at += 1;
                    *known != name || at == place + 1
                });
            }
            None => pairs.push((name, value)),
        }
        save(e, object, sort, &pairs)
    }),
    method("delete", 1, |e, c| {
        let (object, sort, pairs) = this(e, c)?;
        let name = name(e, c, sort)?;
        let wanted = only(e, c, sort)?;
        let mut left = Vec::new();
        for (known, value) in pairs {
            if known != name || !is_wanted(e, wanted.as_deref(), value)? {
                left.push((known, value));
            }
        }
        save(e, object, sort, &left)
    }),
    method("has", 1, |e, c| {
        let (_, sort, pairs) = this(e, c)?;
        let name = name(e, c, sort)?;
        let wanted = only(e, c, sort)?;
        for (known, value) in pairs {
            if known == name && is_wanted(e, wanted.as_deref(), value)? {
                return Ok(Value::Bool(true));
            }
        }
        Ok(Value::Bool(false))
    }),
    method("get", 1, |e, c| {
        let (_, sort, pairs) = this(e, c)?;
        let name = name(e, c, sort)?;
        if sort == Sort::Headers {
            return joined(e, &pairs, &name);
        }
        let found = pairs.iter().find(|(known, _)| *known == name);
        Ok(found.map_or(Value::Null, |(_, value)| *value))
    }),
    method("forEach", 1, |e, c| {
        let work = e.argument(c, 0);
        let (work, this) = (e.callable(work)?, e.argument(c, 1));
        let (object, ..) = self::this(e, c)?;
        let mut place = 0;
        while let Some((name, value)) = shown(e, object)?.into_iter().nth(place) {
            let name = string(e, &name);
            e.keep(&[name, value]);
            e.call(work, this, &[value, name, c.this])?;
            place += 1;
        }
        Ok(Value::Undefined)
    }),
    method("keys", 0, |e, c| walk(e, c, Part::Names)),
    method("values", 0, |e, c| walk(e, c, Part::Values)),
    method("entries", 0, |e, c| walk(e, c, Part::Both)),
    method("[Symbol.iterator]", 0, |e, c| walk(e, c, Part::Both)),
];

pub static ALL: &[Native] = &[method("getAll", 1, |e, c| {
    let (_, sort, pairs) = this(e, c)?;
    let name = name(e, c, sort)?;
    let found = pairs.into_iter().filter(|(known, _)| *known == name);
    let found = found.map(|(_, value)| value).collect();
    Ok(e.array(found))
})];

pub static HEADERS: &[Native] = &[method("getSetCookie", 0, |e, c| {
    let (_, _, pairs) = this(e, c)?;
    let found = pairs.into_iter().filter(|(known, _)| known == "set-cookie");
    let found = found.map(|(_, value)| value).collect();
    Ok(e.array(found))
})];

pub static PARAMETERS: &[Native] = &[
    method("get size", 0, |e, c| {
        let (_, _, pairs) = this(e, c)?;
        Ok(count(pairs.len()))
    }),
    method("sort", 0, |e, c| {
        let (object, sort, mut pairs) = this(e, c)?;
        pairs.sort_by(|(one, _), (two, _)| one.encode_utf16().cmp(two.encode_utf16()));
        save(e, object, sort, &pairs)
    }),
    method("toString", 0, |e, c| {
        let (object, ..) = this(e, c)?;
        let query = query_of(e, object)?;
        Ok(string(e, &query))
    }),
];

fn only(engine: &mut Engine, call: &Call, sort: Sort) -> Done<Option<String>> {
    match engine.argument(call, 1) {
        Value::Undefined => Ok(None),
        value if sort == Sort::URLSearchParams => text_of(engine, value).map(Some),
        _ => Ok(None),
    }
}

fn is_wanted(engine: &mut Engine, wanted: Option<&str>, value: Value) -> Done<bool> {
    let Some(wanted) = wanted else {
        return Ok(true);
    };
    Ok(text_of(engine, value)? == wanted)
}

pub fn query_of(engine: &mut Engine, object: ObjectRef) -> Done<String> {
    let pairs = texts(engine, object)?;
    Ok(query(&pairs))
}

pub fn query(pairs: &[(String, String)]) -> String {
    let pairs: Vec<String> = pairs
        .iter()
        .map(|(name, value)| alloc::format!("{}={}", escaped(name), escaped(value)))
        .collect();
    pairs.join("&")
}

pub fn pairs_in(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (name, value) = part.split_once('=').unwrap_or((part, ""));
            (unescaped(name), unescaped(value))
        })
        .collect()
}

fn given(engine: &mut Engine, init: Value) -> Done<Vec<(Value, Value)>> {
    let Value::Object(object) = init else {
        return Err(engine.wrong("This is neither a list nor an object"));
    };
    let mut out = Vec::new();
    if engine.method_of(init, names::ITERATOR)?.is_some() {
        let mut found = Vec::new();
        engine.each(init, |engine, pair| {
            let mut both = Vec::new();
            engine.each(pair, |_, value| {
                both.push(value);
                Ok(true)
            })?;
            let &[name, value] = both.as_slice() else {
                return Err(engine.wrong("A pair needs a name and a value"));
            };
            let (name, value) = (engine.to_text(name)?, engine.to_text(value)?);
            found.push((Value::Text(name), Value::Text(value)));
            Ok(true)
        })?;
        out.extend(found);
    } else {
        for key in engine.listed_keys(object)? {
            let name = engine.key_value(key);
            let name = text_of(engine, name)?;
            let value = engine.get(init, key)?;
            let value = Value::Text(engine.to_text(value)?);
            let name = string(engine, &name);
            match out.iter_mut().find(|(known, _)| *known == name) {
                Some(known) => known.1 = value,
                None => out.push((name, value)),
            }
        }
    }
    Ok(out)
}

pub fn new_headers(engine: &mut Engine, init: Value) -> Done<ObjectRef> {
    let mut pairs = Vec::new();
    if init != Value::Undefined {
        for (name, value) in given(engine, init)? {
            let name = text_of(engine, name)?;
            let name = header_name(engine, &name)?;
            let value = header_value(engine, value)?;
            pairs.push((name, value));
        }
    }
    Ok(make_of_texts(engine, Sort::Headers, &pairs))
}

pub fn new_parameters(engine: &mut Engine, init: Value) -> Done<ObjectRef> {
    let mut pairs = Vec::new();
    match init {
        Value::Undefined => {}
        Value::Object(_) => {
            for (name, value) in given(engine, init)? {
                pairs.push((text_of(engine, name)?, text_of(engine, value)?));
            }
        }
        _ => {
            let text = text_of(engine, init)?;
            pairs = pairs_in(text.strip_prefix('?').unwrap_or(&text));
        }
    }
    Ok(make_of_texts(engine, Sort::URLSearchParams, &pairs))
}

pub fn new_form_data(engine: &mut Engine, call: &Call) -> Done<ObjectRef> {
    let form = match engine.argument(call, 0) {
        Value::Undefined => None,
        value => match wrapped(engine, value) {
            Some(id) => Some(id),
            None => return Err(engine.wrong("The argument is not a form")),
        },
    };
    let button = node_or_null(engine, call, 1)?;
    let entries = form.map_or_else(Vec::new, |form| entries_of(engine, form, button));
    Ok(make_of_texts(engine, Sort::FormData, &entries))
}

fn entries_of(engine: &mut Engine, form: NodeId, button: Option<NodeId>) -> Vec<(String, String)> {
    super::page(engine).entries(form, button.unwrap_or(form))
}

pub fn for_link(engine: &mut Engine, link: ObjectRef, query: &str) -> ObjectRef {
    let pairs = pairs_in(query.strip_prefix('?').unwrap_or(query));
    let object = make_of_texts(engine, Sort::URLSearchParams, &pairs);
    set_inside(engine, object, OWNER, Value::Object(link));
    object
}
