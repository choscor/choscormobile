use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, method, numbers};

use super::classes::Sort;
use super::{
    Key, collections, count, document, elements, fail, held, inside, named, names, nodes, page,
    places, same_object, set_inside, string, text_argument, text_of, this_held, this_node, wrap,
    wrapped,
};
use crate::css::color;
use crate::css::conditions;
use crate::css::kinds::{BoxSizing, ContentPart, Contents, Position, Resolve as _};
use crate::css::properties::{Property, Style};
use crate::css::selectors::{Pseudo, element_pseudo};
use crate::css::sheet::{self, Entry};
use crate::css::shorthands;
use crate::css::tokens::Cursor;
use crate::dom::{NodeId, Space};

const INLINE: f64 = 0.0;
const COMPUTED: f64 = 1.0;
const RULE_STYLE: f64 = 2.0;

const SIDES: [(&str, &[&str]); 8] = [
    (
        "margin",
        &["margin-top", "margin-right", "margin-bottom", "margin-left"],
    ),
    (
        "padding",
        &[
            "padding-top",
            "padding-right",
            "padding-bottom",
            "padding-left",
        ],
    ),
    ("inset", &["top", "right", "bottom", "left"]),
    (
        "border-width",
        &[
            "border-top-width",
            "border-right-width",
            "border-bottom-width",
            "border-left-width",
        ],
    ),
    (
        "border-style",
        &[
            "border-top-style",
            "border-right-style",
            "border-bottom-style",
            "border-left-style",
        ],
    ),
    (
        "border-color",
        &[
            "border-top-color",
            "border-right-color",
            "border-bottom-color",
            "border-left-color",
        ],
    ),
    ("overflow", &["overflow-x", "overflow-y"]),
    ("gap", &["row-gap", "column-gap"]),
];

fn sides(name: &str) -> Option<&'static [&'static str]> {
    let found = SIDES.iter().find(|(known, _)| *known == name);
    found.map(|(_, sides)| *sides)
}

pub static DECLARATION: &[Native] = &[
    method("get cssText", 0, |e, c| {
        let (_, entries) = this_entries(e, c)?;
        let text = written(&entries);
        Ok(string(e, &text))
    }),
    method("set cssText", 1, |e, c| {
        let (object, _) = this_entries(e, c)?;
        let text = text_argument(e, c, 0)?;
        let entries = read(&text);
        store(e, object, &entries)?;
        Ok(Value::Undefined)
    }),
    method("get length", 0, |e, c| {
        let (object, entries) = this_entries(e, c)?;
        let is_computed = inside(e, object, 1) == Value::Number(COMPUTED);
        let length = if is_computed {
            Property::ALL.len()
        } else {
            entries.len()
        };
        Ok(count(length))
    }),
    method("item", 1, |e, c| {
        let (object, entries) = this_entries(e, c)?;
        let place = numbers::to_usize(super::number_argument(e, c, 0)?);
        let is_computed = inside(e, object, 1) == Value::Number(COMPUTED);
        let name = if is_computed {
            Property::ALL.get(place).map(|property| property.name())
        } else {
            entries.get(place).map(|entry| entry.name.as_str())
        };
        Ok(string(e, name.unwrap_or_default()))
    }),
    method("getPropertyValue", 1, |e, c| {
        let object = this_held(e, c, Sort::CSSStyleDeclaration)?;
        let name = property_argument(e, c)?;
        let value = value_of(e, object, &name).unwrap_or_default();
        Ok(string(e, &value))
    }),
    method("getPropertyPriority", 1, |e, c| {
        let (_, entries) = this_entries(e, c)?;
        let name = property_argument(e, c)?;
        let names = sides(&name);
        let is_it = |entry: &&Entry| {
            entry.name == name || names.is_some_and(|names| names.contains(&entry.name.as_str()))
        };
        let is_important = entries
            .iter()
            .find(is_it)
            .is_some_and(|entry| entry.is_important);
        Ok(string(e, if is_important { "important" } else { "" }))
    }),
    method("setProperty", 2, |e, c| {
        let (object, _) = this_entries(e, c)?;
        let name = property_argument(e, c)?;
        let value = e.argument(c, 1);
        let value = if value == Value::Null {
            String::new()
        } else {
            text_of(e, value)?
        };
        let priority = match e.argument(c, 2) {
            Value::Undefined | Value::Null => String::new(),
            value => text_of(e, value)?,
        };
        let is_important = priority.eq_ignore_ascii_case("important");
        if is_important || priority.is_empty() {
            change(e, object, &name, &value, is_important)?;
        }
        Ok(Value::Undefined)
    }),
    method("removeProperty", 1, |e, c| {
        let (object, _) = this_entries(e, c)?;
        let name = property_argument(e, c)?;
        let old = value_of(e, object, &name).unwrap_or_default();
        change(e, object, &name, "", false)?;
        Ok(string(e, &old))
    }),
    method("get parentRule", 0, |_, _| Ok(Value::Null)),
];

fn property_argument(engine: &mut Engine, call: &Call) -> Done<String> {
    let name = text_argument(engine, call, 0)?;
    Ok(if name.starts_with("--") {
        name
    } else {
        name.to_ascii_lowercase()
    })
}

pub fn of_element(engine: &mut Engine, call: &Call) -> Done<Value> {
    this_node(engine, call)?;
    let Value::Object(own) = call.this else {
        return Ok(Value::Null);
    };
    Ok(same_object(engine, own, Key::Style, |e| {
        let values = Vec::from([call.this, Value::Number(INLINE)]);
        named(e, Sort::CSSStyleDeclaration, values)
    }))
}

pub fn computed(engine: &mut Engine, id: NodeId, part: Value) -> Value {
    let node = wrap(engine, id);
    let values = Vec::from([node, Value::Number(COMPUTED), part]);
    Value::Object(named(engine, Sort::CSSStyleDeclaration, values))
}

fn this_entries(engine: &mut Engine, call: &Call) -> Done<(ObjectRef, Vec<Entry>)> {
    let object = this_held(engine, call, Sort::CSSStyleDeclaration)?;
    Ok((object, entries_of(engine, object)))
}

fn entries_of(engine: &mut Engine, object: ObjectRef) -> Vec<Entry> {
    let Some(id) = wrapped(engine, inside(engine, object, 0)) else {
        return Vec::new();
    };
    match inside(engine, object, 1) {
        Value::Number(INLINE) => {
            let text = elements::attribute(engine, id, "style");
            read(text.as_deref().unwrap_or_default())
        }
        Value::Number(RULE_STYLE) => {
            let text = rule_text(engine, object, id).map(|(_, text)| text);
            let text = text.unwrap_or_default();
            let inner = text.split_once('{').map_or("", |(_, inner)| inner);
            read(inner.trim_end().trim_end_matches('}'))
        }
        _ => Vec::new(),
    }
}

fn read(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    for entry in sheet::entries(text) {
        put(&mut out, &entry.name, &entry.value, entry.is_important);
    }
    out
}

fn tidied(name: &str, value: &str) -> String {
    let value = value.trim();
    if name.starts_with("--") {
        return value.into();
    }
    if value.starts_with('#')
        && !value.contains(' ')
        && let Some(found) = color::legacy(value)
    {
        return color::Color::said(&found);
    }
    let is_length = ["width", "height", "gap", "radius", "spacing", "indent"]
        .iter()
        .any(|end| name.ends_with(end))
        || ["margin", "padding"]
            .iter()
            .any(|start| name.starts_with(start))
        || matches!(name, "top" | "right" | "bottom" | "left");
    if value == "0" && is_length {
        return "0px".into();
    }
    let is_word = value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"-.%".contains(&byte));
    let keeps_case = matches!(name, "animation-name" | "font-family" | "grid-area")
        || name.starts_with("grid-")
        || name.starts_with("counter-")
        || name == "will-change";
    if is_word && !keeps_case {
        value.to_ascii_lowercase()
    } else {
        value.into()
    }
}

fn put(entries: &mut Vec<Entry>, name: &str, value: &str, is_important: bool) {
    if let Some(names) = sides(name)
        && !value.contains("var(")
    {
        let parts = sheet::words(value);
        let last = parts.len().saturating_sub(1);
        for (place, name) in names.iter().enumerate() {
            let part = match place {
                0 => 0,
                1 => 1.min(last),
                2 if last < 2 => 0,
                2 => 2,
                _ if last < 3 => 1.min(last),
                _ => 3,
            };
            if let Some(part) = parts.get(part) {
                put(entries, name, part, is_important);
            }
        }
        return;
    }
    let value = tidied(name, value);
    if !name.starts_with("--") {
        let start = format!("{name}-");
        entries.retain(|entry| !entry.name.starts_with(&start));
    }
    let new = Entry {
        name: name.into(),
        value,
        is_important,
    };
    match entries.iter_mut().find(|entry| entry.name == name) {
        Some(known) => *known = new,
        None => entries.push(new),
    }
}

fn joined(entries: &[Entry], names: &[&str]) -> Option<(String, bool)> {
    let find = |name: &&str| entries.iter().find(|entry| entry.name == **name);
    let found: Vec<&Entry> = names.iter().filter_map(find).collect();
    let first = found.first()?;
    let is_same = found
        .iter()
        .all(|entry| entry.is_important == first.is_important);
    if found.len() != names.len() || !is_same {
        return None;
    }
    let mut parts: Vec<&str> = found.iter().map(|entry| entry.value.as_str()).collect();
    if parts.len() == 4 && parts[3] == parts[1] {
        parts.pop();
    }
    if parts.len() == 3 && parts[2] == parts[0] {
        parts.pop();
    }
    if parts.len() == 2 && parts[1] == parts[0] {
        parts.pop();
    }
    Some((parts.join(" "), first.is_important))
}

fn written(entries: &[Entry]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut done: Vec<&str> = Vec::new();
    for entry in entries {
        if done.contains(&entry.name.as_str()) {
            continue;
        }
        let mark = |is_important: bool| if is_important { " !important" } else { "" };
        let whole = SIDES
            .iter()
            .filter(|(_, names)| names.contains(&entry.name.as_str()))
            .find_map(|(name, names)| Some((name, names, joined(entries, names)?)));
        if let Some((name, names, (value, is_important))) = whole {
            done.extend(names.iter());
            out.push(format!("{name}: {value}{};", mark(is_important)));
        } else {
            let Entry {
                name,
                value,
                is_important,
            } = entry;
            out.push(format!("{name}: {value}{};", mark(*is_important)));
        }
    }
    out.join(" ")
}

fn store(engine: &mut Engine, object: ObjectRef, entries: &[Entry]) -> Done<()> {
    let Some(id) = wrapped(engine, inside(engine, object, 0)) else {
        return Ok(());
    };
    let text = written(entries);
    match inside(engine, object, 1) {
        Value::Number(INLINE) => {
            let has_any = elements::attribute(engine, id, "style").is_some();
            if has_any || !text.is_empty() {
                elements::set(engine, id, "style", Some(&text))?;
            }
            Ok(())
        }
        Value::Number(RULE_STYLE) => {
            if let Some((place, old)) = rule_text(engine, object, id) {
                let selector = old.split_once('{').map_or("", |(selector, _)| selector);
                let new = string(engine, &format!("{selector}{{ {text} }}"));
                set_inside(engine, object, 3, new);
                let new: Rc<str> = Rc::from(text_of(engine, new)?);
                page(engine).rules_of(id)[place] = new;
                page(engine).touch();
            }
            Ok(())
        }
        _ => Err(fail(
            engine,
            "NoModificationAllowedError",
            "Computed styles can't be changed",
        )),
    }
}

fn change(
    engine: &mut Engine,
    object: ObjectRef,
    name: &str,
    value: &str,
    is_important: bool,
) -> Done<()> {
    let mut entries = entries_of(engine, object);
    if value.trim().is_empty() {
        let before = entries.len();
        let names = sides(name).unwrap_or_default();
        let start = format!("{name}-");
        entries.retain(|entry| {
            entry.name != name
                && !names.contains(&entry.name.as_str())
                && (name.starts_with("--") || !entry.name.starts_with(&start))
        });
        if entries.len() == before {
            return Ok(());
        }
    } else {
        let is_fine = shorthands::is_known(name)
            && (name.starts_with("--")
                || conditions::supports_declaration(name, Cursor::new(value)));
        if !is_fine {
            return Ok(());
        }
        put(&mut entries, name, value, is_important);
    }
    store(engine, object, &entries)
}

fn value_of(engine: &mut Engine, object: ObjectRef, name: &str) -> Option<String> {
    if inside(engine, object, 1) == Value::Number(COMPUTED) {
        let id = wrapped(engine, inside(engine, object, 0))?;
        let part = inside(engine, object, 2);
        let part = match part {
            Value::Text(_) => text_of(engine, part).unwrap_or_default(),
            _ => String::new(),
        };
        let is_element = part.starts_with("::");
        let part = element_pseudo(part.trim_start_matches(':'), is_element);
        return Some(computed_value(engine, (id, part), name));
    }
    let entries = entries_of(engine, object);
    if let Some(found) = entries.iter().find(|entry| entry.name == name) {
        return Some(found.value.clone());
    }
    if let Some(names) = sides(name) {
        return joined(&entries, names).map(|(value, _)| value);
    }
    let background = entries.iter().find(|entry| entry.name == "background")?;
    let is_color = name == "background-color"
        && conditions::supports_declaration(name, Cursor::new(&background.value));
    is_color.then(|| background.value.clone())
}

fn css_name(name: &str) -> String {
    match name {
        "cssFloat" => "float".into(),
        _ if name.contains('-') => name.into(),
        _ => names::dash(name),
    }
}

pub fn get(engine: &mut Engine, object: ObjectRef, name: &str) -> Option<Value> {
    if let Ok(place) = name.parse::<usize>() {
        let entries = entries_of(engine, object);
        let name = entries.get(place)?.name.clone();
        return Some(string(engine, &name));
    }
    let name = css_name(name);
    if name.starts_with("--") || !shorthands::is_known(&name) {
        return None;
    }
    let value = value_of(engine, object, &name).unwrap_or_default();
    Some(string(engine, &value))
}

pub fn set(engine: &mut Engine, object: ObjectRef, name: &str, value: Value) -> Done<bool> {
    let name = css_name(name);
    if name.starts_with("--") || !shorthands::is_known(&name) {
        return Ok(false);
    }
    let text = if value == Value::Null {
        String::new()
    } else {
        text_of(engine, value)?
    };
    change(engine, object, &name, &text, false)?;
    Ok(true)
}

pub fn names(engine: &mut Engine, object: ObjectRef) -> Vec<String> {
    let entries = entries_of(engine, object);
    (0..entries.len()).map(|place| format!("{place}")).collect()
}

fn quoted(text: &str) -> String {
    let text = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{text}\"")
}

fn contents(style: &Style, is_part: bool) -> String {
    match &style.shape.contents {
        Contents::Normal if !is_part => "normal".into(),
        Contents::Normal | Contents::None => "none".into(),
        Contents::Parts(parts) => {
            let parts = parts.iter().filter_map(|part| match part {
                ContentPart::Text(text) => Some(quoted(text)),
                ContentPart::Image(address) => Some(format!("url({})", quoted(address))),
                _ => None,
            });
            parts.collect::<Vec<_>>().join(" ")
        }
    }
}

fn unset(name: &str, style: &Style) -> String {
    if name.ends_with("-color") {
        color::Color::said(&style.text.color)
    } else if matches!(name, "column-gap" | "content") {
        "normal".into()
    } else if matches!(
        name,
        "translate"
            | "scale"
            | "rotate"
            | "transform"
            | "filter"
            | "clip-path"
            | "box-shadow"
            | "text-shadow"
            | "grid-template-columns"
            | "grid-template-rows"
            | "grid-template-areas"
            | "-webkit-line-clamp"
            | "container-name"
            | "animation-name"
            | "counter-reset"
            | "counter-increment"
            | "backdrop-filter"
            | "stroke-dasharray"
    ) {
        "none".into()
    } else {
        "auto".into()
    }
}

fn computed_value(engine: &mut Engine, (id, part): (NodeId, Option<Pseudo>), name: &str) -> String {
    if !nodes::is_connected(document(engine), id) {
        return String::new();
    }
    let drawn = super::drawn(engine);
    let style = match drawn.styles.of(id) {
        Some(style) => Rc::clone(style),
        None => Rc::new(Style::initial()),
    };
    let style = match part.map(|part| drawn.styles.pseudo(id, part)) {
        Some(Some(style)) => Rc::clone(style),
        Some(None) => Rc::new(style.child(&Style::initial())),
        None => style,
    };
    if name == "content" {
        return contents(&style, part.is_some());
    }
    if name.starts_with("--") {
        let value = style.custom.get(name);
        return value.map_or_else(String::new, |value| value.trim().into());
    }
    if let Some(names) = sides(name) {
        let entries: Vec<Entry> = names
            .iter()
            .map(|name| Entry {
                name: (*name).into(),
                value: computed_value(engine, (id, part), name),
                is_important: false,
            })
            .collect();
        return joined(&entries, names).map_or_else(String::new, |(value, _)| value);
    }
    if part.is_none()
        && matches!(name, "width" | "height" | "inline-size" | "block-size")
        && let Some(size) = places::inner_size(engine, id)
    {
        let is_across = matches!(name, "width" | "inline-size");
        let (inner, whole) = size;
        let size = if style.shape.box_sizing == BoxSizing::Border {
            whole
        } else {
            inner
        };
        return format!("{}px", if is_across { size.0 } else { size.1 });
    }
    if part.is_none()
        && matches!(name, "top" | "right" | "bottom" | "left")
        && style.shape.position != Position::Static
        && let Some(place) = places::inset(engine, id, name, &style)
    {
        return format!("{place}px");
    }
    if name == "transform" {
        return places::transform_of(engine, id, &style);
    }
    let Some(property) = Property::longhand(name) else {
        let long = match name {
            "border-radius" => "border-top-left-radius",
            "background" => "background-color",
            "text-decoration" => "text-decoration-line",
            "border" => {
                let parts = ["width", "style", "color"]
                    .map(|side| computed_value(engine, (id, part), &format!("border-top-{side}")));
                return parts.join(" ");
            }
            _ => return String::new(),
        };
        return computed_value(engine, (id, part), long);
    };
    let said = property.said(&style);
    if said.is_empty() {
        return unset(name, &style);
    }
    if name.ends_with("-duration") || name.ends_with("-delay") {
        let times: Vec<String> = said.split(", ").map(|time| format!("{time}s")).collect();
        return times.join(", ");
    }
    let is_bare = name.starts_with("border-") && name.ends_with("-width");
    let line = name.replace("-width", "-style");
    if is_bare && computed_value(engine, (id, part), &line) == "none" {
        return "0px".into();
    }
    said
}

pub static STYLE_SHEET: &[Native] = &[
    method("get cssRules", 0, rules),
    method("get rules", 0, rules),
    method("insertRule", 1, |e, c| {
        let id = this_sheet(e, c)?;
        let text = text_argument(e, c, 0)?;
        let place = match e.argument(c, 1) {
            Value::Undefined => 0,
            value => numbers::to_u32(e.to_number(value)?) as usize,
        };
        let new = sheet::split(&text);
        let [new] = &new[..] else {
            return Err(fail(e, "SyntaxError", "This is not one rule"));
        };
        let rules = page(e).rules_of(id);
        if place > rules.len() {
            return Err(fail(e, "IndexSizeError", "There is no such place"));
        }
        rules.insert(place, Rc::clone(new));
        page(e).touch();
        e.heap.count(text.len());
        Ok(count(place))
    }),
    method("deleteRule", 1, |e, c| {
        let id = this_sheet(e, c)?;
        let place = numbers::to_usize(super::number_argument(e, c, 0)?);
        let rules = page(e).rules_of(id);
        if place >= rules.len() {
            return Err(fail(e, "IndexSizeError", "There is no such rule"));
        }
        rules.remove(place);
        page(e).touch();
        Ok(Value::Undefined)
    }),
    method("replaceSync", 1, |e, c| {
        replace(e, c)?;
        Ok(Value::Undefined)
    }),
    method("replace", 1, |e, c| {
        replace(e, c)?;
        let promise = e.new_promise();
        e.resolve(promise, c.this)?;
        Ok(Value::Object(promise))
    }),
    method("get ownerNode", 0, |e, c| {
        let id = this_sheet(e, c)?;
        let is_there = nodes::is_connected(document(e), id);
        Ok(if is_there { wrap(e, id) } else { Value::Null })
    }),
    method("get href", 0, |_, _| Ok(Value::Null)),
    method("get parentStyleSheet", 0, |_, _| Ok(Value::Null)),
    method("get type", 0, |e, _| Ok(string(e, "text/css"))),
    method("get disabled", 0, |e, c| {
        let id = this_sheet(e, c)?;
        let media = elements::attribute(e, id, "media");
        Ok(Value::Bool(media.as_deref() == Some("not all")))
    }),
    method("set disabled", 1, |e, c| {
        let id = this_sheet(e, c)?;
        let is_off = super::bool_argument(e, c, 0);
        elements::set(e, id, "media", is_off.then_some("not all"))?;
        Ok(Value::Undefined)
    }),
];

fn replace(engine: &mut Engine, call: &Call) -> Done<()> {
    let id = this_sheet(engine, call)?;
    let text = text_argument(engine, call, 0)?;
    engine.heap.count(text.len());
    *page(engine).rules_of(id) = sheet::split(&text);
    page(engine).touch();
    Ok(())
}

fn this_sheet(engine: &mut Engine, call: &Call) -> Done<NodeId> {
    let sheet = this_held(engine, call, Sort::CSSStyleSheet)?;
    match wrapped(engine, inside(engine, sheet, 0)) {
        Some(id) => Ok(id),
        None => Err(engine.wrong("Illegal invocation")),
    }
}

fn rules(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_sheet(engine, call)?;
    let owner = wrap(engine, id);
    let rules = page(engine).rules_of(id).clone();
    let mut made = Vec::new();
    for (place, text) in rules.iter().enumerate() {
        let text = string(engine, text);
        let sort = if is_plain(engine, text) {
            Sort::CSSStyleRule
        } else {
            Sort::CSSRule
        };
        let values = Vec::from([owner, Value::Number(RULE_STYLE), count(place), text]);
        made.push(Value::Object(held(engine, sort, values)));
    }
    let list = collections::simple(engine, Sort::CSSRuleList, &made);
    Ok(Value::Object(list))
}

fn is_plain(engine: &mut Engine, text: Value) -> bool {
    text_of(engine, text).is_ok_and(|text| !text.starts_with('@'))
}

fn rule_text(engine: &mut Engine, object: ObjectRef, id: NodeId) -> Option<(usize, String)> {
    let text = inside(engine, object, 3);
    let text = text_of(engine, text).ok()?;
    let Value::Number(place) = inside(engine, object, 2) else {
        return None;
    };
    let place = numbers::to_usize(place);
    let rules = page(engine).rules_of(id);
    let is_it = |rule: &Rc<str>| **rule == *text;
    let found = if rules.get(place).is_some_and(is_it) {
        place
    } else {
        rules.iter().position(is_it)?
    };
    Some((found, text))
}

fn this_rule(engine: &mut Engine, call: &Call) -> Done<ObjectRef> {
    let plain = this_held(engine, call, Sort::CSSStyleRule);
    match plain {
        Ok(rule) => Ok(rule),
        Err(_) => this_held(engine, call, Sort::CSSRule),
    }
}

pub static RULE: &[Native] = &[
    method("get cssText", 0, |e, c| {
        let rule = this_rule(e, c)?;
        Ok(inside(e, rule, 3))
    }),
    method("get type", 0, |e, c| {
        let rule = this_rule(e, c)?;
        let text = inside(e, rule, 3);
        let text = text_of(e, text)?;
        let kinds = [
            ("@import", 3.0),
            ("@media", 4.0),
            ("@font-face", 5.0),
            ("@keyframes", 7.0),
            ("@supports", 12.0),
        ];
        let kind = kinds.iter().find(|(start, _)| text.starts_with(start));
        let other = if text.starts_with('@') { 0.0 } else { 1.0 };
        Ok(Value::Number(kind.map_or(other, |(_, kind)| *kind)))
    }),
    method("get parentStyleSheet", 0, |e, c| {
        let rule = this_rule(e, c)?;
        let owner = inside(e, rule, 0);
        Ok(Value::Object(held(
            e,
            Sort::CSSStyleSheet,
            Vec::from([owner]),
        )))
    }),
    method("get parentRule", 0, |_, _| Ok(Value::Null)),
];

pub static STYLE_RULE: &[Native] = &[
    method("get selectorText", 0, |e, c| {
        let rule = this_held(e, c, Sort::CSSStyleRule)?;
        let text = inside(e, rule, 3);
        let text = text_of(e, text)?;
        let selector = text.split_once('{').map_or("", |(selector, _)| selector);
        Ok(string(e, selector.trim()))
    }),
    method("get style", 0, |e, c| {
        let rule = this_held(e, c, Sort::CSSStyleRule)?;
        let values = (0..4).map(|place| inside(e, rule, place)).collect();
        Ok(Value::Object(named(e, Sort::CSSStyleDeclaration, values)))
    }),
];

fn sheet_of(engine: &mut Engine, id: NodeId) -> Value {
    let Value::Object(own) = wrap(engine, id) else {
        return Value::Null;
    };
    same_object(engine, own, Key::Extra, |e| {
        held(e, Sort::CSSStyleSheet, Vec::from([Value::Object(own)]))
    })
}

pub static SHEET: &[Native] = &[method("get sheet", 0, |e, c| {
    let id = this_node(e, c)?;
    if !nodes::is_connected(document(e), id) {
        return Ok(Value::Null);
    }
    let is_sheet = elements::element(e, id)
        .is_some_and(|element| element.is("style") || crate::page::is_sheet(element));
    Ok(if is_sheet {
        sheet_of(e, id)
    } else {
        Value::Null
    })
})];

#[expect(clippy::unnecessary_wraps)]
pub fn sheets(engine: &mut Engine, root: NodeId) -> Done<Value> {
    let held = document(engine);
    let found: Vec<NodeId> = held
        .descendants(root)
        .filter(|id| {
            held.element(*id)
                .is_some_and(|element| element.is("style") || crate::page::is_sheet(element))
        })
        .collect();
    let found: Vec<Value> = found.into_iter().map(|id| sheet_of(engine, id)).collect();
    let list = collections::simple(engine, Sort::StyleSheetList, &found);
    Ok(Value::Object(list))
}

pub fn new_sheet(engine: &mut Engine) -> Value {
    let id = elements::make(engine, "style", Space::Html);
    sheet_of(engine, id)
}

pub fn adopted(engine: &mut Engine, root: NodeId) -> Value {
    let shadow = document(engine).shadows.get(&root);
    let all = shadow.map(|shadow| shadow.sheets.clone());
    let all = all.unwrap_or_else(|| page(engine).adopted.clone());
    let all = all.into_iter().map(|id| sheet_of(engine, id)).collect();
    engine.array(all)
}

pub fn adopt(engine: &mut Engine, root: NodeId, list: Value) -> Done<()> {
    let mut all = Vec::new();
    for sheet in engine.list_from(list)? {
        let id = match sheet {
            Value::Object(sheet) if super::sort_of(engine, sheet) == Some(Sort::CSSStyleSheet) => {
                wrapped(engine, inside(engine, sheet, 0))
            }
            _ => None,
        };
        let Some(id) = id else {
            return Err(engine.wrong("This is not a CSSStyleSheet"));
        };
        all.push(id);
    }
    match document(engine).shadows.get_mut(&root) {
        Some(shadow) => shadow.sheets = all,
        None => page(engine).adopted = all,
    }
    page(engine).touch();
    Ok(())
}
