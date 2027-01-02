use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::shape::Flags;
use choscormobile_script::{Done, Engine, Native, method};

use super::classes::Sort;
use super::{inside, number_argument, option, set_inside, sort_of, string};

pub const TYPE: usize = 0;
pub const TARGET: usize = 1;
pub const CURRENT: usize = 2;
pub const PHASE: usize = 3;
pub const BUBBLES: usize = 4;
pub const CANCELABLE: usize = 5;
pub const COMPOSED: usize = 6;
pub const PREVENTED: usize = 7;
pub const TIME: usize = 8;
pub const TRUSTED: usize = 9;
pub const STATE: usize = 10;
pub const PATH: usize = 11;
pub const CORE: usize = 12;

static READ: Native = method("", 0, |engine, call| {
    let (place, sort) = (engine.data(call, 0), engine.data(call, 1));
    let Value::Object(object) = call.this else {
        return Err(engine.wrong("Illegal invocation"));
    };
    let wanted = super::classes::ALL[to_place(sort)];
    if !sort_of(engine, object).is_some_and(|sort| sort.is_a(wanted)) {
        return Err(engine.wrong("Illegal invocation"));
    }
    Ok(inside(engine, object, to_place(place)))
});

static WRITE: Native = method("", 1, |engine, call| {
    let place = to_place(engine.data(call, 0));
    let value = number_argument(engine, call, 0)?;
    if let Value::Object(object) = call.this {
        set_inside(engine, object, place, Value::Number(value));
    }
    Ok(Value::Undefined)
});

fn to_place(value: Value) -> usize {
    match value {
        Value::Number(number) => choscormobile_script::numbers::to_usize(number),
        _ => 0,
    }
}

fn own(sort: Sort) -> impl Iterator<Item = (&'static str, &'static str)> {
    let words = sort.class().details.split(' ');
    words
        .filter(|word| word.starts_with(|letter: char| letter.is_ascii_lowercase()))
        .map(|word| word.split_once(':').unwrap_or((word, "no")))
}

pub fn all(sort: Sort) -> Vec<(&'static str, &'static str)> {
    let mut chain: Vec<Sort> =
        core::iter::successors(Some(sort), |sort| sort.class().parent).collect();
    chain.reverse();
    chain.into_iter().flat_map(own).collect()
}

fn first(sort: Sort) -> usize {
    if sort.is_a(Sort::Event) { CORE } else { 0 }
}

fn plain(engine: &mut Engine, kind: &str) -> Value {
    match kind {
        "no" => Value::Bool(false),
        "null" => Value::Null,
        "text" => string(engine, ""),
        "undefined" => Value::Undefined,
        "list" => engine.array(Vec::new()),
        number => Value::Number(number.parse().unwrap_or(0.0)),
    }
}

pub fn add(engine: &mut Engine, class: ObjectRef, prototype: ObjectRef, sort: Sort) {
    for word in sort.class().details.split(' ') {
        if let Some((name, value)) = word.split_once(':')
            && name.starts_with(|letter: char| letter.is_ascii_uppercase())
        {
            let value = Value::Number(value.parse().unwrap_or(0.0));
            engine.add_value(class, name, value, Flags::LISTED);
            engine.add_value(prototype, name, value, Flags::LISTED);
        }
    }
    let before = all(sort).len() - own(sort).count();
    for (place, (name, _)) in own(sort).enumerate() {
        let data = [
            super::count(first(sort) + before + place),
            super::count(sort as usize),
        ];
        let get = Value::Object(engine.native(&READ, &data));
        let set = if sort == Sort::DOMRectReadOnly {
            Value::Object(engine.native(&WRITE, &data))
        } else {
            Value::Undefined
        };
        let pair = engine.accessor(get, set);
        let flags = Flags::OPEN.and(Flags::LISTED).and(Flags::ACCESSOR);
        engine.add_value(prototype, name, pair, flags);
    }
}

pub fn read(engine: &mut Engine, sort: Sort, options: Value) -> Done<Vec<Value>> {
    let mut values = Vec::new();
    for (name, kind) in all(sort) {
        let given = option(engine, options, name)?;
        let value = match (kind, given) {
            (_, Value::Undefined) => plain(engine, kind),
            ("no", given) => Value::Bool(engine.is_true(given)),
            ("text", given) => Value::Text(engine.to_text(given)?),
            ("null" | "undefined" | "list", given) => given,
            (_, given) => Value::Number(engine.to_number(given)?),
        };
        engine.keep(&[value]);
        values.push(value);
    }
    Ok(values)
}

pub fn place_of(sort: Sort, wanted: &str) -> Option<usize> {
    let place = all(sort).iter().position(|(name, _)| *name == wanted)?;
    Some(first(sort) + place)
}
