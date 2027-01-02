use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, method};

use super::classes::Sort;
use super::{
    bytes, held, inside, page, pairs, set_inside, string, text_argument, text_of, this_held, world,
};
use crate::address::Parts;

const WHOLE: usize = 0;
const PARAMETERS: usize = 1;

fn read(text: &str, base: Option<&str>) -> Option<String> {
    let base = match base {
        Some(base) => Some(Parts::read(base, None)?),
        None => None,
    };
    Parts::read(text, base.as_ref()).map(|parts| parts.whole())
}

fn given(engine: &mut Engine, call: &Call) -> Done<Option<String>> {
    let text = text_argument(engine, call, 0)?;
    let base = match engine.argument(call, 1) {
        Value::Undefined => None,
        base => Some(text_of(engine, base)?),
    };
    Ok(read(&text, base.as_deref()))
}

fn make(engine: &mut Engine, whole: &str) -> Value {
    let text = string(engine, whole);
    let link = held(engine, Sort::URL, Vec::from([text, Value::Undefined]));
    let parameters = pairs::for_link(engine, link, &Parts::of(whole).query);
    set_inside(engine, link, PARAMETERS, Value::Object(parameters));
    Value::Object(link)
}

pub fn construct(engine: &mut Engine, call: &Call) -> Done<Value> {
    match given(engine, call)? {
        Some(whole) => Ok(make(engine, &whole)),
        None => Err(engine.wrong("Invalid URL")),
    }
}

fn parts(engine: &mut Engine, link: ObjectRef) -> Done<Parts> {
    let whole = inside(engine, link, WHOLE);
    Ok(Parts::of(&text_of(engine, whole)?))
}

fn part(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let link = this_held(engine, call, Sort::URL)?;
    let text = parts(engine, link)?.part(name);
    Ok(string(engine, &text))
}

fn set_part(engine: &mut Engine, call: &Call, name: &str) -> Done<Value> {
    let link = this_held(engine, call, Sort::URL)?;
    let value = text_argument(engine, call, 0)?;
    let mut parts = parts(engine, link)?;
    parts.set_part(name, &value);
    let whole = string(engine, &parts.whole());
    set_inside(engine, link, WHOLE, whole);
    if name == "search" {
        renew(engine, link, &parts.query);
    }
    Ok(Value::Undefined)
}

fn renew(engine: &mut Engine, link: ObjectRef, query: &str) {
    if let Value::Object(known) = inside(engine, link, PARAMETERS) {
        let list = pairs::pairs_in(query.strip_prefix('?').unwrap_or(query));
        let list: Vec<pairs::Pair> = list
            .into_iter()
            .map(|(name, value)| (name, string(engine, &value)))
            .collect();
        pairs::write(engine, known, &list);
    }
}

pub fn set_query(engine: &mut Engine, link: ObjectRef, query: &str) -> Done<()> {
    let mut parts = parts(engine, link)?;
    parts.query = if query.is_empty() {
        String::new()
    } else {
        format!("?{query}")
    };
    let whole = string(engine, &parts.whole());
    set_inside(engine, link, WHOLE, whole);
    Ok(())
}

pub static PARTS: &[Native] = super::window::parted!(part set_part: "protocol" "username" "password" "host" "hostname" "port" "pathname" "search" "hash");

pub static LINK: &[Native] = &[
    method("get href", 0, |e, c| part(e, c, "href")),
    method("set href", 1, |e, c| {
        let link = this_held(e, c, Sort::URL)?;
        let text = text_argument(e, c, 0)?;
        let Some(whole) = read(&text, None) else {
            return Err(e.wrong("Invalid URL"));
        };
        let value = string(e, &whole);
        set_inside(e, link, WHOLE, value);
        renew(e, link, &Parts::of(&whole).query);
        Ok(Value::Undefined)
    }),
    method("get origin", 0, |e, c| part(e, c, "origin")),
    method("get searchParams", 0, |e, c| {
        let link = this_held(e, c, Sort::URL)?;
        Ok(inside(e, link, PARAMETERS))
    }),
    method("toString", 0, |e, c| part(e, c, "href")),
    method("toJSON", 0, |e, c| part(e, c, "href")),
];

pub static STATICS: &[Native] = &[
    method("canParse", 1, |e, c| {
        let whole = given(e, c)?;
        Ok(Value::Bool(whole.is_some()))
    }),
    method("parse", 1, |e, c| {
        let whole = given(e, c)?;
        Ok(whole.map_or(Value::Null, |whole| make(e, &whole)))
    }),
    method("createObjectURL", 1, |e, c| {
        let value = e.argument(c, 0);
        let Some((data, kind)) = bytes::of_blob(e, value) else {
            return Err(e.wrong("The argument is not a Blob"));
        };
        let origin = Parts::of(&world(e).address).origin();
        let address = format!("blob:{origin}/{}", super::secrets::name(e));
        e.heap.count(data.len());
        page(e).files.insert(address.clone(), (kind, data.into()));
        Ok(string(e, &address))
    }),
    method("revokeObjectURL", 1, |e, c| {
        let address = text_argument(e, c, 0)?;
        page(e).files.remove(&address);
        Ok(Value::Undefined)
    }),
];
