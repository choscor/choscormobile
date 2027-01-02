use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, method, numbers};

use super::classes::Sort;
use super::{
    collections, count, elements, fail, held, inside, page, set_inside, sort_of, string, styles,
    text_argument, text_of, wrap, wrapped,
};
use crate::css::sheet;
use crate::css::tokens::Cursor;
use crate::css::values;

const OWNER: usize = 0;
const PARENT: usize = 1;
const PLACE: usize = 2;
const TEXT: usize = 3;

fn new(engine: &mut Engine, owner: Value, parent: Value, place: usize, text: &str) -> Value {
    let is_frame = parent
        .object()
        .is_some_and(|parent| sort_of(engine, parent) == Some(Sort::CSSKeyframesRule));
    let sort = if is_frame {
        Sort::CSSKeyframeRule
    } else {
        sort_of_text(text)
    };
    let text = string(engine, text);
    let values = Vec::from([owner, parent, count(place), text]);
    Value::Object(held(engine, sort, values))
}

fn sort_of_text(text: &str) -> Sort {
    let Some(rest) = text.strip_prefix('@') else {
        return Sort::CSSStyleRule;
    };
    let end = rest.find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '-');
    let name = rest.get(..end.unwrap_or(rest.len())).unwrap_or_default();
    match &*name.to_ascii_lowercase() {
        "media" => Sort::CSSMediaRule,
        "supports" => Sort::CSSSupportsRule,
        "container" => Sort::CSSContainerRule,
        "layer" if text.contains('{') => Sort::CSSLayerBlockRule,
        "layer" => Sort::CSSLayerStatementRule,
        "import" => Sort::CSSImportRule,
        "namespace" => Sort::CSSNamespaceRule,
        "font-face" => Sort::CSSFontFaceRule,
        "keyframes" | "-webkit-keyframes" => Sort::CSSKeyframesRule,
        _ => Sort::CSSRule,
    }
}

fn halves(text: &str) -> (&str, &str) {
    let Some((prelude, inner)) = text.split_once('{') else {
        return (text.trim().trim_end_matches(';').trim_end(), "");
    };
    let inner = inner.trim_end();
    (prelude.trim(), inner.strip_suffix('}').unwrap_or(inner))
}

fn said(engine: &mut Engine, rule: ObjectRef) -> String {
    let text = inside(engine, rule, TEXT);
    text_of(engine, text).unwrap_or_default()
}

fn prelude(engine: &mut Engine, rule: ObjectRef) -> String {
    let text = said(engine, rule);
    let (prelude, _) = halves(&text);
    let rest = prelude.strip_prefix('@').map(|rest| {
        let end = rest.find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '-');
        end.and_then(|end| rest.get(end..)).unwrap_or_default()
    });
    rest.unwrap_or(prelude).trim().into()
}

fn has_rule(text: &str) -> bool {
    text.contains('{') || text.starts_with('@')
}

fn inner_rules(engine: &mut Engine, rule: ObjectRef) -> Vec<(usize, Rc<str>)> {
    let text = said(engine, rule);
    let parts = sheet::split(halves(&text).1).into_iter().enumerate();
    parts.filter(|(_, text)| has_rule(text)).collect()
}

pub fn declarations(engine: &mut Engine, rule: ObjectRef) -> String {
    let text = said(engine, rule);
    let parts = sheet::split(halves(&text).1);
    let parts = parts.iter().filter(|text| !has_rule(text));
    parts.map(|text| &**text).collect::<Vec<_>>().join(" ")
}

pub fn set_declarations(engine: &mut Engine, rule: ObjectRef, text: &str) {
    let rules = inner_rules(engine, rule);
    let mut parts = Vec::from([Rc::from(text)]);
    parts.extend(rules.into_iter().map(|(_, text)| text));
    set_parts(engine, rule, &parts);
}

fn set_parts(engine: &mut Engine, rule: ObjectRef, parts: &[Rc<str>]) {
    let old = said(engine, rule);
    let mut text = format!("{} {{", halves(&old).0);
    for part in parts.iter().filter(|part| !part.is_empty()) {
        text.push(' ');
        text.push_str(part);
        if !part.ends_with([';', '}']) {
            text.push(';');
        }
    }
    text.push_str(" }");
    change(engine, rule, &text);
}

fn change(engine: &mut Engine, rule: ObjectRef, new: &str) {
    let old = said(engine, rule);
    let text = string(engine, new);
    set_inside(engine, rule, TEXT, text);
    let parent = inside(engine, rule, PARENT).object();
    let Some(mut parts) = siblings(engine, rule, parent) else {
        return;
    };
    let place = match inside(engine, rule, PLACE) {
        Value::Number(place) => numbers::to_usize(place),
        _ => 0,
    };
    let is_it = |part: &Rc<str>| **part == *old;
    let place = if parts.get(place).is_some_and(is_it) {
        Some(place)
    } else {
        parts.iter().position(is_it)
    };
    let Some(place) = place else {
        return;
    };
    parts[place] = Rc::from(new);
    put_siblings(engine, rule, parent, parts);
}

fn siblings(
    engine: &mut Engine,
    rule: ObjectRef,
    parent: Option<ObjectRef>,
) -> Option<Vec<Rc<str>>> {
    if let Some(parent) = parent {
        let text = said(engine, parent);
        return Some(sheet::split(halves(&text).1));
    }
    let owner = wrapped(engine, inside(engine, rule, OWNER))?;
    Some(page(engine).rules_of(owner).clone())
}

fn put_siblings(
    engine: &mut Engine,
    rule: ObjectRef,
    parent: Option<ObjectRef>,
    parts: Vec<Rc<str>>,
) {
    if let Some(parent) = parent {
        set_parts(engine, parent, &parts);
    } else if let Some(owner) = wrapped(engine, inside(engine, rule, OWNER)) {
        *page(engine).rules_of(owner) = parts;
        page(engine).touch();
    }
}

pub fn all(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = styles::this_sheet(engine, call)?;
    let owner = wrap(engine, id);
    let rules = page(engine).rules_of(id).clone().into_iter().enumerate();
    Ok(listed(engine, owner, Value::Null, rules))
}

fn listed(
    engine: &mut Engine,
    owner: Value,
    parent: Value,
    rules: impl Iterator<Item = (usize, Rc<str>)>,
) -> Value {
    let mut made = Vec::new();
    for (place, text) in rules {
        let rule = new(engine, owner, parent, place, &text);
        engine.keep(&[rule]);
        made.push(rule);
    }
    Value::Object(collections::simple(engine, Sort::CSSRuleList, &made))
}

fn this(engine: &mut Engine, call: &Call, sort: Sort) -> Done<ObjectRef> {
    if let Value::Object(object) = call.this
        && sort_of(engine, object).is_some_and(|found| found.is_a(sort))
    {
        return Ok(object);
    }
    Err(engine.wrong("Illegal invocation"))
}

fn rules_in(engine: &mut Engine, call: &Call) -> Done<Value> {
    let rule = this(engine, call, Sort::CSSRule)?;
    let owner = inside(engine, rule, OWNER);
    let rules = inner_rules(engine, rule).into_iter();
    Ok(listed(engine, owner, Value::Object(rule), rules))
}

fn add_rule(engine: &mut Engine, rule: ObjectRef, text: &str, place: usize) -> Done<Value> {
    let new = sheet::split(text);
    let [new] = &new[..] else {
        return Err(fail(engine, "SyntaxError", "This is not one rule"));
    };
    if !has_rule(new) {
        return Err(fail(engine, "SyntaxError", "This is not a rule"));
    }
    let known = inner_rules(engine, rule);
    if place > known.len() {
        return Err(fail(engine, "IndexSizeError", "There is no such place"));
    }
    let whole = said(engine, rule);
    let mut parts = sheet::split(halves(&whole).1);
    let at = known.get(place).map_or(parts.len(), |(at, _)| *at);
    parts.insert(at, Rc::clone(new));
    engine.heap.count(text.len());
    set_parts(engine, rule, &parts);
    Ok(count(place))
}

fn remove_rule(engine: &mut Engine, rule: ObjectRef, place: usize) -> bool {
    let Some((at, _)) = inner_rules(engine, rule).into_iter().nth(place) else {
        return false;
    };
    let whole = said(engine, rule);
    let mut parts = sheet::split(halves(&whole).1);
    parts.remove(at);
    set_parts(engine, rule, &parts);
    true
}

pub static RULE: &[Native] = &[
    method("get cssText", 0, |e, c| {
        let rule = this(e, c, Sort::CSSRule)?;
        Ok(inside(e, rule, TEXT))
    }),
    method("get type", 0, |e, c| {
        let rule = this(e, c, Sort::CSSRule)?;
        Ok(Value::Number(match sort_of(e, rule) {
            Some(Sort::CSSStyleRule) => 1.0,
            Some(Sort::CSSImportRule) => 3.0,
            Some(Sort::CSSMediaRule) => 4.0,
            Some(Sort::CSSFontFaceRule) => 5.0,
            Some(Sort::CSSKeyframesRule) => 7.0,
            Some(Sort::CSSKeyframeRule) => 8.0,
            Some(Sort::CSSNamespaceRule) => 10.0,
            Some(Sort::CSSSupportsRule) => 12.0,
            _ => 0.0,
        }))
    }),
    method("get parentStyleSheet", 0, |e, c| {
        let rule = this(e, c, Sort::CSSRule)?;
        let owner = wrapped(e, inside(e, rule, OWNER));
        Ok(owner.map_or(Value::Null, |id| styles::sheet_of(e, id)))
    }),
    method("get parentRule", 0, |e, c| {
        let rule = this(e, c, Sort::CSSRule)?;
        Ok(inside(e, rule, PARENT))
    }),
];

pub static GROUP: &[Native] = &[
    method("get cssRules", 0, rules_in),
    method("insertRule", 1, |e, c| {
        let rule = this(e, c, Sort::CSSGroupingRule)?;
        let text = text_argument(e, c, 0)?;
        let place = numbers::to_usize(super::number_argument(e, c, 1)?);
        add_rule(e, rule, &text, place)
    }),
    method("deleteRule", 1, |e, c| {
        let rule = this(e, c, Sort::CSSGroupingRule)?;
        let place = numbers::to_usize(super::number_argument(e, c, 0)?);
        if !remove_rule(e, rule, place) {
            return Err(fail(e, "IndexSizeError", "There is no such rule"));
        }
        Ok(Value::Undefined)
    }),
];

fn style_of(engine: &mut Engine, call: &Call) -> Done<Value> {
    let rule = this(engine, call, Sort::CSSRule)?;
    Ok(styles::of_rule(engine, rule))
}

fn set_style(engine: &mut Engine, call: &Call) -> Done<Value> {
    let style = style_of(engine, call)?;
    let text = engine.argument(call, 0);
    let name = engine.heap.atoms.intern("cssText");
    engine.set(style, name, text)?;
    Ok(Value::Undefined)
}

fn prelude_of(engine: &mut Engine, call: &Call) -> Done<Value> {
    let rule = this(engine, call, Sort::CSSRule)?;
    let text = prelude(engine, rule);
    Ok(string(engine, &text))
}

pub static STYLE: &[Native] = &[
    method("get selectorText", 0, prelude_of),
    method("set selectorText", 1, |e, c| {
        let rule = this(e, c, Sort::CSSStyleRule)?;
        let text = text_argument(e, c, 0)?;
        if elements::selectors(e, &text).is_ok() {
            set_prelude(e, rule, &text);
        }
        Ok(Value::Undefined)
    }),
    method("get style", 0, style_of),
    method("set style", 1, set_style),
];

fn set_prelude(engine: &mut Engine, rule: ObjectRef, text: &str) {
    let old = said(engine, rule);
    let (_, inner) = halves(&old);
    let new = format!("{} {{{inner}}}", text.trim());
    change(engine, rule, &new);
}

pub static DECLARED: &[Native] = &[
    method("get style", 0, style_of),
    method("set style", 1, set_style),
];

pub static CONDITION: &[Native] = &[method("get conditionText", 0, prelude_of)];

pub static MEDIA: &[Native] = &[method("get media", 0, |e, c| {
    let rule = this(e, c, Sort::CSSRule)?;
    Ok(media_list(e, rule))
})];

fn container(text: &str) -> (&str, &str) {
    let end = text.find('(').unwrap_or(text.len());
    let name = text.get(..end).unwrap_or_default().trim();
    let name = name.split_whitespace().next().unwrap_or_default();
    if name.is_empty() || name.eq_ignore_ascii_case("not") {
        return ("", text);
    }
    (name, text.get(name.len()..).unwrap_or_default().trim())
}

pub static CONTAINER: &[Native] = &[
    method("get containerName", 0, |e, c| {
        let rule = this(e, c, Sort::CSSContainerRule)?;
        let text = prelude(e, rule);
        Ok(string(e, container(&text).0))
    }),
    method("get containerQuery", 0, |e, c| {
        let rule = this(e, c, Sort::CSSContainerRule)?;
        let text = prelude(e, rule);
        Ok(string(e, container(&text).1))
    }),
];

pub static NAME: &[Native] = &[method("get name", 0, |e, c| {
    let rule = this(e, c, Sort::CSSRule)?;
    let text = prelude(e, rule);
    let plain = values::text(&mut Cursor::new(&text));
    Ok(string(e, plain.as_deref().unwrap_or(&text)))
})];

pub static NAMES: &[Native] = &[method("get nameList", 0, |e, c| {
    let rule = this(e, c, Sort::CSSLayerStatementRule)?;
    let text = prelude(e, rule);
    let names = text.split(',').map(|name| string(e, name.trim())).collect();
    Ok(e.array(names))
})];

struct Import {
    address: String,
    layer: Option<String>,
    supports: Option<String>,
    media: String,
}

fn import(text: &str) -> Import {
    let mut cursor = Cursor::new(text);
    let address = values::address(&mut cursor)
        .map(|address| String::from(&*address))
        .or_else(|| values::text(&mut cursor));
    let mut rest = cursor.rest().trim();
    let mut layer = None;
    let mut supports = None;
    if let Some((name, after)) = function(rest, "layer") {
        layer = Some(name.into());
        rest = after;
    } else if let Some(after) = rest.strip_prefix("layer")
        && !after.starts_with(|letter: char| letter.is_alphanumeric() || letter == '-')
    {
        layer = Some(String::new());
        rest = after.trim();
    }
    if let Some((text, after)) = function(rest, "supports") {
        supports = Some(text.into());
        rest = after;
    }
    Import {
        address: address.unwrap_or_default(),
        layer,
        supports,
        media: rest.into(),
    }
}

fn function<'a>(text: &'a str, name: &str) -> Option<(&'a str, &'a str)> {
    let inner = text.strip_prefix(name)?.strip_prefix('(')?;
    let mut depth = 1;
    let end = inner.find(|letter| {
        depth += match letter {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        depth == 0
    })?;
    Some((
        inner.get(..end)?.trim(),
        inner.get(end + 1..).unwrap_or_default().trim(),
    ))
}

fn import_of(engine: &mut Engine, call: &Call) -> Done<Import> {
    let rule = this(engine, call, Sort::CSSImportRule)?;
    Ok(import(&prelude(engine, rule)))
}

pub static IMPORT: &[Native] = &[
    method("get href", 0, |e, c| {
        let import = import_of(e, c)?;
        Ok(string(e, &import.address))
    }),
    method("get layerName", 0, |e, c| {
        let import = import_of(e, c)?;
        Ok(super::maybe_string(e, import.layer.as_deref()))
    }),
    method("get supportsText", 0, |e, c| {
        let import = import_of(e, c)?;
        Ok(super::maybe_string(e, import.supports.as_deref()))
    }),
    method("get styleSheet", 0, |_, _| Ok(Value::Null)),
];

fn namespace(engine: &mut Engine, call: &Call) -> Done<(String, String)> {
    let rule = this(engine, call, Sort::CSSNamespaceRule)?;
    let text = prelude(engine, rule);
    let mut cursor = Cursor::new(&text);
    let read = |cursor: &mut Cursor<'_>| {
        let address = values::address(cursor).map(|address| String::from(&*address));
        address.or_else(|| values::text(cursor))
    };
    if let Some(address) = read(&mut cursor) {
        return Ok((String::new(), address));
    }
    let name = cursor.word().map(|word| String::from(&*word));
    Ok((
        name.unwrap_or_default(),
        read(&mut cursor).unwrap_or_default(),
    ))
}

pub static NAMESPACE: &[Native] = &[
    method("get namespaceURI", 0, |e, c| {
        let (_, address) = namespace(e, c)?;
        Ok(string(e, &address))
    }),
    method("get prefix", 0, |e, c| {
        let (name, _) = namespace(e, c)?;
        Ok(string(e, &name))
    }),
];

fn frame_key(text: &str) -> String {
    let parts = text.split(',').map(|part| match part.trim() {
        part if part.eq_ignore_ascii_case("from") => "0%".into(),
        part if part.eq_ignore_ascii_case("to") => "100%".into(),
        part => String::from(part),
    });
    parts.collect::<Vec<_>>().join(", ")
}

fn place_of_frame(engine: &mut Engine, call: &Call) -> Done<(ObjectRef, Option<usize>)> {
    let rule = this(engine, call, Sort::CSSKeyframesRule)?;
    let wanted = frame_key(&text_argument(engine, call, 0)?);
    let frames = inner_rules(engine, rule);
    let place = frames
        .iter()
        .rposition(|(_, text)| frame_key(halves(text).0) == wanted);
    Ok((rule, place))
}

pub static FRAMES: &[Native] = &[
    method("get cssRules", 0, rules_in),
    method("get length", 0, |e, c| {
        let rule = this(e, c, Sort::CSSKeyframesRule)?;
        Ok(count(inner_rules(e, rule).len()))
    }),
    method("appendRule", 1, |e, c| {
        let rule = this(e, c, Sort::CSSKeyframesRule)?;
        let text = text_argument(e, c, 0)?;
        let last = inner_rules(e, rule).len();
        add_rule(e, rule, &text, last).ok();
        Ok(Value::Undefined)
    }),
    method("deleteRule", 1, |e, c| {
        if let (rule, Some(place)) = place_of_frame(e, c)? {
            remove_rule(e, rule, place);
        }
        Ok(Value::Undefined)
    }),
    method("findRule", 1, |e, c| {
        let (rule, Some(place)) = place_of_frame(e, c)? else {
            return Ok(Value::Null);
        };
        let owner = inside(e, rule, OWNER);
        let found = inner_rules(e, rule).into_iter().nth(place);
        Ok(found.map_or(Value::Null, |(place, text)| {
            new(e, owner, Value::Object(rule), place, &text)
        }))
    }),
    method("set name", 1, |e, c| {
        let rule = this(e, c, Sort::CSSKeyframesRule)?;
        let text = text_argument(e, c, 0)?;
        set_prelude(e, rule, &format!("@keyframes {text}"));
        Ok(Value::Undefined)
    }),
];

pub static FRAME: &[Native] = &[
    method("get keyText", 0, |e, c| {
        let rule = this(e, c, Sort::CSSKeyframeRule)?;
        let text = frame_key(&prelude(e, rule));
        Ok(string(e, &text))
    }),
    method("set keyText", 1, |e, c| {
        let rule = this(e, c, Sort::CSSKeyframeRule)?;
        let text = text_argument(e, c, 0)?;
        set_prelude(e, rule, &text);
        Ok(Value::Undefined)
    }),
];

pub fn media_list(engine: &mut Engine, of: ObjectRef) -> Value {
    Value::Object(held(
        engine,
        Sort::MediaList,
        Vec::from([Value::Object(of)]),
    ))
}

fn queries(engine: &mut Engine, call: &Call) -> Done<(ObjectRef, Vec<String>)> {
    let list = super::this_held(engine, call, Sort::MediaList)?;
    let Value::Object(of) = inside(engine, list, 0) else {
        return Err(engine.wrong("Illegal invocation"));
    };
    let text = match sort_of(engine, of) {
        Some(Sort::CSSStyleSheet) => {
            let owner = wrapped(engine, inside(engine, of, 0));
            let media = owner.and_then(|id| elements::attribute(engine, id, "media"));
            media.map_or_else(String::new, |media| String::from(&*media))
        }
        Some(Sort::CSSImportRule) => import(&prelude(engine, of)).media,
        _ => prelude(engine, of),
    };
    let parts = text.split(',').map(str::trim);
    let parts = parts.filter(|part| !part.is_empty()).map(String::from);
    Ok((of, parts.collect()))
}

fn set_queries(engine: &mut Engine, of: ObjectRef, text: &str) -> Done<()> {
    match sort_of(engine, of) {
        Some(Sort::CSSStyleSheet) => {
            if let Some(id) = wrapped(engine, inside(engine, of, 0)) {
                elements::set(engine, id, "media", Some(text))?;
            }
        }
        Some(Sort::CSSMediaRule) => set_prelude(engine, of, &format!("@media {text}")),
        _ => {}
    }
    Ok(())
}

fn media_text(engine: &mut Engine, call: &Call) -> Done<Value> {
    let (_, parts) = queries(engine, call)?;
    Ok(string(engine, &parts.join(", ")))
}

pub static MEDIA_LIST: &[Native] = &[
    method("get mediaText", 0, media_text),
    method("toString", 0, media_text),
    method("set mediaText", 1, |e, c| {
        let (of, _) = queries(e, c)?;
        let text = text_argument(e, c, 0)?;
        set_queries(e, of, &text)?;
        Ok(Value::Undefined)
    }),
    method("get length", 0, |e, c| {
        let (_, parts) = queries(e, c)?;
        Ok(count(parts.len()))
    }),
    method("item", 1, |e, c| {
        let (_, parts) = queries(e, c)?;
        let place = numbers::to_usize(super::number_argument(e, c, 0)?);
        Ok(super::maybe_string(e, parts.get(place).map(String::as_str)))
    }),
    method("appendMedium", 1, |e, c| {
        let (of, mut parts) = queries(e, c)?;
        let text = text_argument(e, c, 0)?;
        if !parts.contains(&text) {
            parts.push(text);
            set_queries(e, of, &parts.join(", "))?;
        }
        Ok(Value::Undefined)
    }),
    method("deleteMedium", 1, |e, c| {
        let (of, mut parts) = queries(e, c)?;
        let text = text_argument(e, c, 0)?;
        let before = parts.len();
        parts.retain(|part| *part != text);
        if parts.len() == before {
            return Err(fail(e, "NotFoundError", "There is no such query"));
        }
        set_queries(e, of, &parts.join(", "))?;
        Ok(Value::Undefined)
    }),
];
