use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::{ObjectRef, Value};
use choscormobile_script::{Call, Done, Engine, Native, method};

use super::classes::Sort;
use super::{
    collections, held, inside, maybe_string, maybe_wrap, node_argument, option, run, string,
    text_of, this_held, world, wrap,
};
use crate::dom::{Document, NodeId};

const CHILDREN: u8 = 1;
const ATTRIBUTES: u8 = 2;
const DATA: u8 = 4;
const SUBTREE: u8 = 8;
const OLD_ATTRIBUTES: u8 = 16;
const OLD_DATA: u8 = 32;

pub struct Watch {
    pub observer: ObjectRef,
    pub node: NodeId,
    flags: u8,
    names: Option<Rc<[String]>>,
}

pub static OBSERVER: &[Native] = &[
    method("observe", 1, |e, c| {
        let observer = this_held(e, c, Sort::MutationObserver)?;
        let node = node_argument(e, c, 0)?;
        let options = e.argument(c, 1);
        let mut flags = 0;
        for (name, flag) in [
            ("childList", CHILDREN),
            ("attributes", ATTRIBUTES),
            ("characterData", DATA),
            ("subtree", SUBTREE),
            ("attributeOldValue", OLD_ATTRIBUTES),
            ("characterDataOldValue", OLD_DATA),
        ] {
            let value = option(e, options, name)?;
            if e.is_true(value) {
                flags |= flag;
            }
        }
        let filter = option(e, options, "attributeFilter")?;
        let names = if filter == Value::Undefined {
            None
        } else {
            let list = e.list_from(filter)?;
            let names: Done<Vec<String>> = list.into_iter().map(|name| text_of(e, name)).collect();
            Some(Rc::from(names?))
        };
        let given = option(e, options, "attributes")?;
        if given == Value::Undefined && (names.is_some() || flags & OLD_ATTRIBUTES != 0) {
            flags |= ATTRIBUTES;
        }
        let given = option(e, options, "characterData")?;
        if given == Value::Undefined && flags & OLD_DATA != 0 {
            flags |= DATA;
        }
        let is_useless = flags & (CHILDREN | ATTRIBUTES | DATA) == 0
            || flags & ATTRIBUTES == 0 && (names.is_some() || flags & OLD_ATTRIBUTES != 0)
            || flags & DATA == 0 && flags & OLD_DATA != 0;
        if is_useless {
            return Err(e.wrong("The options ask for nothing to be observed"));
        }
        let watches = &mut world(e).observers;
        watches.retain(|watch| watch.observer != observer || watch.node != node);
        watches.push(Watch {
            observer,
            node,
            flags,
            names,
        });
        Ok(Value::Undefined)
    }),
    method("disconnect", 0, |e, c| {
        let observer = this_held(e, c, Sort::MutationObserver)?;
        world(e)
            .observers
            .retain(|watch| watch.observer != observer);
        take(e, observer);
        Ok(Value::Undefined)
    }),
    method("takeRecords", 0, |e, c| {
        let observer = this_held(e, c, Sort::MutationObserver)?;
        let records = take(e, observer);
        Ok(e.array(records))
    }),
];

const WORK: usize = 0;
const FIRST: usize = 1;

fn take(engine: &mut Engine, observer: ObjectRef) -> Vec<Value> {
    let values = engine.heap.object_mut(observer).held_mut();
    let records = values.map_or_else(Vec::new, |values| values.split_off(FIRST));
    engine.keep(&records);
    records
}

pub fn construct(engine: &mut Engine, call: &Call) -> Done<Value> {
    let work = engine.argument(call, 0);
    let work = engine.callable(work)?;
    let made = held(engine, Sort::MutationObserver, Vec::from([work]));
    Ok(Value::Object(made))
}

fn interested(
    document: &Document,
    watches: &[Watch],
    target: NodeId,
    (wanted, old): (u8, u8),
    name: Option<&str>,
) -> Vec<(ObjectRef, bool)> {
    let mut found: Vec<(ObjectRef, bool)> = Vec::new();
    for watch in watches {
        let fits = watch.flags & wanted != 0
            && (watch.node == target
                || watch.flags & SUBTREE != 0 && document.is_within(target, watch.node))
            && name.is_none_or(|name| {
                let names = watch.names.as_ref();
                names.is_none_or(|names| names.iter().any(|known| known == name))
            });
        if fits {
            let wants_old = watch.flags & old != 0;
            match found.iter_mut().find(|known| known.0 == watch.observer) {
                Some(known) => known.1 |= wants_old,
                None => found.push((watch.observer, wants_old)),
            }
        }
    }
    found
}

fn record(
    engine: &mut Engine,
    target: NodeId,
    kind: &str,
    watches: (u8, u8),
    name: Option<&str>,
    fill: impl FnOnce(&mut Engine) -> [Value; 5],
    old: Option<&str>,
) {
    if world(engine).observers.is_empty() {
        return;
    }
    let world = world(engine);
    let found = interested(
        &world.page.document,
        &world.observers,
        target,
        watches,
        name,
    );
    if found.is_empty() {
        return;
    }
    let kept = engine.heap.kept.len();
    let node = wrap(engine, target);
    let kind = string(engine, kind);
    let [added, removed, previous, next, name] = fill(engine);
    let old = maybe_string(engine, old);
    for (observer, wants_old) in found {
        let old = if wants_old { old } else { Value::Null };
        let values = Vec::from([
            kind,
            node,
            added,
            removed,
            previous,
            next,
            name,
            Value::Null,
            old,
        ]);
        let record = Value::Object(held(engine, Sort::MutationRecord, values));
        if let Some(values) = engine.heap.object_mut(observer).held_mut() {
            values.push(record);
        }
    }
    engine.heap.kept.truncate(kept);
}

pub fn children(
    engine: &mut Engine,
    parent: NodeId,
    added: &[NodeId],
    removed: &[NodeId],
    (previous, next): (Option<NodeId>, Option<NodeId>),
) {
    let fill = |e: &mut Engine| {
        [
            collections::fixed(e, added),
            collections::fixed(e, removed),
            maybe_wrap(e, previous),
            maybe_wrap(e, next),
            Value::Null,
        ]
    };
    record(engine, parent, "childList", (CHILDREN, 0), None, fill, None);
    if !removed.is_empty()
        && world(engine)
            .observers
            .iter()
            .any(|w| w.flags & SUBTREE != 0)
    {
        let world = world(engine);
        let mut more = Vec::new();
        for watch in &world.observers {
            if watch.flags & SUBTREE != 0 && world.page.document.is_within(parent, watch.node) {
                more.extend(removed.iter().map(|node| Watch {
                    observer: watch.observer,
                    node: *node,
                    flags: watch.flags | PASSING,
                    names: watch.names.clone(),
                }));
            }
        }
        world.observers.extend(more);
    }
}

const PASSING: u8 = 64;

pub fn attribute(engine: &mut Engine, id: NodeId, name: &str, old: Option<&str>) {
    let fill = |e: &mut Engine| {
        let name = string(e, name);
        let none = collections::fixed(e, &[]);
        [none, none, Value::Null, Value::Null, name]
    };
    let watches = (ATTRIBUTES, OLD_ATTRIBUTES);
    record(engine, id, "attributes", watches, Some(name), fill, old);
}

pub fn data(engine: &mut Engine, id: NodeId, old: &str) {
    let fill = |e: &mut Engine| {
        let none = collections::fixed(e, &[]);
        [none, none, Value::Null, Value::Null, Value::Null]
    };
    let watches = (DATA, OLD_DATA);
    record(engine, id, "characterData", watches, None, fill, Some(old));
}

pub fn deliver(engine: &mut Engine) -> Done<bool> {
    let world = world(engine);
    if world.observers.is_empty() {
        return Ok(false);
    }
    let mut observers: Vec<ObjectRef> = Vec::new();
    for watch in &world.observers {
        if !observers.contains(&watch.observer) {
            observers.push(watch.observer);
        }
    }
    world.observers.retain(|watch| watch.flags & PASSING == 0);
    let mut has_any = false;
    for observer in observers {
        engine.keep(&[Value::Object(observer)]);
        let records = take(engine, observer);
        if records.is_empty() {
            continue;
        }
        has_any = true;
        let list = engine.array(records);
        let work = inside(engine, observer, WORK);
        let this = Value::Object(observer);
        run(engine, work, this, &[list, this])?;
    }
    Ok(has_any)
}
