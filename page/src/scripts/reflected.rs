use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::shape::Flags;
use choscormobile_script::{Engine, Native, method, numbers};

use super::{elements, page, string, text_of, this_node};
use crate::address;

static READ: Native = method("", 0, |e, c| {
    let id = this_node(e, c)?;
    let (kind, name) = (e.data(c, 0), e.data(c, 1));
    let name = text_of(e, name)?;
    let value = elements::attribute(e, id, &name);
    Ok(match letter(kind) {
        '?' => Value::Bool(value.is_some()),
        '#' => {
            let found = value.and_then(|text| whole(&text));
            found.map_or_else(|| e.data(c, 2), |found| Value::Number(found.into()))
        }
        '@' => {
            let is_link = elements::this_element(e, id).is("a") && value.is_some();
            let value = value.unwrap_or_default();
            let whole = address::join(&page(e).address, &value);
            let whole = whole.filter(|_| is_link || !value.is_empty());
            string(e, whole.as_deref().unwrap_or(&value))
        }
        '~' => value.map_or(Value::Null, |value| string(e, &value)),
        _ => string(e, &value.unwrap_or_default()),
    })
});

static WRITE: Native = method("", 1, |e, c| {
    let id = this_node(e, c)?;
    let (kind, name) = (e.data(c, 0), e.data(c, 1));
    let name = text_of(e, name)?;
    let given = e.argument(c, 0);
    let value: Option<Rc<str>> = match letter(kind) {
        '?' => e.is_true(given).then(|| Rc::from("")),
        '#' => {
            let number = numbers::to_i32(e.to_number(given)?);
            Some(Rc::from(format!("{number}")))
        }
        '~' if given.is_nothing() => None,
        _ => Some(Rc::from(text_of(e, given)?)),
    };
    elements::set(e, id, &name, value.as_deref())?;
    Ok(Value::Undefined)
});

fn letter(value: Value) -> char {
    match value {
        Value::Number(number) => char::from_u32(numbers::to_u32(number)).unwrap_or(' '),
        _ => ' ',
    }
}

pub fn whole(text: &str) -> Option<i32> {
    let text = text.trim_ascii_start();
    let sign = usize::from(text.starts_with(['-', '+']));
    let digits = text.bytes().skip(sign).take_while(u8::is_ascii_digit);
    let end = sign + digits.count();
    text.get(..end)?.parse().ok()
}

pub fn add(engine: &mut Engine, prototype: ObjectRef, details: &'static str) {
    for word in details.split_ascii_whitespace() {
        let kind = word.chars().next().filter(|mark| "?#@~".contains(*mark));
        let word = word.trim_start_matches(['?', '#', '@', '~']);
        let (name, rest) = word.split_once('=').unwrap_or((word, ""));
        let (attribute, other) = rest.split_once(':').unwrap_or((rest, "0"));
        let attribute = if !attribute.is_empty() {
            String::from(attribute)
        } else if let Some(name) = name.strip_prefix("aria") {
            format!("aria-{}", name.to_ascii_lowercase())
        } else {
            name.to_ascii_lowercase()
        };
        let attribute = string(engine, &attribute);
        let data: Vec<Value> = Vec::from([
            Value::Number(u32::from(kind.unwrap_or(' ')).into()),
            attribute,
            Value::Number(other.parse().unwrap_or(0.0)),
        ]);
        let get = Value::Object(engine.native(&READ, &data));
        let set = Value::Object(engine.native(&WRITE, &data));
        let pair = engine.accessor(get, set);
        let flags = Flags::OPEN.and(Flags::LISTED).and(Flags::ACCESSOR);
        engine.add_value(prototype, name, pair, flags);
    }
}
