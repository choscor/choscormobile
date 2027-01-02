use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use choscormobile_script::heap::Value;
use choscormobile_script::{Call, Done, Engine, Native, method};

use super::classes::Sort;
use super::{
    World, customs, document, elements, events, fail, markup, maybe_wrap, nodes, option, page,
    places, string, styles, text_argument, text_of, this_node, world, wrap, wrapped,
};
use crate::dom::{Content, NodeId};
use crate::shadow::Shadow;

pub static ELEMENT: &[Native] = &[
    method("attachShadow", 1, |e, c| {
        let id = this_node(e, c)?;
        let options = e.argument(c, 0);
        let mode = option(e, options, "mode")?;
        let mode = text_of(e, mode)?;
        if !matches!(mode.as_str(), "open" | "closed") {
            return Err(e.wrong("The mode must be 'open' or 'closed'"));
        }
        let mut shadow = Shadow::new(id, mode == "open");
        for (name, flag) in [
            ("delegatesFocus", &mut shadow.delegates_focus),
            ("clonable", &mut shadow.is_clonable),
            ("serializable", &mut shadow.is_serializable),
        ] {
            let value = option(e, options, name)?;
            *flag = e.is_true(value);
        }
        let way = option(e, options, "slotAssignment")?;
        if way != Value::Undefined {
            let way = text_of(e, way)?;
            if !matches!(way.as_str(), "named" | "manual") {
                return Err(e.wrong("slotAssignment must be 'named' or 'manual'"));
            }
            shadow.is_manual = way == "manual";
        }
        if !elements::element(e, id).is_some_and(Shadow::fits) || !customs::may_have_shadow(e, id) {
            let text = "This element can't have a shadow root";
            return Err(fail(e, "NotSupportedError", text));
        }
        if let Some(root) = document(e).shadow_of(id) {
            let known = document(e).shadows.get_mut(&root);
            let known = known.filter(|known| known.is_declared && known.is_open == shadow.is_open);
            let Some(known) = known else {
                let text = "This element already has a shadow root";
                return Err(fail(e, "NotSupportedError", text));
            };
            known.is_declared = false;
            nodes::clear(e, root);
            return Ok(wrap(e, root));
        }
        e.heap.count(super::NODE_BYTES);
        let root = document(e).attach(shadow);
        Ok(maybe_wrap(e, root))
    }),
    method("get shadowRoot", 0, |e, c| {
        let id = this_node(e, c)?;
        let held = document(e);
        let root = held.shadow_of(id).filter(|root| {
            let shadow = held.shadows.get(root);
            shadow.is_some_and(|shadow| shadow.is_open)
        });
        Ok(maybe_wrap(e, root))
    }),
];

pub static SLOTTED: &[Native] = &[method("get assignedSlot", 0, |e, c| {
    let id = this_node(e, c)?;
    let held = document(e);
    let slot = held.slot_of(id).filter(|slot| {
        let shadow = held.shadows.get(&held.root_of(*slot));
        shadow.is_some_and(|shadow| shadow.is_open)
    });
    Ok(maybe_wrap(e, slot))
})];

fn flag(engine: &mut Engine, call: &Call, read: fn(&Shadow) -> bool) -> Done<bool> {
    let id = this_node(engine, call)?;
    match document(engine).shadows.get(&id) {
        Some(shadow) => Ok(read(shadow)),
        None => Err(engine.wrong("Illegal invocation")),
    }
}

fn host(engine: &mut Engine, call: &Call) -> Done<(NodeId, NodeId)> {
    let id = this_node(engine, call)?;
    match document(engine).host_of(id) {
        Some(host) => Ok((id, host)),
        None => Err(engine.wrong("Illegal invocation")),
    }
}

fn fill(engine: &mut Engine, call: &Call, allows_shadows: bool) -> Done<Value> {
    let (root, host) = host(engine, call)?;
    let value = engine.argument(call, 0);
    let text = if value == Value::Null {
        String::new()
    } else {
        text_of(engine, value)?
    };
    let fragment = markup::fragment_with(engine, host, &text, false, allows_shadows);
    nodes::clear(engine, root);
    nodes::put(engine, root, fragment, None)?;
    Ok(Value::Undefined)
}

fn at_point(engine: &mut Engine, call: &Call) -> Done<Vec<NodeId>> {
    let (root, _) = host(engine, call)?;
    let found = places::elements_at(engine, call)?;
    Ok(seen_from(engine, root, found))
}

pub fn seen_from(engine: &mut Engine, hearer: NodeId, found: Vec<NodeId>) -> Vec<NodeId> {
    let held = document(engine);
    let mut seen = Vec::new();
    for id in found {
        let id = held.told(id, hearer);
        if !seen.contains(&id) {
            seen.push(id);
        }
    }
    seen
}

pub static ROOT: &[Native] = &[
    method("get mode", 0, |e, c| {
        let is_open = flag(e, c, |shadow| shadow.is_open)?;
        Ok(string(e, if is_open { "open" } else { "closed" }))
    }),
    method("get slotAssignment", 0, |e, c| {
        let is_manual = flag(e, c, |shadow| shadow.is_manual)?;
        Ok(string(e, if is_manual { "manual" } else { "named" }))
    }),
    method("get delegatesFocus", 0, |e, c| {
        flag(e, c, |shadow| shadow.delegates_focus).map(Value::Bool)
    }),
    method("get clonable", 0, |e, c| {
        flag(e, c, |shadow| shadow.is_clonable).map(Value::Bool)
    }),
    method("get serializable", 0, |e, c| {
        flag(e, c, |shadow| shadow.is_serializable).map(Value::Bool)
    }),
    method("get host", 0, |e, c| {
        let (_, host) = host(e, c)?;
        Ok(wrap(e, host))
    }),
    method("get innerHTML", 0, |e, c| {
        let (root, _) = host(e, c)?;
        let text = markup::inner(document(e), root);
        Ok(string(e, &text))
    }),
    method("set innerHTML", 1, |e, c| fill(e, c, false)),
    method("setHTMLUnsafe", 1, |e, c| fill(e, c, true)),
    method("getHTML", 0, |e, c| {
        let (root, _) = host(e, c)?;
        let text = markup::inner(document(e), root);
        Ok(string(e, &text))
    }),
    method("get activeElement", 0, |e, c| {
        let (root, _) = host(e, c)?;
        let focused = page(e).situation.focused;
        let held = document(e);
        let focused = focused.map(|id| held.told(id, root));
        let focused = focused.filter(|id| held.root_of(*id) == root);
        Ok(maybe_wrap(e, focused))
    }),
    method("get adoptedStyleSheets", 0, |e, c| {
        let (root, _) = host(e, c)?;
        Ok(styles::adopted(e, root))
    }),
    method("set adoptedStyleSheets", 1, |e, c| {
        let (root, _) = host(e, c)?;
        let list = e.argument(c, 0);
        styles::adopt(e, root, list)?;
        Ok(Value::Undefined)
    }),
    method("get styleSheets", 0, |e, c| {
        let (root, _) = host(e, c)?;
        styles::sheets(e, root)
    }),
    method("elementFromPoint", 2, |e, c| {
        let found = at_point(e, c)?;
        Ok(maybe_wrap(e, found.first().copied()))
    }),
    method("elementsFromPoint", 2, |e, c| {
        let found = at_point(e, c)?;
        let found = found.into_iter().map(|id| wrap(e, id)).collect();
        Ok(e.array(found))
    }),
    method("getAnimations", 0, |e, _| Ok(e.array(Vec::new()))),
];

fn given(engine: &mut Engine, call: &Call) -> Done<Vec<NodeId>> {
    let id = this_node(engine, call)?;
    let options = engine.argument(call, 0);
    let is_flat = option(engine, options, "flatten")?;
    let is_flat = engine.is_true(is_flat);
    let held = document(engine);
    if !is_flat {
        return Ok(held.given_to(id));
    }
    let in_shadow = |id: NodeId| held.host_of(held.root_of(id)).is_some();
    if !in_shadow(id) {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    let mut waiting = held.flat_children(id);
    waiting.reverse();
    while let Some(at) = waiting.pop() {
        let is_slot = held.element(at).is_some_and(|element| element.is("slot"));
        if is_slot && in_shadow(at) {
            let start = waiting.len();
            waiting.extend(held.flat_children(at));
            waiting[start..].reverse();
        } else if matches!(
            held.node(at).content,
            Content::Element(_) | Content::Text(_)
        ) {
            found.push(at);
        }
    }
    Ok(found)
}

pub static SLOT: &[Native] = &[
    method("assignedNodes", 0, |e, c| {
        let found = given(e, c)?;
        let found = found.into_iter().map(|id| wrap(e, id)).collect();
        Ok(e.array(found))
    }),
    method("assignedElements", 0, |e, c| {
        let found = given(e, c)?;
        let held = document(e);
        let found: Vec<NodeId> = found
            .into_iter()
            .filter(|id| held.element(*id).is_some())
            .collect();
        let found = found.into_iter().map(|id| wrap(e, id)).collect();
        Ok(e.array(found))
    }),
    method("assign", 0, |e, c| {
        let slot = this_node(e, c)?;
        let mut chosen = Vec::new();
        for value in e.arguments(c, 0) {
            match wrapped(e, value) {
                Some(id)
                    if matches!(
                        document(e).node(id).content,
                        Content::Element(_) | Content::Text(_)
                    ) =>
                {
                    if !chosen.contains(&id) {
                        chosen.push(id);
                    }
                }
                _ => return Err(e.wrong("Only elements and text can be assigned")),
            }
        }
        let held = document(e);
        let root = held.root_of(slot);
        if let Some(shadow) = held.shadows.get_mut(&root) {
            for known in shadow.chosen.values_mut() {
                known.retain(|id| !chosen.contains(id));
            }
            shadow.chosen.insert(slot, chosen);
            held.content_mut(root);
            note(e, root);
        }
        Ok(Value::Undefined)
    }),
];

#[derive(Default)]
pub struct Slots {
    known: BTreeMap<NodeId, BTreeMap<NodeId, Vec<NodeId>>>,
    pub changed: Vec<NodeId>,
}

impl Slots {
    pub fn forget(&mut self, is_alive: &dyn Fn(NodeId) -> bool) {
        self.known.retain(|root, _| is_alive(*root));
    }
}

pub fn note_new(engine: &mut Engine) {
    let world = world(engine);
    let shadows = world.page.document.shadows.keys();
    let new = shadows.filter(|root| !world.slots.known.contains_key(root));
    for root in new.copied().collect::<Vec<NodeId>>() {
        note(engine, root);
    }
}

pub fn note(engine: &mut Engine, root: NodeId) {
    let World { page, slots, .. } = world(engine);
    let given = page.document.given_in(root);
    let known = slots.known.remove(&root).unwrap_or_default();
    let none = Vec::new();
    let is_new = |(slot, nodes): (&NodeId, &Vec<NodeId>)| {
        (known.get(slot).unwrap_or(&none) != nodes).then_some(*slot)
    };
    let gone = known
        .iter()
        .filter(|(slot, nodes)| !nodes.is_empty() && !given.contains_key(slot));
    let changed: Vec<NodeId> = gone
        .map(|(slot, _)| *slot)
        .chain(given.iter().filter_map(is_new))
        .collect();
    for slot in changed {
        if !slots.changed.contains(&slot) {
            slots.changed.push(slot);
        }
    }
    slots.known.insert(root, given);
}

pub fn shifted(engine: &mut Engine, parent: NodeId, nodes: &[NodeId]) {
    let held = document(engine);
    if held.shadows.is_empty() {
        return;
    }
    let inner = held.shadow_of(parent);
    let outer = Some(held.root_of(parent)).filter(|root| {
        let has_slot = |id: NodeId| held.element(id).is_some_and(|element| element.is("slot"));
        held.shadows.contains_key(root)
            && nodes
                .iter()
                .any(|id| has_slot(*id) || held.descendants(*id).any(has_slot))
    });
    for root in outer.into_iter().chain(inner) {
        note(engine, root);
    }
}

pub fn renamed(engine: &mut Engine, id: NodeId, name: &str) {
    let held = document(engine);
    if held.shadows.is_empty() {
        return;
    }
    let root = match name {
        "slot" => held.parent(id).and_then(|parent| held.shadow_of(parent)),
        "name" if held.element(id).is_some_and(|element| element.is("slot")) => {
            Some(held.root_of(id)).filter(|root| held.shadows.contains_key(root))
        }
        _ => None,
    };
    if let Some(root) = root {
        note(engine, root);
    }
}

pub fn tell_slots(engine: &mut Engine) -> Done<bool> {
    let changed = core::mem::take(&mut world(engine).slots.changed);
    for slot in &changed {
        wrap(engine, *slot);
    }
    for slot in &changed {
        events::fire_at(engine, *slot, "slotchange", true)?;
    }
    Ok(!changed.is_empty())
}

pub fn by_text(engine: &mut Engine, call: &Call) -> Done<Value> {
    let id = this_node(engine, call)?;
    let text = text_argument(engine, call, 0)?;
    let fragment = markup::fragment_with(engine, id, &text, false, true);
    let target = elements::this_element(engine, id).contents.unwrap_or(id);
    nodes::clear(engine, target);
    nodes::put(engine, target, fragment, None)?;
    Ok(Value::Undefined)
}

pub fn prepare(engine: &mut Engine) {
    let prototype = world(engine).prototype(Sort::ShadowRoot);
    events::add_handler(engine, prototype, "slotchange");
}
