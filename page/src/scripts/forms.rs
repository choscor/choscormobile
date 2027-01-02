use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::shape::Flags;
use choscormobile_script::{Call, Done, Engine, Native, method, numbers};

use super::classes::Sort;
use super::collections::{self, Filter};
use super::{
    Action, bool_argument, count, document, elements, events, fail, maybe_wrap, nodes, page,
    string, text_argument, text_of, this_node, timers, world, wrap, wrapped,
};
use crate::css::selectors::input_kind;
use crate::dom::{Document, NodeId, Space};
use crate::forms;

pub use crate::forms::{form_of, labelled};

type Found = Done<Value>;

fn list(engine: &mut Engine, call: &Call, sort: Sort, filter: Filter) -> Found {
    let id = this_node(engine, call)?;
    Ok(Value::Object(collections::live(
        engine, sort, id, filter, "",
    )))
}

fn child(engine: &mut Engine, call: &Call, name: &str) -> Found {
    nodes::near(engine, call, |d, id| named_child(d, id, name))
}

fn named_child(document: &Document, id: NodeId, name: &str) -> Option<NodeId> {
    document.children(id).find(|child| {
        document
            .element(*child)
            .is_some_and(|element| element.is(name))
    })
}

fn made_child(engine: &mut Engine, call: &Call, name: &str) -> Found {
    let id = this_node(engine, call)?;
    if let Some(known) = named_child(document(engine), id, name) {
        return Ok(wrap(engine, known));
    }
    let new = elements::make(engine, name, Space::Html);
    let held = document(engine);
    let before = match name {
        "caption" => held.node(id).first,
        "thead" => held.children(id).find(|child| {
            held.element(*child)
                .is_some_and(|element| !element.is("caption") && !element.is("colgroup"))
        }),
        _ => None,
    };
    nodes::put(engine, id, new, before)?;
    Ok(wrap(engine, new))
}

fn without_child(engine: &mut Engine, call: &Call, name: &str) -> Found {
    let id = this_node(engine, call)?;
    if let Some(known) = named_child(document(engine), id, name) {
        nodes::remove(engine, known);
    }
    Ok(Value::Undefined)
}

pub static TABLE: &[Native] = &[
    method("get caption", 0, |e, c| child(e, c, "caption")),
    method("get tHead", 0, |e, c| child(e, c, "thead")),
    method("get tFoot", 0, |e, c| child(e, c, "tfoot")),
    method("createCaption", 0, |e, c| made_child(e, c, "caption")),
    method("createTHead", 0, |e, c| made_child(e, c, "thead")),
    method("createTFoot", 0, |e, c| made_child(e, c, "tfoot")),
    method("deleteCaption", 0, |e, c| without_child(e, c, "caption")),
    method("deleteTHead", 0, |e, c| without_child(e, c, "thead")),
    method("deleteTFoot", 0, |e, c| without_child(e, c, "tfoot")),
    method("createTBody", 0, |e, c| {
        let id = this_node(e, c)?;
        let new = elements::make(e, "tbody", Space::Html);
        let last = collections::find(document(e), id, Filter::Bodies, "").pop();
        let before = last.and_then(|last| document(e).node(last).next);
        nodes::put(e, id, new, before)?;
        Ok(wrap(e, new))
    }),
    method("get tBodies", 0, |e, c| {
        list(e, c, Sort::HTMLCollection, Filter::Bodies)
    }),
    method("get rows", 0, |e, c| {
        list(e, c, Sort::HTMLCollection, Filter::Rows)
    }),
    method("insertRow", 0, |e, c| {
        let id = this_node(e, c)?;
        let rows = collections::find(document(e), id, Filter::Rows, "");
        let place = place_in(e, c, rows.len(), true)?;
        let row = elements::make(e, "tr", Space::Html);
        let (parent, before) = if let Some(near) = rows.get(place).or(rows.last()) {
            let node = document(e).node(*near);
            let parent = node.parent.unwrap_or(id);
            (parent, (place < rows.len()).then_some(*near))
        } else {
            let bodies = collections::find(document(e), id, Filter::Bodies, "");
            let body = if let Some(body) = bodies.last() {
                *body
            } else {
                let body = elements::make(e, "tbody", Space::Html);
                nodes::put(e, id, body, None)?;
                body
            };
            (body, None)
        };
        nodes::put(e, parent, row, before)?;
        Ok(wrap(e, row))
    }),
    method("deleteRow", 1, |e, c| delete_at(e, c, Filter::Rows)),
];

pub static SECTION: &[Native] = &[
    method("get rows", 0, |e, c| {
        list(e, c, Sort::HTMLCollection, Filter::OwnRows)
    }),
    method("insertRow", 0, |e, c| {
        insert_at(e, c, Filter::OwnRows, "tr")
    }),
    method("deleteRow", 1, |e, c| delete_at(e, c, Filter::OwnRows)),
];

pub static ROW: &[Native] = &[
    method("get cells", 0, |e, c| {
        list(e, c, Sort::HTMLCollection, Filter::Cells)
    }),
    method("insertCell", 0, |e, c| insert_at(e, c, Filter::Cells, "td")),
    method("deleteCell", 1, |e, c| delete_at(e, c, Filter::Cells)),
    method("get rowIndex", 0, |e, c| {
        let id = this_node(e, c)?;
        let held = document(e);
        let table = held
            .up(id)
            .skip(1)
            .take(2)
            .find(|at| held.element(*at).is_some_and(|element| element.is("table")));
        let rows = table.map(|table| collections::find(held, table, Filter::Rows, ""));
        Ok(place_among(rows, id))
    }),
    method("get sectionRowIndex", 0, |e, c| {
        place_under(e, c, Filter::OwnRows)
    }),
];

pub static CELL: &[Native] = &[method("get cellIndex", 0, |e, c| {
    place_under(e, c, Filter::Cells)
})];

fn place_among(all: Option<Vec<NodeId>>, id: NodeId) -> Value {
    let place = all.and_then(|all| all.iter().position(|at| *at == id));
    place.map_or(Value::Number(-1.0), count)
}

fn place_under(engine: &mut Engine, call: &Call, filter: Filter) -> Found {
    let id = this_node(engine, call)?;
    let held = document(engine);
    let all = held
        .parent(id)
        .map(|parent| collections::find(held, parent, filter, ""));
    Ok(place_among(all, id))
}

fn place_in(engine: &mut Engine, call: &Call, length: usize, has_end: bool) -> Done<usize> {
    let place = match engine.argument(call, 0) {
        Value::Undefined if has_end => -1,
        value => numbers::to_i32(engine.to_number(value)?),
    };
    if place == -1 {
        return Ok(length.saturating_sub(usize::from(!has_end)));
    }
    match usize::try_from(place) {
        Ok(place) if place < length + usize::from(has_end) => Ok(place),
        _ => Err(fail(engine, "IndexSizeError", "There is no such place")),
    }
}

fn insert_at(engine: &mut Engine, call: &Call, filter: Filter, name: &str) -> Found {
    let id = this_node(engine, call)?;
    let all = collections::find(document(engine), id, filter, "");
    let place = place_in(engine, call, all.len(), true)?;
    let new = elements::make(engine, name, Space::Html);
    nodes::put(engine, id, new, all.get(place).copied())?;
    Ok(wrap(engine, new))
}

fn delete_at(engine: &mut Engine, call: &Call, filter: Filter) -> Found {
    let id = this_node(engine, call)?;
    let all = collections::find(document(engine), id, filter, "");
    let place = place_in(engine, call, all.len(), false)?;
    if let Some(found) = all.get(place) {
        nodes::remove(engine, *found);
    }
    Ok(Value::Undefined)
}

pub static FORM: &[Native] = &[
    method("get elements", 0, |e, c| {
        list(e, c, Sort::HTMLFormControlsCollection, Filter::Elements)
    }),
    method("get length", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(count(
            collections::find(document(e), id, Filter::Elements, "").len(),
        ))
    }),
    method("submit", 0, |e, c| {
        let id = this_node(e, c)?;
        world(e).actions.push(Action::Submit(id, id));
        Ok(Value::Undefined)
    }),
    method("requestSubmit", 0, |e, c| {
        let id = this_node(e, c)?;
        let button = e.argument(c, 0);
        let button = wrapped(e, button).unwrap_or(id);
        submit(e, id, button)?;
        Ok(Value::Undefined)
    }),
    method("reset", 0, |e, c| {
        let id = this_node(e, c)?;
        reset(e, id)?;
        Ok(Value::Undefined)
    }),
    method("checkValidity", 0, |e, c| {
        let id = this_node(e, c)?;
        let wrong = wrong_in(e, id)?;
        Ok(Value::Bool(wrong.is_none()))
    }),
    method("reportValidity", 0, |e, c| {
        let id = this_node(e, c)?;
        let wrong = wrong_in(e, id)?;
        if let Some(wrong) = wrong {
            world(e).actions.push(Action::Reveal(wrong));
        }
        Ok(Value::Bool(wrong.is_none()))
    }),
    method("get action", 0, |e, c| form_address(e, c, "action")),
    method("set action", 1, |e, c| set_text(e, c, "action")),
    method("get method", 0, |e, c| {
        one_of(e, c, "method", &["get", "post", "dialog"], "get")
    }),
    method("set method", 1, |e, c| set_text(e, c, "method")),
    method("get enctype", 0, |e, c| {
        one_of(e, c, "enctype", KINDS, KINDS[0])
    }),
    method("set enctype", 1, |e, c| set_text(e, c, "enctype")),
    method("get encoding", 0, |e, c| {
        one_of(e, c, "enctype", KINDS, KINDS[0])
    }),
    method("set encoding", 1, |e, c| set_text(e, c, "enctype")),
];

const KINDS: &[&str] = &[
    "application/x-www-form-urlencoded",
    "multipart/form-data",
    "text/plain",
];

fn form_address(engine: &mut Engine, call: &Call, name: &str) -> Found {
    let id = this_node(engine, call)?;
    let value = elements::attribute(engine, id, name).unwrap_or_default();
    let address = world(engine).address.clone();
    let base = page(engine).address.clone();
    let whole = if value.is_empty() {
        Some(address)
    } else {
        crate::address::join(&base, &value)
    };
    Ok(string(engine, whole.as_deref().unwrap_or(&value)))
}

fn set_text(engine: &mut Engine, call: &Call, name: &str) -> Found {
    let id = this_node(engine, call)?;
    let text = text_argument(engine, call, 0)?;
    elements::set(engine, id, name, Some(&text))?;
    Ok(Value::Undefined)
}

fn one_of(engine: &mut Engine, call: &Call, name: &str, known: &[&str], other: &str) -> Found {
    let id = this_node(engine, call)?;
    let value = elements::attribute(engine, id, name).unwrap_or_default();
    let value = value.to_ascii_lowercase();
    let is_known = known.contains(&value.as_str());
    Ok(string(engine, if is_known { &value } else { other }))
}

pub static LABEL: &[Native] = &[method("get control", 0, |e, c| nodes::near(e, c, labelled))];

pub static OWNED: &[Native] = &[method("get form", 0, |e, c| nodes::near(e, c, form_of))];

const INPUT_KINDS: &[&str] = &[
    "text",
    "hidden",
    "search",
    "tel",
    "url",
    "email",
    "password",
    "date",
    "month",
    "week",
    "time",
    "datetime-local",
    "number",
    "range",
    "color",
    "checkbox",
    "radio",
    "file",
    "submit",
    "image",
    "reset",
    "button",
];

fn kind_of(engine: &mut Engine, id: NodeId) -> String {
    let kind = elements::element(engine, id).map(input_kind);
    kind.filter(|kind| INPUT_KINDS.contains(&kind.as_str()))
        .unwrap_or_else(|| "text".into())
}

fn tidied(kind: &str, text: &str) -> String {
    match kind {
        "text" | "search" | "tel" | "password" | "url" | "email" => {
            let plain = text.replace(['\n', '\r'], "");
            if matches!(kind, "url" | "email") {
                plain.trim().into()
            } else {
                plain
            }
        }
        "number" if text.trim().parse::<f64>().is_err() => String::new(),
        "range" => {
            let number = text.trim().parse::<f64>().unwrap_or(50.0);
            format!("{number}")
        }
        _ => text.into(),
    }
}

pub static INPUT: &[Native] = &[
    method("get type", 0, |e, c| {
        let id = this_node(e, c)?;
        let kind = kind_of(e, id);
        Ok(string(e, &kind))
    }),
    method("set type", 1, |e, c| set_text(e, c, "type")),
    method("get value", 0, |e, c| {
        let id = this_node(e, c)?;
        let kind = kind_of(e, id);
        let has_value = elements::attribute(e, id, "value").is_some();
        let text = match kind.as_str() {
            "checkbox" | "radio" if !has_value => "on".into(),
            "file" => String::new(),
            _ => tidied(&kind, &page(e).value_of(id)),
        };
        Ok(string(e, &text))
    }),
    method("set value", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = nothing_or_text(e, c)?;
        let kind = kind_of(e, id);
        match kind.as_str() {
            "hidden" | "submit" | "image" | "reset" | "button" | "checkbox" | "radio" => {
                elements::set(e, id, "value", Some(&text))?;
            }
            "file" => {}
            kind => write(e, id, &tidied(kind, &text)),
        }
        Ok(Value::Undefined)
    }),
    method("get checked", 0, |e, c| {
        let id = this_node(e, c)?;
        let element = elements::element(e, id).cloned();
        let set = page(e).situation.checked.get(&id).copied();
        let is_checked = set.unwrap_or_else(|| {
            element.is_some_and(|element| element.attribute("checked").is_some())
        });
        Ok(Value::Bool(is_checked))
    }),
    method("set checked", 1, |e, c| {
        let id = this_node(e, c)?;
        let is_on = bool_argument(e, c, 0);
        page(e).check(id, is_on);
        Ok(Value::Undefined)
    }),
    method("get indeterminate", 0, |e, c| {
        let Value::Object(own) = c.this else {
            return Ok(Value::Bool(false));
        };
        Ok(super::slot(e, own, super::Key::Extra).unwrap_or(Value::Bool(false)))
    }),
    method("set indeterminate", 1, |e, c| {
        if let Value::Object(own) = c.this {
            let value = Value::Bool(bool_argument(e, c, 0));
            super::set_slot(e, own, super::Key::Extra, value);
        }
        Ok(Value::Undefined)
    }),
    method("get files", 0, |_, _| Ok(Value::Null)),
    method("get list", 0, |e, c| {
        let id = this_node(e, c)?;
        let Some(name) = elements::attribute(e, id, "list") else {
            return Ok(Value::Null);
        };
        nodes::near(e, c, |d, _| {
            d.descendants(Document::ROOT).find(|at| {
                d.element(*at).is_some_and(|element| {
                    element.is("datalist") && element.attribute("id") == Some(&name)
                })
            })
        })
    }),
    method("get valueAsNumber", 0, |e, c| {
        let id = this_node(e, c)?;
        let number = page(e).value_of(id).trim().parse::<f64>();
        Ok(Value::Number(number.unwrap_or(f64::NAN)))
    }),
    method("set valueAsNumber", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        write(e, id, &text);
        Ok(Value::Undefined)
    }),
    method("stepUp", 0, |e, c| step(e, c, 1.0)),
    method("stepDown", 0, |e, c| step(e, c, -1.0)),
    method("showPicker", 0, |_, _| Ok(Value::Undefined)),
];

fn nothing_or_text(engine: &mut Engine, call: &Call) -> Done<String> {
    match engine.argument(call, 0) {
        Value::Null => Ok(String::new()),
        value => text_of(engine, value),
    }
}

fn write(engine: &mut Engine, id: NodeId, text: &str) {
    engine.heap.count(text.len());
    let end = text.encode_utf16().count();
    page(engine).write(id, text);
    let world = world(engine);
    world.picked.insert(id, (end, end));
    world.actions.push(Action::Write(id));
}

fn step(engine: &mut Engine, call: &Call, sign: f64) -> Found {
    let id = this_node(engine, call)?;
    let times = match engine.argument(call, 0) {
        Value::Undefined => 1.0,
        value => engine.to_number(value)?,
    };
    let mut number = |name: &str| {
        let value = elements::attribute(engine, id, name);
        value.and_then(|value| value.trim().parse::<f64>().ok())
    };
    let step = number("step").filter(|step| *step > 0.0).unwrap_or(1.0);
    let (least, most) = (number("min"), number("max"));
    let now = page(engine).value_of(id).trim().parse::<f64>();
    let new = now.unwrap_or(0.0) + sign * times * step;
    let new = new
        .max(least.unwrap_or(f64::MIN))
        .min(most.unwrap_or(f64::MAX));
    write(engine, id, &numbers::text_of(new));
    Ok(Value::Undefined)
}

pub static CONTROL: &[Native] = &[
    method("get labels", 0, |e, c| {
        list(e, c, Sort::NodeList, Filter::Labels)
    }),
    method("get willValidate", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(Value::Bool(validity(e, id).is_some()))
    }),
    method("get validity", 0, |e, c| {
        let id = this_node(e, c)?;
        let made = e.new_object();
        let problems = problems(e, id);
        for name in [
            "valueMissing",
            "typeMismatch",
            "patternMismatch",
            "tooLong",
            "tooShort",
            "rangeUnderflow",
            "rangeOverflow",
            "stepMismatch",
            "badInput",
            "customError",
        ] {
            let has = Value::Bool(problems.contains(&name));
            e.add_value(made, name, has, Flags::ALL);
        }
        let is_valid = Value::Bool(problems.is_empty());
        e.add_value(made, "valid", is_valid, Flags::ALL);
        Ok(Value::Object(made))
    }),
    method("get validationMessage", 0, |e, c| {
        let id = this_node(e, c)?;
        let own = page(e).situation.problems.get(&id).cloned();
        let text = match (own, problems(e, id).first()) {
            (Some(own), _) => own,
            (None, Some(&"valueMissing")) => "Please fill out this field.".into(),
            (None, Some(_)) => "Please enter a valid value.".into(),
            (None, None) => String::new(),
        };
        Ok(string(e, &text))
    }),
    method("setCustomValidity", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        let page = page(e);
        if text.is_empty() {
            page.situation.problems.remove(&id);
        } else {
            page.situation.problems.insert(id, text);
        }
        page.touch();
        Ok(Value::Undefined)
    }),
    method("checkValidity", 0, |e, c| {
        let id = this_node(e, c)?;
        check(e, id).map(Value::Bool)
    }),
    method("reportValidity", 0, |e, c| {
        let id = this_node(e, c)?;
        let is_valid = check(e, id)?;
        if !is_valid {
            world(e).actions.push(Action::Reveal(id));
        }
        Ok(Value::Bool(is_valid))
    }),
    method("get formAction", 0, |e, c| form_address(e, c, "formaction")),
    method("set formAction", 1, |e, c| set_text(e, c, "formaction")),
];

fn validity(engine: &mut Engine, id: NodeId) -> Option<bool> {
    let page = page(engine);
    page.matcher().is_valid(id, page.document.element(id)?)
}

fn problems(engine: &mut Engine, id: NodeId) -> Vec<&'static str> {
    let mut found = Vec::new();
    if validity(engine, id).is_none() {
        return found;
    }
    let page = page(engine);
    let Some(element) = page.document.element(id) else {
        return found;
    };
    let value = page.value_of(id);
    let kind = input_kind(element);
    let is_box = matches!(kind.as_str(), "checkbox" | "radio");
    let is_empty = if is_box {
        !page.is_checked(id)
    } else if element.is("select") {
        let options = forms::options(&page.document, id);
        let picked = page.picked(id).and_then(|place| options.get(place));
        picked.is_none_or(|option| forms::option_value(&page.document, *option).is_empty())
    } else {
        value.is_empty()
    };
    if element.attribute("required").is_some() && is_empty {
        found.push("valueMissing");
    }
    if page.situation.problems.contains_key(&id) {
        found.push("customError");
    }
    if is_empty || is_box {
        return found;
    }
    let length = value.encode_utf16().count();
    let limit = |name: &str| element.attribute(name)?.trim().parse::<usize>().ok();
    if limit("minlength").is_some_and(|least| length < least) {
        found.push("tooShort");
    }
    let is_mail = value
        .split_once('@')
        .is_some_and(|(name, host)| !name.is_empty() && !host.is_empty() && !host.contains('@'));
    let is_address = crate::address::Parts::of(&value).scheme.is_empty();
    if kind == "email" && (!is_mail || value.contains(' ')) || kind == "url" && is_address {
        found.push("typeMismatch");
    }
    let bound = |name: &str| element.attribute(name)?.trim().parse::<f64>().ok();
    if let Ok(number) = value.trim().parse::<f64>()
        && matches!(kind.as_str(), "number" | "range")
    {
        if bound("min").is_some_and(|least| number < least) {
            found.push("rangeUnderflow");
        }
        if bound("max").is_some_and(|most| number > most) {
            found.push("rangeOverflow");
        }
    }
    found
}

fn check(engine: &mut Engine, id: NodeId) -> Done<bool> {
    if problems(engine, id).is_empty() {
        return Ok(true);
    }
    let Value::Object(target) = wrap(engine, id) else {
        return Ok(false);
    };
    let event = events::new(engine, Sort::Event, "invalid", (false, true), &[]);
    events::dispatch(engine, target, event)?;
    Ok(false)
}

fn wrong_in(engine: &mut Engine, form: NodeId) -> Done<Option<NodeId>> {
    let mut first = None;
    for id in forms::controls(document(engine), form) {
        if !check(engine, id)? {
            first = first.or(Some(id));
        }
    }
    Ok(first)
}

pub static SELECTION: &[Native] = &[
    method("get selectionStart", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(count(picked(e, id).0))
    }),
    method("get selectionEnd", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(count(picked(e, id).1))
    }),
    method("set selectionStart", 1, |e, c| {
        let id = this_node(e, c)?;
        let start = numbers::to_usize(super::number_argument(e, c, 0)?);
        let end = picked(e, id).1.max(start);
        world(e).picked.insert(id, (start, end));
        Ok(Value::Undefined)
    }),
    method("set selectionEnd", 1, |e, c| {
        let id = this_node(e, c)?;
        let end = numbers::to_usize(super::number_argument(e, c, 0)?);
        let start = picked(e, id).0.min(end);
        world(e).picked.insert(id, (start, end));
        Ok(Value::Undefined)
    }),
    method("get selectionDirection", 0, |e, _| Ok(string(e, "none"))),
    method("setSelectionRange", 2, |e, c| {
        let id = this_node(e, c)?;
        let start = numbers::to_usize(super::number_argument(e, c, 0)?);
        let end = numbers::to_usize(super::number_argument(e, c, 1)?);
        world(e).picked.insert(id, (start.min(end), end));
        Ok(Value::Undefined)
    }),
    method("select", 0, |e, c| {
        let id = this_node(e, c)?;
        let end = page(e).value_of(id).encode_utf16().count();
        world(e).picked.insert(id, (0, end));
        timers::later(e, id, "select");
        Ok(Value::Undefined)
    }),
    method("setRangeText", 1, |e, c| {
        let id = this_node(e, c)?;
        let new = text_argument(e, c, 0)?;
        let (mut start, mut end) = picked(e, id);
        if c.count > 2 {
            start = numbers::to_usize(super::number_argument(e, c, 1)?);
            end = numbers::to_usize(super::number_argument(e, c, 2)?).max(start);
        }
        let mut units: Vec<u16> = page(e).value_of(id).encode_utf16().collect();
        let (start, end) = (start.min(units.len()), end.min(units.len()));
        units.splice(start..end, new.encode_utf16());
        write(e, id, &String::from_utf16_lossy(&units));
        Ok(Value::Undefined)
    }),
];

fn picked(engine: &mut Engine, id: NodeId) -> (usize, usize) {
    let most = page(engine).value_of(id).encode_utf16().count();
    let (start, end) = world(engine)
        .picked
        .get(&id)
        .copied()
        .unwrap_or((most, most));
    (start.min(most), end.min(most))
}

pub static BUTTON: &[Native] = &[
    method("get type", 0, |e, c| {
        one_of(e, c, "type", &["submit", "reset", "button"], "submit")
    }),
    method("set type", 1, |e, c| set_text(e, c, "type")),
];

pub static SELECT: &[Native] = &[
    method("get type", 0, |e, c| {
        let id = this_node(e, c)?;
        let is_many = elements::attribute(e, id, "multiple").is_some();
        let name = if is_many {
            "select-multiple"
        } else {
            "select-one"
        };
        Ok(string(e, name))
    }),
    method("get options", 0, |e, c| {
        list(e, c, Sort::HTMLOptionsCollection, Filter::Options)
    }),
    method("get selectedOptions", 0, |e, c| {
        list(e, c, Sort::HTMLCollection, Filter::Chosen)
    }),
    method("get length", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(count(forms::options(document(e), id).len()))
    }),
    method("get selectedIndex", 0, |e, c| {
        let id = this_node(e, c)?;
        let place = page(e).picked(id);
        Ok(place.map_or(Value::Number(-1.0), count))
    }),
    method("set selectedIndex", 1, |e, c| {
        let id = this_node(e, c)?;
        let place = super::number_argument(e, c, 0)?;
        let place = usize::try_from(numbers::to_i32(place)).ok();
        page(e).pick(id, place);
        Ok(Value::Undefined)
    }),
    method("get value", 0, |e, c| {
        let id = this_node(e, c)?;
        let options = forms::options(document(e), id);
        let chosen = page(e).picked(id).and_then(|place| options.get(place));
        let value = chosen.map(|chosen| forms::option_value(document(e), *chosen));
        Ok(string(e, &value.unwrap_or_default()))
    }),
    method("set value", 1, |e, c| {
        let id = this_node(e, c)?;
        let wanted = nothing_or_text(e, c)?;
        let held = document(e);
        let options = forms::options(held, id);
        let mut options = options.iter();
        let place = options.position(|option| forms::option_value(held, *option) == wanted);
        page(e).pick(id, place);
        Ok(Value::Undefined)
    }),
    method("item", 1, |e, c| {
        let id = this_node(e, c)?;
        let place = numbers::to_usize(super::number_argument(e, c, 0)?);
        let found = forms::options(document(e), id).get(place).copied();
        Ok(maybe_wrap(e, found))
    }),
    method("namedItem", 1, |e, c| {
        let id = this_node(e, c)?;
        let name = text_argument(e, c, 0)?;
        let held = document(e);
        let found = forms::options(held, id).into_iter().find(|option| {
            held.element(*option).is_some_and(|element| {
                element.attribute("id") == Some(&name) || element.attribute("name") == Some(&name)
            })
        });
        Ok(maybe_wrap(e, found))
    }),
    method("add", 1, |e, c| {
        let id = this_node(e, c)?;
        let option = super::node_argument(e, c, 0)?;
        let before = match e.argument(c, 1) {
            Value::Number(place) => forms::options(document(e), id)
                .get(numbers::to_usize(place))
                .copied(),
            value => wrapped(e, value),
        };
        let parent = before.and_then(|before| document(e).parent(before));
        nodes::add(e, parent.unwrap_or(id), option, before)?;
        Ok(Value::Undefined)
    }),
    method("remove", 0, |e, c| {
        let id = this_node(e, c)?;
        if c.count == 0 {
            nodes::remove(e, id);
            return Ok(Value::Undefined);
        }
        let place = numbers::to_usize(super::number_argument(e, c, 0)?);
        if let Some(option) = forms::options(document(e), id).get(place) {
            nodes::remove(e, *option);
        }
        Ok(Value::Undefined)
    }),
];

pub static DATA_LIST: &[Native] = &[method("get options", 0, |e, c| {
    list(e, c, Sort::HTMLCollection, Filter::Options)
})];

pub static OPTION: &[Native] = &[
    method("get text", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = forms::words(document(e), id);
        Ok(string(e, &text))
    }),
    method("set text", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        nodes::replace_with_text(e, id, &text)?;
        Ok(Value::Undefined)
    }),
    method("get value", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = forms::option_value(document(e), id);
        Ok(string(e, &text))
    }),
    method("set value", 1, |e, c| set_text(e, c, "value")),
    method("get label", 0, |e, c| {
        let id = this_node(e, c)?;
        let label = elements::attribute(e, id, "label").filter(|label| !label.is_empty());
        let text = match label {
            Some(label) => String::from(&*label),
            None => forms::words(document(e), id),
        };
        Ok(string(e, &text))
    }),
    method("set label", 1, |e, c| set_text(e, c, "label")),
    method("get selected", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(Value::Bool(is_checked(e, id)))
    }),
    method("set selected", 1, |e, c| {
        let id = this_node(e, c)?;
        let is_on = bool_argument(e, c, 0);
        let select = select_of(document(e), id);
        let is_many = select.is_some_and(|id| elements::attribute(e, id, "multiple").is_some());
        match select.filter(|_| is_on && !is_many) {
            Some(select) => {
                let options = forms::options(document(e), select);
                let place = options.iter().position(|option| *option == id);
                page(e).pick(select, place);
            }
            None => page(e).check(id, is_on),
        }
        Ok(Value::Undefined)
    }),
    method("get index", 0, |e, c| {
        let id = this_node(e, c)?;
        let held = document(e);
        let options = select_of(held, id).map(|select| forms::options(held, select));
        let place = options.and_then(|options| options.iter().position(|option| *option == id));
        Ok(count(place.unwrap_or(0)))
    }),
    method("get form", 0, |e, c| {
        nodes::near(e, c, |d, id| form_of(d, select_of(d, id)?))
    }),
];

fn select_of(document: &Document, option: NodeId) -> Option<NodeId> {
    document.up(option).skip(1).find(|at| {
        document
            .element(*at)
            .is_some_and(|element| element.is("select"))
    })
}

pub fn is_checked(engine: &mut Engine, id: NodeId) -> bool {
    let page = page(engine);
    if let Some(select) = select_of(&page.document, id) {
        let is_many = page
            .document
            .element(select)
            .is_some_and(|element| element.attribute("multiple").is_some());
        if !is_many {
            let options = forms::options(&page.document, select);
            return page.picked(select).and_then(|place| options.get(place)) == Some(&id);
        }
    }
    page.is_checked(id)
}

pub static TEXT_AREA: &[Native] = &[
    method("get type", 0, |e, _| Ok(string(e, "textarea"))),
    method("get value", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = page(e).value_of(id).replace("\r\n", "\n");
        Ok(string(e, &text))
    }),
    method("set value", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = nothing_or_text(e, c)?;
        write(e, id, &text.replace("\r\n", "\n"));
        Ok(Value::Undefined)
    }),
    method("get defaultValue", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = document(e).text(id);
        Ok(string(e, &text))
    }),
    method("set defaultValue", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        nodes::replace_with_text(e, id, &text)?;
        Ok(Value::Undefined)
    }),
    method("get textLength", 0, |e, c| {
        let id = this_node(e, c)?;
        Ok(count(page(e).value_of(id).encode_utf16().count()))
    }),
];

pub static OUTPUT: &[Native] = &[
    method("get type", 0, |e, _| Ok(string(e, "output"))),
    method("get value", 0, |e, c| {
        let id = this_node(e, c)?;
        let text = document(e).text(id);
        Ok(string(e, &text))
    }),
    method("set value", 1, |e, c| {
        let id = this_node(e, c)?;
        let text = text_argument(e, c, 0)?;
        nodes::replace_with_text(e, id, &text)?;
        Ok(Value::Undefined)
    }),
];

fn amount(engine: &mut Engine, id: NodeId, name: &str) -> Option<f64> {
    let value = elements::attribute(engine, id, name)?;
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

fn set_amount(engine: &mut Engine, call: &Call, name: &str) -> Found {
    let id = this_node(engine, call)?;
    let value = super::number_argument(engine, call, 0)?;
    elements::set(engine, id, name, Some(&numbers::text_of(value)))?;
    Ok(Value::Undefined)
}

pub static PROGRESS: &[Native] = &[
    method("get value", 0, |e, c| {
        let id = this_node(e, c)?;
        let most = amount(e, id, "max")
            .filter(|most| *most > 0.0)
            .unwrap_or(1.0);
        let value = amount(e, id, "value").unwrap_or(0.0);
        Ok(Value::Number(value.clamp(0.0, most)))
    }),
    method("set value", 1, |e, c| set_amount(e, c, "value")),
    method("get max", 0, |e, c| {
        let id = this_node(e, c)?;
        let most = amount(e, id, "max").filter(|most| *most > 0.0);
        Ok(Value::Number(most.unwrap_or(1.0)))
    }),
    method("set max", 1, |e, c| set_amount(e, c, "max")),
    method("get position", 0, |e, c| {
        let id = this_node(e, c)?;
        let most = amount(e, id, "max")
            .filter(|most| *most > 0.0)
            .unwrap_or(1.0);
        let value = amount(e, id, "value");
        let share = value.map_or(-1.0, |value| value.clamp(0.0, most) / most);
        Ok(Value::Number(share))
    }),
];

fn metered(engine: &mut Engine, call: &Call, name: &str) -> Found {
    let id = this_node(engine, call)?;
    let least = amount(engine, id, "min").unwrap_or(0.0);
    let most = amount(engine, id, "max").unwrap_or(1.0).max(least);
    let middle = f64::midpoint(least, most);
    let (own, other) = match name {
        "min" => return Ok(Value::Number(least)),
        "max" => return Ok(Value::Number(most)),
        "high" => (amount(engine, id, name), most),
        "optimum" => (amount(engine, id, name), middle),
        _ => (amount(engine, id, name), least),
    };
    Ok(Value::Number(own.unwrap_or(other).clamp(least, most)))
}

pub static METER: &[Native] = &[
    method("get value", 0, |e, c| metered(e, c, "value")),
    method("get min", 0, |e, c| metered(e, c, "min")),
    method("get max", 0, |e, c| metered(e, c, "max")),
    method("get low", 0, |e, c| metered(e, c, "low")),
    method("get high", 0, |e, c| metered(e, c, "high")),
    method("get optimum", 0, |e, c| metered(e, c, "optimum")),
    method("set value", 1, |e, c| set_amount(e, c, "value")),
    method("set min", 1, |e, c| set_amount(e, c, "min")),
    method("set max", 1, |e, c| set_amount(e, c, "max")),
    method("set low", 1, |e, c| set_amount(e, c, "low")),
    method("set high", 1, |e, c| set_amount(e, c, "high")),
    method("set optimum", 1, |e, c| set_amount(e, c, "optimum")),
];

pub static FIELD_SET: &[Native] = &[
    method("get type", 0, |e, _| Ok(string(e, "fieldset"))),
    method("get elements", 0, |e, c| {
        list(e, c, Sort::HTMLCollection, Filter::Inner)
    }),
];

pub fn named_control(engine: &mut Engine, form: NodeId, name: &str) -> Option<Value> {
    let wrapper = wrap(engine, form);
    engine.keep(&[wrapper]);
    let sort = Sort::HTMLFormControlsCollection;
    let all = collections::live(engine, sort, form, Filter::Elements, "");
    collections::by_name(engine, all, name)
}

pub fn put_option(engine: &mut Engine, select: Value, place: u32, value: Value) -> Done<()> {
    let Some(select) = wrapped(engine, select) else {
        return Ok(());
    };
    let options = forms::options(document(engine), select);
    let old = options.get(place as usize).copied();
    if value.is_nothing() {
        if let Some(old) = old {
            nodes::remove(engine, old);
        }
        return Ok(());
    }
    let Some(new) = wrapped(engine, value) else {
        return Err(engine.wrong("This is not an option"));
    };
    let most = 10_000;
    for _ in options.len()..(place as usize).min(most) {
        let blank = elements::make(engine, "option", Space::Html);
        nodes::put(engine, select, blank, None)?;
    }
    let parent = old.and_then(|old| document(engine).parent(old));
    nodes::add(engine, parent.unwrap_or(select), new, old)?;
    if let Some(old) = old.filter(|old| *old != new) {
        nodes::remove(engine, old);
    }
    Ok(())
}

pub fn submit(engine: &mut Engine, form: NodeId, button: NodeId) -> Done<()> {
    if !nodes::is_connected(document(engine), form) {
        return Ok(());
    }
    let skips = page(engine).setting(form, button, "novalidate").is_some();
    if !skips && let Some(wrong) = wrong_in(engine, form)? {
        world(engine).actions.push(Action::Reveal(wrong));
        return Ok(());
    }
    let submitter = if button == form {
        Value::Null
    } else {
        wrap(engine, button)
    };
    let given = [("submitter", submitter)];
    let event = events::new(engine, Sort::SubmitEvent, "submit", (true, true), &given);
    let Value::Object(target) = wrap(engine, form) else {
        return Ok(());
    };
    if events::dispatch(engine, target, event)? {
        let is_dialog = page(engine)
            .setting(form, button, "method")
            .is_some_and(|name| name.eq_ignore_ascii_case("dialog"));
        if is_dialog {
            let held = document(engine);
            let dialog = held.up(form).find(|at| {
                held.element(*at)
                    .is_some_and(|element| element.is("dialog"))
            });
            if let Some(dialog) = dialog {
                elements::close_dialog(engine, dialog)?;
            }
            return Ok(());
        }
        world(engine).actions.push(Action::Submit(form, button));
    }
    Ok(())
}

fn reset(engine: &mut Engine, form: NodeId) -> Done<()> {
    let Value::Object(target) = wrap(engine, form) else {
        return Ok(());
    };
    let event = events::new(engine, Sort::Event, "reset", (true, true), &[]);
    if events::dispatch(engine, target, event)? {
        page(engine).reset(form);
        super::customs::was_reset(engine, form);
    }
    Ok(())
}

pub fn click_by_script(engine: &mut Engine, id: NodeId) -> Done<()> {
    let page = page(engine);
    let is_disabled = page
        .document
        .element(id)
        .is_some_and(|element| page.matcher().is_disabled(id, element));
    if is_disabled {
        return Ok(());
    }
    let window = Value::Object(engine.global);
    let given = [("view", window), ("detail", Value::Number(1.0))];
    let event = events::new(engine, Sort::PointerEvent, "click", (true, true), &given);
    let target = wrap(engine, id);
    click(engine, target, event)?;
    Ok(())
}

fn is_active(document: &Document, id: NodeId) -> bool {
    document.element(id).is_some_and(|element| {
        ["button", "input", "label", "select", "textarea"]
            .iter()
            .any(|name| element.is(name))
            || (element.is("a") || element.is("area")) && element.attribute("href").is_some()
            || element.is("summary")
                && document
                    .parent(id)
                    .and_then(|parent| document.element(parent))
                    .is_some_and(|parent| parent.is("details"))
    })
}

pub fn click(engine: &mut Engine, this: Value, event: ObjectRef) -> Done<bool> {
    let (Some(id), Value::Object(target)) = (wrapped(engine, this), this) else {
        return Ok(true);
    };
    let held = document(engine);
    let active = held.shown_up(id).find(|at| is_active(held, *at));
    let before = active.and_then(|active| toggle(engine, active));
    let is_wanted = events::dispatch(engine, target, event)?;
    let Some(active) = active else {
        return Ok(is_wanted);
    };
    if let Some(before) = before {
        if !is_wanted {
            page(engine).situation.checked = before;
            page(engine).touch();
        } else if nodes::is_connected(document(engine), active) {
            events::fire_at(engine, active, "input", true)?;
            events::fire_at(engine, active, "change", true)?;
        }
        return Ok(is_wanted);
    }
    if is_wanted {
        activate(engine, active, id)?;
    }
    Ok(is_wanted)
}

type Checked = alloc::collections::BTreeMap<NodeId, bool>;

fn toggle(engine: &mut Engine, id: NodeId) -> Option<Checked> {
    let page = page(engine);
    let element = page.document.element(id)?;
    let kind = input_kind(element);
    if !matches!(kind.as_str(), "checkbox" | "radio") {
        return None;
    }
    let before = page.situation.checked.clone();
    let is_on = kind == "radio" || !page.is_checked(id);
    page.check(id, is_on);
    Some(before)
}

fn activate(engine: &mut Engine, id: NodeId, target: NodeId) -> Done<()> {
    let page = page(engine);
    let Some(element) = page.document.element(id).cloned() else {
        return Ok(());
    };
    if page.matcher().is_disabled(id, &element) {
        return Ok(());
    }
    let kind = input_kind(&element);
    if element.is("a") || element.is("area") {
        let address = element.attribute("href").unwrap_or_default();
        let address = address.trim_start();
        let source = address
            .split_at_checked(11)
            .filter(|(start, _)| start.eq_ignore_ascii_case("javascript:"))
            .map(|(_, source)| crate::address::plain(source));
        if let Some(source) = source {
            let result = engine.script("javascript:", &source);
            if let Err(thrown) = result {
                super::report(engine, thrown)?;
            }
        } else {
            world(engine).actions.push(Action::Follow(id));
        }
    } else if element.is("summary") {
        if let Some(details) = document(engine).parent(id) {
            let is_open = elements::attribute(engine, details, "open").is_some();
            elements::set(engine, details, "open", (!is_open).then_some(""))?;
            timers::later(engine, details, "toggle");
        }
    } else if element.is("label") {
        let held = document(engine);
        let inner = held.shown_up(target).take_while(|at| *at != id);
        let is_inside = { inner }.any(|at| is_active(held, at));
        if let Some(control) = labelled(held, id)
            && !is_inside
        {
            click_by_script(engine, control)?;
            world(engine).actions.push(Action::Touch(control));
        }
    } else if forms::submits(document(engine), id) {
        if let Some(form) = form_of(document(engine), id) {
            submit(engine, form, id)?;
        }
    } else if (kind == "reset"
        || element.is("button") && element.attribute("type") == Some("reset"))
        && let Some(form) = form_of(document(engine), id)
    {
        reset(engine, form)?;
    }
    Ok(())
}
