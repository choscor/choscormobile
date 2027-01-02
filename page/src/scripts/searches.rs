use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, Thrown, method, numbers};

use super::classes::Sort;
use super::{
    count, document, elements, fail, held, inside, number_argument, set_inside, sort_of, string,
    text_argument, text_of, this_held, world, wrap, wrapped,
};
use crate::dom::Content;
use crate::paths::{self, Fault, Found, Search, Spaces};

const ANY: u32 = 0;
const NUMBER: u32 = 1;
const TEXT: u32 = 2;
const TRUTH: u32 = 3;
const WALKED: [u32; 2] = [4, 5];
const KEPT: [u32; 2] = [6, 7];
const LAST: u32 = 9;

pub static MAKERS: &[Native] = &[
    method("createExpression", 1, |e, c| {
        let text = text_argument(e, c, 0)?;
        let resolver = e.argument(c, 1);
        new_expression(e, &text, resolver)
    }),
    method("createNSResolver", 1, |e, c| {
        let node = e.argument(c, 0);
        if wrapped(e, node).is_none() {
            return Err(e.wrong("The argument is not a node"));
        }
        Ok(node)
    }),
    method("evaluate", 2, |e, c| {
        let text = text_argument(e, c, 0)?;
        let here = e.argument(c, 1);
        let here = found_in(e, here)?;
        let (resolver, kind) = (e.argument(c, 2), kind_argument(e, c, 3)?);
        let Value::Object(expression) = new_expression(e, &text, resolver)? else {
            return Ok(Value::Undefined);
        };
        run(e, expression, here, kind)
    }),
];

pub static EXPRESSION: &[Native] = &[method("evaluate", 1, |e, c| {
    let expression = this_held(e, c, Sort::XPathExpression)?;
    let here = e.argument(c, 0);
    let here = found_in(e, here)?;
    let kind = kind_argument(e, c, 1)?;
    run(e, expression, here, kind)
})];

pub static RESULT: &[Native] = &[
    method("get resultType", 0, |e, c| {
        let result = this_held(e, c, Sort::XPathResult)?;
        Ok(inside(e, result, 0))
    }),
    method("get numberValue", 0, |e, c| plain(e, c, NUMBER)),
    method("get stringValue", 0, |e, c| plain(e, c, TEXT)),
    method("get booleanValue", 0, |e, c| plain(e, c, TRUTH)),
    method("get singleNodeValue", 0, |e, c| {
        let (_, kind, nodes) = nodes_of(e, c)?;
        if kind <= KEPT[1] {
            return Err(e.wrong("The result is not a single node"));
        }
        item(e, nodes, 0)
    }),
    method("get snapshotLength", 0, |e, c| {
        let (_, kind, nodes) = nodes_of(e, c)?;
        if !KEPT.contains(&kind) {
            return Err(e.wrong("The result is not a snapshot"));
        }
        Ok(count(e.heap.object(nodes).elements.len()))
    }),
    method("snapshotItem", 1, |e, c| {
        let (_, kind, nodes) = nodes_of(e, c)?;
        if !KEPT.contains(&kind) {
            return Err(e.wrong("The result is not a snapshot"));
        }
        let place = numbers::to_usize(number_argument(e, c, 0)?);
        item(e, nodes, place)
    }),
    method("get invalidIteratorState", 0, |e, c| {
        let result = this_held(e, c, Sort::XPathResult)?;
        Ok(Value::Bool(has_changed(e, result)?))
    }),
    method("iterateNext", 0, |e, c| {
        let (result, kind, nodes) = nodes_of(e, c)?;
        if !WALKED.contains(&kind) {
            return Err(e.wrong("The result is not an iterator"));
        }
        if has_changed(e, result)? {
            let text = "The document has changed since the search";
            return Err(fail(e, "InvalidStateError", text));
        }
        let place = inside(e, result, 2);
        let place = numbers::to_usize(e.to_number(place)?);
        set_inside(e, result, 2, count(place + 1));
        item(e, nodes, place)
    }),
];

fn has_changed(engine: &mut Engine, result: ObjectRef) -> Done<bool> {
    let kind = inside(engine, result, 0);
    let kind = numbers::to_u32(engine.to_number(kind)?);
    let then = inside(engine, result, 3);
    let now = Value::Number(numbers::from_u64(document(engine).changes()));
    Ok(WALKED.contains(&kind) && then != now)
}

fn plain(engine: &mut Engine, call: &Call, wanted: u32) -> Done<Value> {
    let result = this_held(engine, call, Sort::XPathResult)?;
    if inside(engine, result, 0) != Value::Number(wanted.into()) {
        return Err(engine.wrong("The result has another type"));
    }
    Ok(inside(engine, result, 1))
}

fn nodes_of(engine: &mut Engine, call: &Call) -> Done<(ObjectRef, u32, ObjectRef)> {
    let result = this_held(engine, call, Sort::XPathResult)?;
    let kind = inside(engine, result, 0);
    let kind = numbers::to_u32(engine.to_number(kind)?);
    match inside(engine, result, 1) {
        Value::Object(nodes) if kind > TRUTH => Ok((result, kind, nodes)),
        _ => Err(engine.wrong("The result holds no nodes")),
    }
}

#[expect(clippy::unnecessary_wraps)]
fn item(engine: &mut Engine, nodes: ObjectRef, place: usize) -> Done<Value> {
    let found = engine.heap.object(nodes).elements.get(place).copied();
    Ok(found.unwrap_or(Value::Null))
}

fn kind_argument(engine: &mut Engine, call: &Call, place: usize) -> Done<u32> {
    let kind = engine.argument(call, place);
    let kind = numbers::to_u32(engine.to_number(kind)?) & 0xFFFF;
    if kind > LAST {
        return Err(fail(engine, "NotSupportedError", "There is no such type"));
    }
    Ok(kind)
}

fn found_in(engine: &mut Engine, value: Value) -> Done<Found> {
    if let Some(node) = wrapped(engine, value) {
        let content = &document(engine).node(node).content;
        if matches!(content, Content::Fragment | Content::Doctype { .. }) {
            let text = "The search can't start at this node";
            return Err(fail(engine, "NotSupportedError", text));
        }
        return Ok(Found {
            node,
            attribute: None,
        });
    }
    let object = value.object();
    let object = object.filter(|object| sort_of(engine, *object) == Some(Sort::Attr));
    let Some(object) = object else {
        return Err(engine.wrong("The argument is not a node"));
    };
    let (owner, name) = (inside(engine, object, 0), inside(engine, object, 1));
    let name = text_of(engine, name)?;
    let owner = wrapped(engine, owner);
    let found = owner.and_then(|node| {
        let element = document(engine).element(node)?;
        let mut all = element.attributes.iter();
        let attribute = all.position(|held| *elements::full_name(held) == *name)?;
        Some(Found {
            node,
            attribute: Some(attribute),
        })
    });
    found.ok_or_else(|| {
        let text = "The search can't start at an attribute without an element";
        fail(engine, "NotSupportedError", text)
    })
}

fn failed(engine: &mut Engine, fault: Fault) -> Thrown {
    match fault {
        Fault::Written => {
            let text = "This is not a valid XPath expression";
            fail(engine, "SyntaxError", text)
        }
        Fault::Space => fail(engine, "NamespaceError", "The prefix has no namespace"),
        Fault::Kind => engine.wrong("The expression gives another type"),
        Fault::TooLong => engine.out_of_range("The search is too long"),
    }
}

fn new_expression(engine: &mut Engine, text: &str, resolver: Value) -> Done<Value> {
    engine.spend(u64::try_from(text.len()).unwrap_or(u64::MAX));
    let prefixes = match paths::read(text) {
        Ok((_, prefixes)) => prefixes,
        Err(fault) => return Err(failed(engine, fault)),
    };
    let mut known = String::new();
    for prefix in prefixes {
        let given = string(engine, &prefix);
        let space = if resolver.is_nothing() {
            Value::Null
        } else if engine.is_callable(resolver) {
            engine.call(resolver, Value::Undefined, &[given])?
        } else {
            engine.invoke(resolver, "lookupNamespaceURI", &[given])?
        };
        if space.is_nothing() {
            return Err(failed(engine, Fault::Space));
        }
        let space = text_of(engine, space)?;
        known.extend([&*prefix, " ", &*space, "\n"]);
    }
    let (text, known) = (string(engine, text), string(engine, &known));
    let values = Vec::from([text, known]);
    Ok(Value::Object(held(engine, Sort::XPathExpression, values)))
}

fn run(engine: &mut Engine, expression: ObjectRef, here: Found, kind: u32) -> Done<Value> {
    let (text, known) = (inside(engine, expression, 0), inside(engine, expression, 1));
    let (text, known) = (text_of(engine, text)?, text_of(engine, known)?);
    let pairs = known.lines().filter_map(|line| line.split_once(' '));
    let spaces: Spaces = pairs.map(|(one, two)| (one.into(), two.into())).collect();
    let most = engine.steps_left();
    let most = if most == 0 { u64::MAX } else { most };
    let world = world(engine);
    let mut search = Search::new(&world.page.document, &spaces, most);
    let outcome = search.answer(&text, here, kind);
    let used = most - search.left();
    engine.spend(used);
    engine.count_step()?;
    let (kind, value) = match outcome {
        Ok((kind, value)) => (kind, value),
        Err(fault) => return Err(failed(engine, fault)),
    };
    let value = match value {
        paths::Value::Number(number) => Value::Number(number),
        paths::Value::Text(text) => string(engine, &text),
        paths::Value::Truth(is_true) => Value::Bool(is_true),
        paths::Value::Nodes(found) => {
            let list = engine.array(Vec::new());
            for Found { node, attribute } in found {
                let node = match attribute {
                    Some(place) => elements::attribute_object(engine, node, place),
                    None => wrap(engine, node),
                };
                if let Value::Object(list) = list {
                    engine.append(list, node);
                }
                engine.count_step()?;
            }
            list
        }
    };
    let changes = numbers::from_u64(document(engine).changes());
    let values = Vec::from([
        Value::Number(kind.into()),
        value,
        Value::Number(0.0),
        Value::Number(changes),
    ]);
    Ok(Value::Object(held(engine, Sort::XPathResult, values)))
}

impl Search<'_> {
    fn answer(&mut self, text: &str, here: Found, kind: u32) -> Result<(u32, paths::Value), Fault> {
        let (expression, _) = paths::read(text)?;
        let value = self.run(&expression, here)?;
        let own = match value {
            paths::Value::Number(_) => NUMBER,
            paths::Value::Text(_) => TEXT,
            paths::Value::Truth(_) => TRUTH,
            paths::Value::Nodes(_) => WALKED[0],
        };
        let kind = if kind == ANY { own } else { kind };
        let value = match (kind, value) {
            (NUMBER, value) => paths::Value::Number(self.as_number(&value)?),
            (TEXT, value) => paths::Value::Text(self.as_text(&value)?),
            (TRUTH, value) => paths::Value::Truth(value.is_true()),
            (_, paths::Value::Nodes(mut found)) => {
                if kind > KEPT[1] {
                    found.truncate(1);
                }
                paths::Value::Nodes(found)
            }
            _ => return Err(Fault::Kind),
        };
        Ok((kind, value))
    }
}
